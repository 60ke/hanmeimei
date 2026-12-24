use super::*;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
impl Host {
    pub fn backup(&self) -> Result<PathBuf> {
        let dir = data().join("backups");
        fs::create_dir_all(&dir)?;
        let dest = dir.join(format!(
            "hanmeimei-{}.zip",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        ));
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        let mut z = zip::ZipWriter::new(temp.as_file_mut());
        let options = zip::write::SimpleFileOptions::default().unix_permissions(0o600);
        let db = self.tmp.path().join("snapshot.sqlite3");
        self.db.backup("main", &db, None)?;
        z.start_file("records.sqlite3", options)?;
        std::io::copy(&mut fs::File::open(&db)?, &mut z)?;
        for name in ["settings.json", "glossary.tsv"] {
            let p = config().join(name);
            if !p.exists() {
                continue;
            }
            z.start_file(name, options)?;
            if name == "settings.json" {
                let c = portable(&self.cfg);
                z.write_all(&serde_json::to_vec(&c)?)?
            } else {
                std::io::copy(&mut fs::File::open(p)?, &mut z)?;
            }
        }
        z.finish()?;
        temp.persist(&dest)?;
        Ok(dest)
    }
    pub fn transfer(&mut self, r: &Value, p: &Path) -> Result<Value> {
        let k = s(r, "value");
        match k {
            "install" => {
                plugin::install(p)?;
                self.panel("plugins")
            }
            "bookout" | "termsout" => {
                let mut w = csv::Writer::from_writer(vec![]);
                if k == "bookout" {
                    w.write_record(["原文", "译文"])?;
                    let mut q = self.db.prepare(
                        "SELECT source,result FROM entries WHERE vocabulary=1 ORDER BY id",
                    )?;
                    for row in
                        q.query_map([], |r| Ok([r.get::<_, String>(0)?, r.get::<_, String>(1)?]))?
                    {
                        w.write_record(row?)?
                    }
                } else {
                    w.write_record(["原词", "译词", "源语言", "目标语言", "启用"])?;
                    for l in fs::read_to_string(config().join("glossary.tsv"))
                        .unwrap_or_default()
                        .lines()
                    {
                        let mut v = l.split('\t').collect::<Vec<_>>();
                        if v.len() == 2 {
                            v.extend(["*", "*", "1"])
                        }
                        w.write_record(v)?
                    }
                }
                atomic(p, &w.into_inner()?)?;
                Ok(json!({"status":"导出完成"}))
            }
            "bookin" | "terms" => {
                let mut csv = csv::ReaderBuilder::new().has_headers(false).from_path(p)?;
                let mut text = String::new();
                let tx = self.db.transaction()?;
                for row in csv.records() {
                    let row = row?;
                    ensure!(row.len() >= 2, "缺少译文");
                    if ["原文", "原词"].contains(&&row[0]) {
                        continue;
                    }
                    if k == "terms" {
                        ensure!(
                            matches!(row.len(), 2 | 5)
                                && !row[0].is_empty()
                                && !row.iter().any(|v| v.contains(['\t', '\n', '\r'])),
                            "术语格式不正确"
                        );
                        text.push_str(&row.iter().collect::<Vec<_>>().join("\t"));
                        text.push('\n')
                    } else {
                        tx.execute("INSERT OR IGNORE INTO entries(vocabulary,kind,source,result) VALUES(1,'input-translation',?,?)",params![&row[0],&row[1]])?;
                    }
                }
                if k == "terms" {
                    atomic(&config().join("glossary.tsv"), text.as_bytes())?
                }
                tx.commit()?;
                Ok(json!({"status":"导入完成"}))
            }
            "restore" => self.inspect_backup(p),
            _ => bail!("尚不支持该导入格式"),
        }
    }
    pub fn extra(&mut self, r: &Value) -> Result<Value> {
        match s(r, "cmd") {
            op if matches!(op, "upload" | "listdav") || op.starts_with("dav:") => self.dav(op),
            "download_paddle" => self.download_paddle(),
            "download_asr" => self.download_asr(),
            op if op.starts_with("exportword:") => self.export_word(&op[11..]),
            op if op.starts_with("uninstall:") => {
                plugin::remove(&op[10..])?;
                self.panel("plugins")
            }
            "backup" => {
                let p = self.backup()?;
                Ok(json!({"status":format!("已备份至 {}",p.display())}))
            }
            "restore_terms" => {
                self.backup()?;
                atomic(
                    &config().join("glossary.tsv"),
                    &fs::read(self.tmp.path().join("restore/glossary.tsv"))?,
                )?;
                Ok(json!({"status":"术语库已恢复"}))
            }
            "restore_settings" => {
                self.backup()?;
                let c = read_json(&self.tmp.path().join("restore/settings.json"))?;
                self.cfg
                    .as_object_mut()
                    .unwrap()
                    .extend(c.as_object().unwrap().clone());
                self.save()?;
                Ok(self.initial())
            }
            "restore" => {
                self.backup()?;
                self.db.restore(
                    "main",
                    self.tmp.path().join("restore/records.sqlite3"),
                    None::<fn(rusqlite::backup::Progress)>,
                )?;
                Ok(json!({"status":"历史与生词本已恢复"}))
            }
            "dictionary" | "dictionary_extended" => {
                let extended = r["cmd"] == "dictionary_extended";
                let (url, hash, name) = if extended {
                    (
                        "https://github.com/skywind3000/ECDICT/releases/download/1.0.28/ecdict-sqlite-28.zip",
                        "ea01f76a3b3351021ce47077e89234465cc9441c8793054495320d06c0c3f3f6",
                        "ecdict-28.sqlite3",
                    )
                } else {
                    (
                        "https://raw.githubusercontent.com/skywind3000/ECDICT/39cfb9672c0906b63569e0453c2e6abfb9ab182a/ecdict.csv",
                        "d1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc",
                        "ecdict.sqlite3",
                    )
                };
                let folder = data().join("dictionaries");
                fs::create_dir_all(&folder)?;
                let mut file = tempfile::NamedTempFile::new_in(&folder)?;
                let mut download = client(&self.cfg, 600)?
                    .get(url)
                    .send()?
                    .error_for_status()?
                    .take(216765133);
                let mut digest = Sha256::new();
                let mut buf = vec![0; 262144];
                loop {
                    check()?;
                    let n = download.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    digest.update(&buf[..n]);
                    file.write_all(&buf[..n])?
                }
                ensure!(format!("{:x}", digest.finalize()) == hash, "词典校验失败");
                let mut out = tempfile::NamedTempFile::new_in(&folder)?;
                if extended {
                    let mut z = zip::ZipArchive::new(file.reopen()?)?;
                    let name = z
                        .file_names()
                        .find(|n| n.ends_with(".db") || n.ends_with(".sqlite"))
                        .context("未找到词典")?
                        .to_string();
                    std::io::copy(&mut z.by_name(&name)?, &mut out)?;
                } else {
                    let mut db = Connection::open(out.path())?;
                    db.execute_batch("CREATE TABLE entries(word TEXT PRIMARY KEY COLLATE NOCASE,translation TEXT,phonetic TEXT,definition TEXT);")?;
                    let tx = db.transaction()?;
                    {
                        let mut stmt =
                            tx.prepare("INSERT OR IGNORE INTO entries VALUES(?,?,?,?)")?;
                        for row in csv::Reader::from_reader(file.reopen()?).records() {
                            let row = row?;
                            ensure!(row.len() >= 4, "词典字段缺失");
                            stmt.execute(params![&row[0], &row[3], &row[1], &row[2]])?;
                        }
                    }
                    tx.commit()?;
                }
                out.persist(folder.join(name))?;
                Ok(json!({"status":"词典已安装"}))
            }
            _ => bail!("当前原生版暂不支持此操作"),
        }
    }
}
fn portable(cfg: &Value) -> Value {
    let mut out = json!({});
    for k in [
        "gpui_engine",
        "gpui_target",
        "gpui_enter",
        "ui_preset",
        "ui_accent",
        "ui_font_size",
        "ui_language",
        "source_size",
        "result_size",
        "source_font",
        "result_font",
        "desktop_mode",
        "glossary_enabled",
        "screenshotToolbar",
        "render_markdown",
        "auto_window_size",
        "selection_vertical",
        "selection_display",
        "hide_languages",
        "hide_source",
        "join_lines",
        "split_lower_camel",
        "split_upper_camel",
        "split_hyphen",
        "split_underscore",
        "ocr_language",
        "remember_source",
        "close_on_blur",
        "ocr_close_on_blur",
        "input_position",
        "selection_position",
    ] {
        if !cfg[k].is_null() {
            out[k] = cfg[k].clone()
        }
    }
    out
}
impl Host {
    fn inspect_backup(&mut self, p: &Path) -> Result<Value> {
        let mut z = zip::ZipArchive::new(fs::File::open(p)?)?;
        let tmp = self.tmp.path().join("restore");
        if tmp.exists() {
            fs::remove_dir_all(&tmp)?
        }
        fs::create_dir(&tmp)?;
        let mut buttons = vec![];
        for (file, caption, key) in [
            ("settings.json", "恢复界面设置", "restore_settings"),
            ("glossary.tsv", "恢复术语库", "restore_terms"),
        ] {
            if let Ok(mut entry) = z.by_name(file) {
                let mut bytes = vec![];
                entry.by_ref().take(16777217).read_to_end(&mut bytes)?;
                ensure!(bytes.len() <= 16777216, "备份过大");
                if key == "restore_settings" {
                    bytes = serde_json::to_vec(&portable(&serde_json::from_slice(&bytes)?))?
                } else {
                    std::str::from_utf8(&bytes)?;
                }
                atomic(&tmp.join(file), &bytes)?;
                buttons.push(json!({"title":caption,"key":format!("confirm:{key}")}))
            }
        }
        let dbpath = tmp.join("records.sqlite3");
        if z.file_names().any(|n| n == "records.sqlite3") {
            let mut entry = z.by_name("records.sqlite3")?;
            ensure!(
                std::io::copy(
                    &mut entry.by_ref().take(536870913),
                    &mut fs::File::create(&dbpath)?
                )? <= 536870912,
                "备份过大"
            );
            let db = Connection::open(&dbpath)?;
            db.prepare("SELECT source,result,vocabulary,kind,time FROM entries")?;
            let unexpected:i32=db.query_row("SELECT count(*) FROM sqlite_schema WHERE type='trigger' AND name NOT IN ('purge_original_meta','purge_image')",[],|r|r.get(0))?;
            ensure!(unexpected == 0, "备份包含未知触发器");
        } else if z.file_names().any(|n| n == "history.json") {
            let history: Value =
                serde_json::from_reader(z.by_name("history.json")?.take(134217728))?;
            let mut db = Connection::open(&dbpath)?;
            db.execute_batch("CREATE TABLE entries(id INTEGER PRIMARY KEY,vocabulary INTEGER NOT NULL,kind TEXT NOT NULL,source TEXT NOT NULL,result TEXT NOT NULL,time TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);CREATE TABLE images(entry_id INTEGER PRIMARY KEY,png BLOB NOT NULL);CREATE TABLE options(kind TEXT PRIMARY KEY,enabled INTEGER);CREATE TABLE retention(id INTEGER PRIMARY KEY,maximum INTEGER);CREATE UNIQUE INDEX saved_words ON entries(source,result) WHERE vocabulary=1;CREATE TRIGGER purge_image AFTER DELETE ON entries BEGIN DELETE FROM images WHERE entry_id=OLD.id; END;")?;
            let tx = db.transaction()?;
            let mut total = 0;
            for (i, row) in history["rows"]
                .as_array()
                .context("历史记录无效")?
                .iter()
                .enumerate()
            {
                let (book, kind, source, result, time): (i64, String, String, String, String) =
                    serde_json::from_value(row.clone())?;
                tx.execute(
                    "INSERT INTO entries(vocabulary,kind,source,result,time) VALUES(?,?,?,?,?)",
                    params![book, kind, source, result, time],
                )?;
                if let Some(name) = history["images"][i.to_string()].as_str() {
                    let mut buf = vec![];
                    total += z.by_name(name)?.take(67108864).read_to_end(&mut buf)?;
                    ensure!(total <= 536870912, "备份过大");
                    tx.execute(
                        "INSERT INTO images VALUES(?,?)",
                        params![tx.last_insert_rowid(), buf],
                    )?;
                }
            }
            if let Some(rows) = history["options"].as_array() {
                for row in rows {
                    let (k, on): (String, i64) = serde_json::from_value(row.clone())?;
                    tx.execute("INSERT INTO options VALUES(?,?)", params![k, on])?;
                }
            }
            if let Some(n) = history["retention"].as_u64() {
                tx.execute("INSERT INTO retention VALUES(1,?)", [n])?;
            }
            tx.commit()?;
        }
        if dbpath.exists() {
            buttons.push(json!({"title":"恢复历史与生词本","key":"confirm:restore"}))
        }
        ensure!(!buttons.is_empty(), "未找到兼容的备份内容");
        Ok(
            json!({"panel":"restore","buttons":buttons,"fields":[],"note":"选择需要恢复的内容。覆盖前会自动保存本地快照。"}),
        )
    }
}
