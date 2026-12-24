use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
pub fn profile(name: &str) -> Result<Value> {
    ensure!(matches!(name, "anki" | "eudic" | "webdav"), "未知服务");
    let p = config().join(format!("{name}.json"));
    if p.exists() {
        read_json(&p)
    } else {
        Ok(json!({}))
    }
}
pub fn save_profile(name: &str, f: &Value) -> Result<()> {
    let mut old = profile(name)?;
    for (key, value) in f.as_object().context("未填写服务信息")? {
        if matches!(key.as_str(), "key" | "token" | "password") && value == "" {
            continue;
        }
        old[key] = value.clone();
    }
    if name != "eudic" {
        let k = if name == "anki" { "endpoint" } else { "url" };
        let u = reqwest::Url::parse(s(&old, k))?;
        ensure!(
            u.scheme() == "https"
                || u.scheme() == "http"
                    && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")),
            "请使用 HTTPS 或本机服务"
        );
        let old_url = profile(name)?;
        let secret = if name == "anki" { "key" } else { "password" };
        ensure!(
            old_url[k].is_null()
                || old_url[k] == old[k]
                || f[secret] != ""
                || s(&old_url, secret).is_empty(),
            "地址变更后请重新输入密钥"
        );
    }
    atomic(
        &config().join(format!("{name}.json")),
        &serde_json::to_vec(&old)?,
    )
}
pub fn toolbar(v: &mut Value, c: &Value) {
    let mut buttons = vec![json!({"title":"恢复默认","key":"resetbar"})];
    for (group, label) in [("toolbar", "主栏"), ("more", "更多")] {
        if let Some(items) = c["screenshotToolbar"][group]
            .as_array()
            .or_else(|| UI["initial"]["toolbar"][group].as_array())
        {
            for (i, t) in items.iter().enumerate() {
                let t = t.as_str().unwrap_or("");
                if t == "更多" {
                    continue;
                }
                buttons.push(json!({"title":format!("{label} · {t}"),"key":format!("movebar:{group}/{i}"),"active":group=="toolbar"}));
                for (op, mark) in [("upbar", "↑"), ("downbar", "↓")] {
                    buttons.push(
                        json!({"title":format!("{mark} {t}"),"key":format!("{op}:{group}/{i}")}),
                    )
                }
            }
        }
    }
    v["buttons"] = json!(buttons)
}
pub fn reorder(c: &mut Value, op: &str, k: &str) -> Result<()> {
    if op == "resetbar" || !c["screenshotToolbar"].is_object() {
        c["screenshotToolbar"] = UI["initial"]["toolbar"].clone()
    }
    if op == "resetbar" {
        return Ok(());
    }
    let (group, index) = k.split_once('/').context("未知工具")?;
    let index = index.parse::<usize>()?;
    let order = &mut c["screenshotToolbar"];
    let items = order[group].as_array_mut().context("工具组不存在")?;
    ensure!(index < items.len(), "工具已被移动");
    match op {
        "movebar" => {
            let x = items.remove(index);
            let dst = if group == "toolbar" {
                "more"
            } else {
                "toolbar"
            };
            let dest = order[dst].as_array_mut().context("无效的工具栏")?;
            let pos = dest.iter().position(|v| v == "更多").unwrap_or(dest.len());
            dest.insert(pos, x)
        }
        "upbar" if index > 0 => items.swap(index, index - 1),
        "downbar" if index + 1 < items.len() && items[index + 1] != "更多" => {
            items.swap(index, index + 1)
        }
        _ => {}
    }
    Ok(())
}
impl Host {
    pub fn export_word(&self, key: &str) -> Result<Value> {
        let (word, meaning) = self.word.as_ref().context("请先翻译")?;
        let c = client(&self.cfg, 15)?;
        if key.starts_with("mplugin:") {
            let v = plugin::invoke(
                key,
                "wordbook",
                json!([{"sourceText":word,"translatedText":meaning}]),
            )?;
            ensure!(v["success"] == true, "发送失败")
        } else {
            let cfg = profile(key)?;
            if key == "anki" {
                let escape = |v: &str| {
                    v.replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;")
                        .replace('\n', "<br>")
                };
                let fields =
                    json!({(s(&cfg,"front")):escape(word),(s(&cfg,"back")):escape(meaning)});
                let mut req = json!({"action":"addNote","version":6,"params":{"note":{"deckName":cfg["deck"],"modelName":cfg["model"],"fields":fields,"tags":[]}}});
                if !s(&cfg, "key").is_empty() {
                    req["key"] = cfg["key"].clone()
                }
                let v: Value = c
                    .post(s(&cfg, "endpoint"))
                    .json(&req)
                    .send()?
                    .error_for_status()?
                    .json()?;
                ensure!(
                    v["error"].is_null() && !v["result"].is_null(),
                    "Anki 未添加词条"
                );
            } else {
                let res = c
                    .post("https://api.frdic.com/api/open/v1/studylist/words")
                    .header("Authorization", s(&cfg, "token"))
                    .json(&json!({"id":cfg["category"],"language":cfg["language"],"words":[word]}))
                    .send()?
                    .error_for_status()?;
                ensure!(res.status() == 201, "欧路未添加词条")
            }
        }
        Ok(json!({"status":"词条已发送"}))
    }
    pub fn download_asr(&mut self) -> Result<Value> {
        let models: Value = serde_json::from_str(include_str!("../../../asr_models.json"))?;
        let key = self.cfg["asr_model"].as_str().unwrap_or("whisper-tiny");
        let files = models[key].as_array().context("请先选择模型")?;
        let root = dirs::home_dir()
            .context("无法找到用户目录")?
            .join(".local/share/manggo-replica/offline");
        let root = if key.starts_with("qwen-") {
            root.join(key)
        } else {
            root
        };
        self.fetch_models(files, &root, "语音")?;
        if files.len() == 1 {
            self.cfg["whisper_path"] = json!(root.join(s(&files[0], "file")));
            self.save()?
        }
        Ok(json!({"status":"语音模型已就绪"}))
    }
    pub fn download_paddle(&self) -> Result<Value> {
        let mut files: Vec<Value> =
            serde_json::from_str(include_str!("../../../ocr/paddle-assets.json"))?;
        for f in &mut files {
            f["file"] = json!(
                s(f, "path")
                    .strip_prefix("paddle-1/")
                    .context("模型路径错误")?
            );
            f["digest"] = f["sha256"].clone();
        }
        self.fetch_models(&files, &Self::paddle_dir(), "PaddleOCR")?;
        Ok(json!({"status":"PaddleOCR 已就绪，可在「截图与识别」中选择"}))
    }
    fn fetch_models(&self, files: &[Value], root: &Path, label: &str) -> Result<()> {
        for (idx, file) in files.iter().enumerate() {
            check()?;
            let step = format!("{label} 模型 {}/{}", idx + 1, files.len());
            emit(json!({"status":format!("正在校验 {step}")}));
            let dest = root.join(s(file, "file"));
            let size = file["size"].as_u64().context("模型大小缺失")?;
            fs::create_dir_all(dest.parent().unwrap())?;
            if let Ok(mut existing) = fs::File::open(&dest)
                && existing.metadata()?.len() == size
            {
                let mut hash = Sha256::new();
                let mut buf = vec![0; 1048576];
                loop {
                    check()?;
                    let n = existing.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&buf[..n]);
                }
                if format!("{:x}", hash.finalize()) == file["digest"] {
                    continue;
                }
            }
            emit(json!({"status":format!("正在下载 {step}")}));
            let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
            let mut hash = Sha256::new();
            let mut res = client(&self.cfg, 3600)?
                .get(s(file, "url"))
                .send()?
                .error_for_status()?
                .take(size + 1);
            let mut buf = vec![0; 1048576];
            let mut count = 0;
            let mut prev = 0;
            loop {
                check()?;
                let n = res.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
                tmp.write_all(&buf[..n])?;
                count += n as u64;
                let progress = count * 100 / size;
                if progress != prev {
                    emit(json!({"status":format!("正在下载 {step}  {progress}%")}));
                    prev = progress
                }
            }
            ensure!(
                size == count && format!("{:x}", hash.finalize()) == file["digest"],
                "{step} 校验失败"
            );
            tmp.persist(&dest)?;
        }
        Ok(())
    }
}
