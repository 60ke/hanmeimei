use super::*;
use rusqlite::{Connection, params};
pub fn services() -> Result<Connection> {
    fs::create_dir_all(config())?;
    for f in [
        "translation-services.sqlite3",
        "translation-credentials.sqlite3",
    ] {
        let p = config().join(f);
        if !p.exists() {
            tempfile::NamedTempFile::new_in(config())?.persist_noclobber(p)?;
        }
    }
    let db = Connection::open(config().join("translation-services.sqlite3"))?;
    db.execute(
        "ATTACH DATABASE ? AS vault",
        [config()
            .join("translation-credentials.sqlite3")
            .to_string_lossy()],
    )?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS services(id TEXT PRIMARY KEY,name TEXT,kind TEXT,endpoint TEXT,model TEXT);
 CREATE TABLE IF NOT EXISTS service_purposes(id TEXT PRIMARY KEY,purpose TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS provider_order(purpose TEXT,service TEXT,ordinal INTEGER,enabled INTEGER,PRIMARY KEY(purpose,service));
 CREATE TABLE IF NOT EXISTS service_options(id TEXT PRIMARY KEY,payload TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS vault.credentials(id TEXT PRIMARY KEY,token TEXT);")?;
    Ok(db)
}
impl Host {
    pub fn order(&self, p: &str) -> Result<Vec<(String, bool)>> {
        let db = services()?;
        let mut q = db.prepare(
            "SELECT service,enabled FROM provider_order WHERE purpose=? ORDER BY ordinal",
        )?;
        let rows = q
            .query_map([p], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn initial(&self) -> Value {
        let c = &self.cfg;
        let mut v = UI["initial"].clone();
        let locale = match s(c, "ui_language") {
            "system" => std::env::var("LANG")
                .unwrap_or_default()
                .split('_')
                .next()
                .unwrap_or("zh")
                .to_owned(),
            "" => "zh".into(),
            v => v.into(),
        };
        if locale != "zh" {
            let mut labels: Value =
                serde_json::from_str(include_str!("../../assets/en.json")).unwrap();
            let more: Value =
                serde_json::from_str(include_str!("../../../ui_captions.json")).unwrap();
            if let Some(extra) = more[&locale].as_object() {
                labels.as_object_mut().unwrap().extend(extra.clone())
            }
            v["captions"] = labels;
        }
        if let Some(item) = UI["panels"]["locale"]["buttons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["key"] == format!("locale:{}", s(c, "ui_language")))
        {
            v["locale"] = item["title"].clone();
        }
        for (k, field, default) in [
            ("engine", "gpui_engine", "microsoft"),
            ("theme", "ui_preset", "native"),
            ("target", "gpui_target", "auto"),
            ("mode", "desktop_mode", "system"),
        ] {
            v[k] = json!(c[field].as_str().unwrap_or(default))
        }
        for (k, field, default) in [
            ("selection", "selection_enabled", false),
            ("shortcuts", "shortcuts_enabled", true),
            ("enter_submit", "gpui_enter", false),
            ("auto_size", "auto_window_size", false),
            ("close_blur", "close_on_blur", false),
            ("ocr_close", "ocr_close_on_blur", false),
            ("tray_close", "tray_close", true),
            ("hide_source", "hide_source", false),
            ("hide_languages", "hide_languages", false),
        ] {
            v[k] = json!(c[field].as_bool().unwrap_or(default))
        }
        for k in ["source_font", "result_font", "source_size", "result_size"] {
            if !c[k].is_null() {
                v[k] = c[k].clone()
            }
        }
        v["scale"] = json!(match s(c, "ui_font_size") {
            "small" => 0.9,
            "large" => 1.18,
            _ => 1.0,
        });
        v["accent"] = json!(match s(c, "ui_accent") {
            "blue" => 0x1447E6,
            "purple" => 0x8200db,
            "fuchsia" => 0xa800b7,
            "rose" => 0xc70036,
            "amber" => 0xbd5000,
            "green" => 0x008236,
            "cyan" => 0x007595,
            "stone" => 0x1c1917,
            _ => 0,
        });
        if c["screenshotToolbar"].is_object() {
            v["toolbar"] = c["screenshotToolbar"].clone()
        }
        v["login"] = json!(login().exists());
        if let Some(langs) = v["languages"].as_array_mut() {
            langs.sort_by_key(|l| {
                l[1] != "auto"
                    && c["native_choices"][format!("lang:{}", l[1].as_str().unwrap_or(""))] != true
            })
        }
        v
    }
    pub fn panel(&self, p: &str) -> Result<Value> {
        if p == "external" {
            return Ok(resources::tools());
        }
        if p == "vision" {
            let db = services()?;
            let mut q=db.prepare("SELECT id,name FROM services WHERE kind IN ('openai','anthropic','gemini','qwen','siliconflow')")?;
            let mut buttons = vec![];
            for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                let (id, title) = row?;
                buttons.push(json!({"key":format!("open:visionask:{id}"),"title":title}))
            }
            return Ok(
                json!({"panel":p,"fields":[],"buttons":buttons,"note":"选择支持图片输入的服务，或先在翻译服务中添加模型。"}),
            );
        }
        if p.starts_with("visionask:") {
            return Ok(
                json!({"panel":p,"fields":[{"title":"问题","key":"question","value":"请描述这张图片中的内容。"}],"buttons":[],"note":"提交后将把当前图片和问题发送至所选服务。","submit":"发送图片并提问"}),
            );
        }
        let mut v = UI["panels"][p].clone();
        ensure!(!v.is_null(), "无法打开设置 {p}");
        if p == "appearance" {
            let key = format!(
                "trayclick:{}",
                self.cfg["tray_action"].as_str().unwrap_or("input")
            );
            let label = UI["panels"]["trayclick"]["buttons"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["key"] == key)
                .map(|b| s(b, "title"))
                .unwrap_or("文本翻译");
            for b in v["buttons"].as_array_mut().unwrap() {
                if b["key"] == "open:trayclick" {
                    b["title"] = json!(format!("托盘单击 · {label}"))
                }
            }
        }
        if p == "trayclick" {
            v["note"] =
                json!("选择单击系统托盘图标时执行的操作。选择「文本翻译」可直接打开主窗口。")
        }
        if p == "toolbar" {
            helpers::toolbar(&mut v, &self.cfg)
        }
        if p == "sendword" {
            for (key, title) in [("anki", "AnkiConnect"), ("eudic", "欧路词典")] {
                if config().join(format!("{key}.json")).exists() {
                    v["buttons"].as_array_mut().unwrap().insert(
                        0,
                        json!({"title":title,"key":format!("confirm:exportword:{key}")}),
                    )
                }
            }
        }
        if matches!(p, "anki" | "webdav" | "eudic") {
            let cfg = helpers::profile(p)?;
            for f in v["fields"].as_array_mut().unwrap() {
                let key = s(f, "key");
                if f["secret"] != true && cfg[key].is_string() {
                    f["value"] = cfg[key].clone()
                }
            }
            if p == "webdav" && cfg["url"].is_string() {
                v["buttons"] = json!([{"title":"浏览远程备份","key":"listdav"},{"title":"上传当前备份","key":"confirm:upload"}])
            }
        }
        if matches!(
            p,
            "plugins" | "translation" | "ocr" | "speech" | "wordbooks"
        ) {
            for m in plugin::installed()? {
                let id = s(&m, "id");
                let title = s(&m, "name");
                if p == "plugins" {
                    v["buttons"].as_array_mut().unwrap().push(json!({"title":format!("卸载 {title}"),"key":format!("confirm:uninstall:{id}")}))
                } else if let Some(items) = m["services"].as_array() {
                    for item in items {
                        if item["kind"] == p {
                            let code = s(item, "id");
                            v["buttons"].as_array_mut().unwrap().insert(0,json!({"title":format!("{title} · {code}"),"key":format!("use:mplugin:{id}/{code}")}));
                        }
                    }
                }
            }
        }
        if let Some(kind) = p.strip_prefix("remote:") {
            let links = sync::links()?;
            if links[kind].is_string() {
                v["fields"][0]["value"] = links[kind].clone();
                v["buttons"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"title":"同步生词","key":"confirm:sync"}))
            }
        }
        let c = &self.cfg;
        if ["translation", "ocr", "speech"].contains(&p) {
            let db = services()?;
            let mut q=db.prepare("SELECT id,name FROM services LEFT JOIN service_purposes USING(id) WHERE coalesce(purpose,'translation')=?")?;
            for pair in q.query_map([p], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })? {
                let (id, name) = pair?;
                v["buttons"].as_array_mut().unwrap().insert(
                    0,
                    json!({"title":name,"key":format!("use:service:{id}"),"active":false}),
                );
            }
        }
        if let Some(purpose) = p.strip_prefix("order:") {
            let order = self.full_order(purpose)?;
            v["buttons"] = json!([]);
            for (i, (id, on)) in order.iter().enumerate() {
                let cmd = format!("use:{id}");
                let panel = self.panel(purpose)?;
                let title = panel["buttons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|b| b["key"] == cmd)
                    .map_or(id.as_str(), |b| s(b, "title"));
                let a = v["buttons"].as_array_mut().unwrap();
                a.push(json!({"title":format!("{}  {title}",i+1),"key":format!("enabled:{i}"),"active":on}));
                if i > 0 {
                    a.push(json!({"title":format!("↑ {title}"),"key":format!("up:{i}")}))
                }
            }
        }
        for b in v["buttons"].as_array_mut().unwrap() {
            let cmd = s(b, "key").to_string();
            let (a, k) = cmd.split_once(':').unwrap_or((&cmd, ""));
            let field = field(p, a, k);
            let active = match a {
                "use" if p == "ocr" && c[&field].is_null() => Some(Self::ocr_default() == k),
                "flag" | "appearance" | "vertical" | "double" => c[&field].as_bool(),
                "retain" => self
                    .db
                    .query_row("SELECT enabled FROM options WHERE kind=?", [k], |r| {
                        r.get(0)
                    })
                    .ok(),
                "proxy" | "use" | "accent" | "fontscale" | "display" | "filter" | "locale"
                | "trayclick" | "trigger" | "asr" | "delivery" => {
                    c[&field].as_str().map(|v| v == k)
                }
                "position" => k
                    .split_once('/')
                    .and_then(|(i, val)| c[i].as_str().map(|x| x == val)),
                _ => c["native_choices"][&cmd].as_bool(),
            };
            if let Some(on) = active {
                b["active"] = json!(on)
            }
        }
        for f in v["fields"].as_array_mut().unwrap() {
            let k = s(f, "key").to_string();
            if f["secret"] == true {
                continue;
            }
            if p == "retention" {
                f["value"] = json!(
                    self.db
                        .query_row("SELECT maximum FROM retention WHERE id=1", [], |r| r
                            .get::<_, i64>(0))
                        .unwrap_or(1000)
                        .to_string()
                )
            } else if c["native_forms"][p][&k].is_string() {
                f["value"] = c["native_forms"][p][&k].clone()
            } else if !p.starts_with("create:") && c[&k].is_string() {
                f["value"] = c[&k].clone()
            }
        }
        Ok(v)
    }
    fn full_order(&self, p: &str) -> Result<Vec<(String, bool)>> {
        let mut rows = self.order(p)?;
        for b in self.panel(p)?["buttons"].as_array().unwrap() {
            if let Some(id) = s(b, "key").strip_prefix("use:")
                && id != "ordered"
                && !rows.iter().any(|r| r.0 == id)
            {
                rows.push((id.to_string(), false))
            }
        }
        Ok(rows)
    }
    pub fn change(&mut self, r: &Value) -> Result<Value> {
        let a = s(r, "action");
        let key = s(r, "value");
        let p = s(r, "panel");
        let f = &r["fields"];
        let cmd = s(r, "cmd");
        let mut c = self.cfg.clone();
        match a {
            "selection" | "shortcuts" => {
                let name = format!("{a}_enabled");
                c[&name] = json!(!c[&name].as_bool().unwrap_or(a == "shortcuts"))
            }
            "theme" => c["ui_preset"] = json!(key),
            "engine" | "target" => c[format!("gpui_{a}")] = json!(key),
            "reading" => {
                let (i, v) = key.split_once(':').unwrap_or((key, ""));
                match i {
                    "source_size" | "result_size" => {
                        c[i] = json!(
                            (c[i]
                                .as_i64()
                                .unwrap_or(if i == "source_size" { 16 } else { 18 })
                                + v.parse::<i64>()?)
                            .clamp(12, 36)
                        )
                    }
                    "source_font" | "result_font" => c[i] = json!(v),
                    "mode" => c["desktop_mode"] = json!(v),
                    "tray_close" => c[i] = json!(c[i] == false),
                    "login" => toggle_login()?,
                    _ => bail!("未知外观设置"),
                }
            }
            "change" => {
                if p.starts_with("remote:") {
                    return self.sync_words(r);
                }
                let (op, k) = cmd.split_once(':').unwrap_or((cmd, ""));
                let field = field(p, op, k);
                let active = || {
                    self.panel(p)
                        .ok()
                        .and_then(|v| {
                            v["buttons"].as_array()?.iter().find(|b| b["key"] == cmd)?["active"]
                                .as_bool()
                        })
                        .unwrap_or(false)
                };
                match op {
                    "submit" if p.starts_with("visionask:") => {
                        let path = self.undo.last().context("请先打开图片")?;
                        let answer = self.prompt(&p[10..], s(f, "question"), "", Some(path))?;
                        return Ok(
                            json!({"panel":p,"fields":[],"buttons":[],"note":answer,"status":"已完成"}),
                        );
                    }
                    "resetbar" | "upbar" | "downbar" | "movebar" => {
                        helpers::reorder(&mut c, op, k)?
                    }
                    "submit" if matches!(p, "webdav" | "anki" | "eudic") => {
                        helpers::save_profile(p, f)?
                    }
                    "submit" if p == "selectionfilter" => {
                        c["selection_apps"] = json!(
                            s(f, "apps")
                                .split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                        )
                    }
                    "use" | "accent" | "fontscale" | "display" | "filter" | "locale"
                    | "trayclick" | "trigger" | "asr" | "delivery" => c[&field] = json!(k),
                    "position" => {
                        let (i, v) = k.split_once('/').context("位置错误")?;
                        c[i] = json!(v)
                    }
                    "flag" | "appearance" | "vertical" | "double" => {
                        c[&field] = json!(!active());
                        if k == "auto_copy" {
                            c["copy_result_mode"] =
                                json!(if active() { "off" } else { "translated" })
                        }
                    }
                    "lang" | "effect" | "assist" | "visibility" => {
                        c["native_choices"][cmd] = json!(!active())
                    }
                    "retain" => {
                        self.db.execute(
                            "INSERT OR REPLACE INTO options VALUES(?,?)",
                            params![k, !active()],
                        )?;
                    }
                    "enabled" | "up" => {
                        let purpose = p.strip_prefix("order:").context("服务列表错误")?;
                        let mut rows = self.full_order(purpose)?;
                        let i = k.parse::<usize>()?;
                        ensure!(i < rows.len(), "服务已移除");
                        if op == "enabled" {
                            rows[i].1 = !rows[i].1
                        } else if i > 0 {
                            rows.swap(i, i - 1)
                        }
                        let mut db = services()?;
                        let tr = db.transaction()?;
                        tr.execute("DELETE FROM provider_order WHERE purpose=?", [purpose])?;
                        for (i, (id, on)) in rows.iter().enumerate() {
                            tr.execute(
                                "INSERT INTO provider_order VALUES(?,?,?,?)",
                                params![purpose, id, i, on],
                            )?;
                        }
                        tr.commit()?;
                    }
                    "proxy" => {
                        if k == "manual" {
                            address(s(f, "proxy_url"))?;
                            c["proxy_url"] = f["proxy_url"].clone()
                        }
                        c["proxy_mode"] = json!(k)
                    }
                    "submit" if p.starts_with("create:") => {
                        let (purpose, kind) = p[7..].split_once(':').context("服务类型错误")?;
                        ensure!(!s(f, "name").trim().is_empty(), "请填写名称");
                        let endpoint = reqwest::Url::parse(s(f, "endpoint"))?;
                        ensure!(
                            matches!(endpoint.scheme(), "https" | "http"),
                            "仅支持 HTTP 或 HTTPS"
                        );
                        let mut db = services()?;
                        let tr = db.transaction()?;
                        let id: String =
                            tr.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
                        tr.execute(
                            "INSERT INTO services VALUES(?,?,?,?,?)",
                            params![id, s(f, "name"), kind, s(f, "endpoint"), s(f, "model")],
                        )?;
                        tr.execute(
                            "INSERT INTO service_purposes VALUES(?,?)",
                            params![id, purpose],
                        )?;
                        tr.execute(
                            "INSERT INTO vault.credentials VALUES(?,?)",
                            params![id, s(f, "token")],
                        )?;
                        tr.execute(
                            "INSERT INTO service_options VALUES(?,?)",
                            params![id, s(f, "options")],
                        )?;
                        tr.commit()?;
                        return self.panel(purpose);
                    }
                    "submit" if p == "term" => {
                        let mut text =
                            fs::read_to_string(config().join("glossary.tsv")).unwrap_or_default();
                        let mut row = vec![];
                        for k in ["word", "translation", "src", "dst", "flag"] {
                            let v = s(f, k);
                            ensure!(
                                !v.is_empty() && !v.contains(['\t', '\r', '\n']),
                                "请填写有效术语"
                            );
                            row.push(v)
                        }
                        if !text.is_empty() && !text.ends_with('\n') {
                            text.push('\n')
                        }
                        text.push_str(&row.join("\t"));
                        text.push('\n');
                        atomic(&config().join("glossary.tsv"), text.as_bytes())?;
                        return self.panel("glossary");
                    }
                    "submit" => {
                        #[cfg(target_os = "linux")]
                        if let Some(id) = p.strip_prefix("key:") {
                            linux::bind(id, s(f, "shortcut"))?
                        }
                        if p == "retention" {
                            let n = s(f, "limit").parse::<u32>()?;
                            ensure!(n > 0, "请输入正整数");
                            self.db
                                .execute("INSERT OR REPLACE INTO retention VALUES(1,?)", [n])?;
                        }
                        for (i, v) in f.as_object().context("表单为空")? {
                            if i == "proxy_url"
                                && (!s(f, i).is_empty() || c["proxy_mode"] == "manual")
                            {
                                address(s(f, i))?
                            }
                            if matches!(p, "network" | "voice" | "ocrlang" | "voiceout") {
                                if !i.ends_with("_key") || v != "" {
                                    c[i] = v.clone()
                                }
                            } else if v != "" || !matches!(i.as_str(), "token" | "key" | "password")
                            {
                                c["native_forms"][p][i] = v.clone()
                            }
                        }
                    }
                    _ => return self.extra(r),
                }
            }
            _ => bail!("设置请求错误"),
        }
        let old = std::mem::replace(&mut self.cfg, c);
        if let Err(e) = self.save() {
            self.cfg = old;
            return Err(e);
        }
        #[cfg(target_os = "linux")]
        linux::sync(&self.cfg);
        let mut v = self.initial();
        v.as_object_mut().unwrap().remove("actions");
        if a == "change" {
            v.as_object_mut()
                .unwrap()
                .extend(self.panel(p)?.as_object().unwrap().clone())
        }
        v["status"] = json!("设置已自动保存");
        Ok(v)
    }
}
fn field(p: &str, a: &str, k: &str) -> String {
    match a {
        "use" => match p {
            "translation" => "engine",
            "ocr" => "ocr_engine",
            _ => "speech_service",
        },
        "flag" | "appearance" => k,
        "vertical" => "selection_vertical",
        "double" => "selection_double",
        "proxy" => "proxy_mode",
        "accent" => "ui_accent",
        "fontscale" => "ui_font_size",
        "locale" => "ui_language",
        "display" => "selection_display",
        "filter" => "selection_filter",
        "trayclick" => "tray_action",
        "trigger" => "voice_trigger",
        "asr" => "asr_model",
        "delivery" => "voice_output",
        _ => a,
    }
    .into()
}
fn address(v: &str) -> Result<()> {
    let u = reqwest::Url::parse(v)?;
    ensure!(
        matches!(u.scheme(), "http" | "https")
            && u.host_str().is_some()
            && u.path() == "/"
            && u.query().is_none()
            && u.fragment().is_none(),
        "代理地址格式错误"
    );
    Ok(())
}
fn login() -> PathBuf {
    if cfg!(windows) {
        dirs::config_dir()
            .unwrap_or_default()
            .join("Microsoft/Windows/Start Menu/Programs/Startup/Hanmeimei.cmd")
    } else if cfg!(target_os = "macos") {
        dirs::home_dir()
            .unwrap_or_default()
            .join("Library/LaunchAgents/io.github.60ke.hanmeimei.plist")
    } else {
        config()
            .parent()
            .unwrap()
            .join("autostart/hanmeimei-gpui.desktop")
    }
}
fn toggle_login() -> Result<()> {
    let p = login();
    if p.exists() {
        fs::remove_file(p)?;
        return Ok(());
    }
    let exe = std::env::current_exe()?.display().to_string();
    ensure!(
        !exe.contains(['"', '\n', '\r', '%', '`', '$']),
        "启动路径包含特殊字符"
    );
    let t = if cfg!(windows) {
        format!("@start \"\" \"{exe}\"")
    } else if cfg!(target_os = "macos") {
        format!(
            "<plist version=\"1.0\"><dict><key>Label</key><string>io.github.60ke.hanmeimei</string><key>ProgramArguments</key><array><string>{}</string></array><key>RunAtLoad</key><true/></dict></plist>",
            exe.replace('&', "&amp;").replace('<', "&lt;")
        )
    } else {
        format!("[Desktop Entry]\nType=Application\nName=韩梅梅\nExec=\"{exe}\"\n")
    };
    atomic(&p, t.as_bytes())
}
