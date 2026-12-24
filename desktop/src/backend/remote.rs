use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io::Read;
fn suffix(url: &str, end: &str) -> String {
    let root = url.trim_end_matches('/');
    if root.ends_with(end) {
        root.into()
    } else {
        format!("{root}{end}")
    }
}
impl Host {
    pub fn service(&self, id: &str) -> Result<(String, String, String, String)> {
        let db = settings::services()?;
        Ok(db.query_row("SELECT kind,endpoint,model,coalesce(token,'') FROM services JOIN vault.credentials USING(id) WHERE id=?",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?)
    }
    pub fn custom(&self, id: &str, t: &str, dst: &str) -> Result<String> {
        self.prompt(id, t, dst, None)
    }
    pub fn prompt(&self, id: &str, t: &str, dst: &str, img: Option<&Path>) -> Result<String> {
        let (kind, url, model, token) = self.service(id)?;
        let c = client(&self.cfg, 90)?;
        let prompt = if img.is_some() {
            if t.is_empty() {
                "Transcribe visible text in reading order. Return only the text.".into()
            } else {
                "Answer the question about the attached image.".into()
            }
        } else {
            format!("Translate to {dst}. Output only the translation.")
        };
        let encoded = if let Some(p) = img {
            ensure!(p.metadata()?.len() <= 16777216, "图片超过 16 MiB");
            let mut b = std::io::Cursor::new(Vec::new());
            image::open(p)?.write_to(&mut b, image::ImageFormat::Png)?;
            Some(STANDARD.encode(b.into_inner()))
        } else {
            None
        };
        let req=match kind.as_str(){
 "anthropic"=>{let content=if let Some(base)=encoded{json!([{"type":"image","source":{"type":"base64","media_type":"image/png","data":base}},{"type":"text","text":if t.is_empty(){&prompt}else{t}}])}else{json!(t)};
 c.post(suffix(&url,"/messages")).header("x-api-key",token).header("anthropic-version","2023-06-01").json(&json!({"model":model,"system":prompt,"max_tokens":4096,"messages":[{"role":"user","content":content}]}))},
 "gemini"=>{let mut parts=vec![json!({"text":t})];if let Some(base)=encoded{parts.push(json!({"inlineData":{"mimeType":"image/png","data":base}}))}
 c.post(format!("{}/models/{model}:generateContent",url.trim_end_matches('/'))).header("x-goog-api-key",token).json(&json!({"systemInstruction":{"parts":[{"text":prompt}]},"contents":[{"parts":parts}]}))},
 "deepl"=>c.post(suffix(&url,"/translate")).header("Authorization",format!("DeepL-Auth-Key {token}")).json(&json!({"text":[t],"target_lang":dst.to_uppercase()})),
 "deeplx"=>c.post(suffix(&url,"/translate")).bearer_auth(token).json(&json!({"text":t,"source_lang":"auto","target_lang":dst.split('-').next().unwrap().to_uppercase()})),
 "lingva"=>{let mut u=reqwest::Url::parse(&url)?;u.path_segments_mut().map_err(|_|anyhow::anyhow!("无效的地址"))?.pop_if_empty().extend(["api","v1","auto",dst,t]);c.get(u)},
 "openai"|"aihubmix"|"siliconflow"|"deepseek"|"qwen"|"mimo"|"kimi"|"zhipu"|"glm-ocr"|"deepseek-ocr"|"zhipu-ocr"=>{
 let content=if let Some(base)=encoded{json!([{"type":"text","text":if t.is_empty(){&prompt}else{t}},{"type":"image_url","image_url":{"url":format!("data:image/png;base64,{base}")}}])}else{json!(t)};
 let mut b=c.post(suffix(&url,"/chat/completions"));if !token.is_empty(){b=b.bearer_auth(token)}b.json(&json!({"model":model,"messages":[{"role":"system","content":prompt},{"role":"user","content":content}]}))},
 _=>bail!("此服务的专用协议尚未迁移，未发送数据")
 };
        let v: Value = req.send()?.error_for_status()?.json()?;
        Ok(v["choices"][0]["message"]["content"]
            .as_str()
            .or(v["content"][0]["text"].as_str())
            .or(v["translations"][0]["text"].as_str())
            .or(v["candidates"][0]["content"]["parts"][0]["text"].as_str())
            .or(v["translation"].as_str())
            .or(v["data"].as_str())
            .context("服务响应格式不匹配")?
            .into())
    }
    pub fn extract(&self, p: &Path) -> Result<String> {
        let engine = self.cfg["ocr_engine"]
            .as_str()
            .unwrap_or_else(|| Self::ocr_default());
        let providers = if engine == "ordered" {
            self.order("ocr")?
                .into_iter()
                .filter_map(|(id, on)| on.then_some(id))
                .collect()
        } else {
            vec![engine.to_string()]
        };
        let mut errors = vec![];
        for id in providers {
            check()?;
            let result = match id.as_str() {
                "paddle" => self.paddle_tsv(p).map(|tsv| {
                    tsv.lines()
                        .skip(1)
                        .filter_map(|r| r.splitn(12, '\t').nth(11))
                        .collect::<Vec<_>>()
                        .join("\n")
                }),
                "tesseract" => self.tesseract(p),
                v if v.starts_with("service:") => self.prompt(&v[8..], "", "", Some(p)),
                v if v.starts_with("mplugin:") => {
                    plugin::invoke(v, "ocr", json!([STANDARD.encode(fs::read(p)?), "auto"]))
                        .map(|v| s(&v, "text").to_string())
                }
                _ => bail!("无法识别的 OCR 服务"),
            };
            match result {
                Ok(t) if !t.is_empty() => return Ok(t),
                Err(e) => errors.push(e.to_string()),
                _ => {}
            }
        }
        bail!("未识别到文字 {}", errors.join(" / "))
    }
    pub fn custom_voice(&self, provider: &str, t: &str) -> Result<Vec<u8>> {
        if provider.starts_with("mplugin:") {
            let result = plugin::invoke(provider, "speech", json!([t, "auto"]))?;
            return Ok(STANDARD.decode(s(&result, "base64"))?);
        }
        let (kind, url, model, token) = self.service(provider.trim_start_matches("service:"))?;
        ensure!(
            matches!(kind.as_str(), "openai" | "openai-tts" | "compatible-tts"),
            "该语音协议尚未迁移"
        );
        let mut b = client(&self.cfg, 60)?.post(suffix(&url, "/audio/speech"));
        if !token.is_empty() {
            b = b.bearer_auth(token)
        }
        Ok(b.json(&json!({"model":model,"input":t,"voice":self.cfg["voice"].as_str().filter(|v|!v.is_empty()).unwrap_or("alloy"),"response_format":"mp3"})).send()?.error_for_status()?.bytes()?.to_vec())
    }
    pub fn dav(&mut self, cmd: &str) -> Result<Value> {
        let cfg = helpers::profile("webdav")?;
        let url = format!("{}/", s(&cfg, "url").trim_end_matches('/'));
        let c = client(&self.cfg, 120)?;
        let name = cmd.strip_prefix("dav:").unwrap_or("");
        let auth = |r: reqwest::blocking::RequestBuilder| {
            r.basic_auth(s(&cfg, "username"), Some(s(&cfg, "password")))
        };
        if cmd == "upload" {
            let p = self.backup()?;
            let name = p.file_stem().unwrap().to_string_lossy();
            auth(c.put(format!("{url}{name}.mgbak")))
                .header("If-None-Match", "*")
                .body(fs::File::open(p.clone())?)
                .send()?
                .error_for_status()?;
            return Ok(json!({"status":"已上传备份"}));
        }
        let re = regex::Regex::new(r"^[a-zA-Z0-9_.-]{1,190}\.mgbak$")?;
        if cmd == "listdav" {
            let mut xml = String::new();
            auth(c.request(reqwest::Method::from_bytes(b"PROPFIND")?, &url))
                .header("Depth", "1")
                .send()?
                .error_for_status()?
                .take(4 * 1024 * 1024)
                .read_to_string(&mut xml)?;
            let mut buttons = vec![];
            for part in xml.split(['<', '>']) {
                if let Some(n) = part.rsplit('/').next()
                    && re.is_match(n)
                {
                    buttons.push(json!({"title":n,"key":format!("dav:{n}")}))
                }
            }
            return Ok(
                json!({"panel":"webdav","buttons":buttons,"fields":[],"note":"选择备份查看恢复选项"}),
            );
        }
        ensure!(re.is_match(name), "无效文件名");
        let p = self.tmp.path().join("webdav.zip");
        let mut res = auth(c.get(format!("{url}{name}")))
            .send()?
            .error_for_status()?
            .take(536870913);
        ensure!(
            std::io::copy(&mut res, &mut fs::File::create(&p)?)? <= 536870912,
            "备份过大"
        );
        self.transfer(&json!({"value":"restore"}), &p)
    }
}
