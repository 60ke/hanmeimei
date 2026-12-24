use super::*;
fn split(t: &str, limit: usize, terms: &[(String, String)]) -> Vec<(String, bool)> {
    let mut parts = vec![];
    let mut rest = t;
    while !rest.is_empty() {
        let found = terms
            .iter()
            .filter_map(|(a, b)| rest.find(a).map(|i| (i, a, b)))
            .min_by_key(|(i, a, _)| (*i, std::cmp::Reverse(a.len())));
        let n = found.map_or(rest.len(), |v| v.0);
        for mut line in rest[..n].split_inclusive('\n') {
            while !line.is_empty() {
                let mut end = line.char_indices().nth(limit).map_or(line.len(), |v| v.0);
                if end < line.len() {
                    let chunk = &line[..end];
                    if let Some((i, c)) = chunk
                        .char_indices()
                        .rev()
                        .find(|(_, c)| "。！？.!? ".contains(*c))
                    {
                        end = i + c.len_utf8()
                    }
                }
                let (part, tail) = line.split_at(end);
                parts.push((part.to_owned(), !part.trim().is_empty()));
                line = tail
            }
        }
        rest = &rest[n..];
        if let Some((_, a, b)) = found {
            parts.push((b.clone(), false));
            rest = &rest[a.len()..]
        }
    }
    parts
}
fn ms(l: &str) -> &str {
    match l {
        "auto" => "",
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        _ => l,
    }
}
fn escaped(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn unescape(t: &str) -> String {
    t.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}
fn web(
    c: &reqwest::blocking::Client,
    engine: &str,
    t: &str,
    src: &str,
    dst: &str,
) -> Result<String> {
    let req = match engine {
        "google" => c
            .get("https://translate.googleapis.com/translate_a/single")
            .query(&[
                ("client", "gtx"),
                ("sl", src),
                ("tl", dst),
                ("dt", "t"),
                ("q", t),
            ]),
        "online" => c
            .get("https://api.mymemory.translated.net/get")
            .query(&[("q", t), ("langpair", &format!("{src}|{dst}"))]),
        "microsoft" => c
            .post("https://edge.microsoft.com/translate/translatetext")
            .query(&[
                ("from", ms(src)),
                ("to", ms(dst)),
                ("isEnterpriseClient", "false"),
            ])
            .json(&[escaped(t)]),
        _ => bail!("无法识别的翻译服务"),
    };
    let v: Value = req
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.without_url())?
        .json()?;
    Ok(match engine {
        "google" => v[0]
            .as_array()
            .context("Google 返回格式异常")?
            .iter()
            .filter_map(|v| v[0].as_str())
            .collect(),
        "online" => unescape(s(&v["responseData"], "translatedText")),
        _ => unescape(s(&v[0]["translations"][0], "text")),
    })
}
impl Host {
    fn part(
        &mut self,
        client: &reqwest::blocking::Client,
        engine: &str,
        t: &str,
        src: &str,
        dst: &str,
    ) -> Result<String> {
        match engine {
            "local" => classic(t, src, dst),
            "hy" => {
                if self.local.is_none() {
                    self.local = Some(model::Local::load()?)
                }
                self.local.as_ref().unwrap().translate(t, dst)
            }
            "ecdict" => Ok(s(&store::lookup(t)?["entry"], "meaning").into()),
            e if e.starts_with("mplugin:") => {
                let value = plugin::invoke(e, "translation", json!([t, src, dst]))?;
                Ok(value
                    .as_str()
                    .or(value["text"].as_str())
                    .context("插件未返回译文")?
                    .into())
            }
            e if e.starts_with("service:") => self.custom(&e[8..], t, dst),
            _ => web(client, engine, t, src, dst),
        }
    }
    pub fn translate(&mut self, r: &Value) -> Result<Value> {
        let t = s(r, "text");
        ensure!(!t.trim().is_empty(), "请输入原文");
        let src = r["source"].as_str().unwrap_or("auto");
        let detected = if src != "auto" {
            src
        } else if t.chars().any(|c| ('一'..='鿿').contains(&c)) {
            "zh-CN"
        } else {
            "en"
        };
        let dst = match r["target"]
            .as_str()
            .or(self.cfg["gpui_target"].as_str())
            .unwrap_or("auto")
        {
            "auto" if detected.starts_with("zh") => "en",
            "auto" => "zh-CN",
            v => v,
        };
        let dst = if dst == detected && !matches!(s(&self.cfg, "secondary_target"), "" | "auto") {
            s(&self.cfg, "secondary_target")
        } else {
            dst
        }
        .to_owned();
        let engine = r["engine"]
            .as_str()
            .or(self.cfg["gpui_engine"].as_str())
            .unwrap_or("microsoft");
        let provider = if engine == "configured" {
            self.cfg["engine"].as_str().unwrap_or("local")
        } else {
            engine
        };
        let providers = if provider == "ordered" {
            self.order("translation")?
                .into_iter()
                .filter_map(|(id, on)| on.then_some(id))
                .collect()
        } else {
            vec![provider.to_string()]
        };
        let terms = fs::read_to_string(config().join("glossary.tsv")).unwrap_or_default();
        let mut list = vec![];
        if self.cfg["glossary_enabled"] != false {
            for l in terms.lines() {
                let f: Vec<_> = l.split('\t').collect();
                if f.len() >= 2
                    && !f[0].is_empty()
                    && f[0] != "原词"
                    && (f.len() == 2
                        || f.len() == 5
                            && f[4] == "1"
                            && (f[2] == "*" || f[2] == detected)
                            && (f[3] == "*" || f[3] == dst))
                {
                    list.push((f[0].into(), f[1].into()))
                }
            }
        }
        let mut results = vec![];
        let mut errors = vec![];
        for e in providers {
            if self.cfg["native_choices"][format!("visibility:{e}")] == false
                || self.cfg["translation_hidden_services"]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|k| k == &e))
            {
                continue;
            }
            let run = (|| -> Result<String> {
                let client = client(&self.cfg, 30)?;
                let mut result = String::new();
                let mut cache = HashMap::new();
                let mut sent = 0;
                let mut done = 0;
                let content = preprocess(t, &self.cfg);
                let parts = split(&content, if e == "online" { 112 } else { 480 }, &list);
                let total = parts.iter().filter(|v| v.1).count();
                for (p, work) in parts {
                    check()?;
                    if !work {
                        result.push_str(&p);
                        continue;
                    }
                    let key = p.trim();
                    if !cache.contains_key(key) {
                        let v = self.part(
                            &client,
                            &e,
                            key,
                            if matches!(e.as_str(), "online" | "local") {
                                detected
                            } else {
                                src
                            },
                            &dst,
                        )?;
                        ensure!(!v.trim().is_empty(), "未返回译文");
                        cache.insert(key.to_owned(), v);
                    }
                    check()?;
                    result.push_str(&p.replacen(key, &cache[key], 1));
                    done += 1;
                    if done < total && r["action"] == "translate" && results.is_empty() {
                        emit(json!({"delta":&result[sent..],"completed":done,"total":total}));
                        sent = result.len()
                    }
                }
                Ok(result)
            })();
            check()?;
            match run {
                Ok(v) => results.push((e, v)),
                Err(err) => errors.push(format!("{err:#}")),
            }
        }
        ensure!(
            !results.is_empty(),
            "{}",
            if errors.is_empty() {
                "请先启用翻译服务".into()
            } else {
                errors.join(" / ")
            }
        );
        let (_, value) = results.remove(0);
        self.add(
            t,
            &value,
            r["kind"].as_str().unwrap_or("input-translation"),
            false,
        )?;
        if self.cfg["remember_source"] == true {
            atomic(&config().join("last-input.txt"), t.as_bytes())?
        }
        let mut v = json!({"original":t,"result":value,"additional":results,"status":"翻译完成","markdown":self.cfg["render_markdown"]==true});
        if self.cfg["show_preprocessed"] == true {
            v["processed"] = json!(preprocess(t, &self.cfg));
        }
        match s(&self.cfg, "copy_result_mode") {
            "translated" => v["clipboard"] = json!(value),
            "original" => v["clipboard"] = json!(t),
            "both" => v["clipboard"] = json!(format!("{t}\n{value}")),
            _ => {}
        }
        Ok(v)
    }
}
#[test]
fn segments() {
    assert_eq!(
        split("abc\n\n韩梅梅!", 480, &[("韩梅梅".into(), "Han".into())]),
        vec![
            ("abc\n".into(), true),
            ("\n".into(), false),
            ("Han".into(), false),
            ("!".into(), true)
        ]
    );
    assert_eq!(split(&"文".repeat(961), 480, &[]).len(), 3);
}
fn classic(t: &str, src: &str, dst: &str) -> Result<String> {
    use ct2rs::{
        ComputeType, Config, TranslationOptions, Translator, tokenizers::sentencepiece::Tokenizer,
    };
    if src == dst {
        return Ok(t.to_owned());
    }
    let pair = match (src, dst) {
        ("zh-CN", "en") => "zh_en",
        ("en", "zh-CN") => "en_zh",
        _ => bail!("本地中英模型仅支持中英文互译"),
    };
    let root = dirs::home_dir().context("找不到用户目录")?.join(format!(
        ".local/share/manggo-replica/offline/models/translate-{pair}-1_9"
    ));
    let sp = root.join("sentencepiece.model");
    ensure!(sp.exists(), "未安装原版中英模型，可在本地模型中下载混元");
    let trans = Translator::with_tokenizer(
        root.join("model"),
        Tokenizer::from_file(&sp, &sp)?,
        &Config {
            compute_type: ComputeType::INT8,
            num_threads_per_replica: 4,
            ..Default::default()
        },
    )?;
    let options = TranslationOptions::<String, String> {
        beam_size: 4,
        max_decoding_length: 300,
        ..Default::default()
    };
    let out = trans.translate_batch(&[t], &options, None)?;
    Ok(out
        .first()
        .context("没有译文")?
        .0
        .replace('▁', " ")
        .trim()
        .into())
}
fn preprocess(t: &str, c: &Value) -> String {
    let chars: Vec<_> = t.chars().collect();
    let mut result = String::new();
    for (i, &ch) in chars.iter().enumerate() {
        let prev = if i == 0 { ' ' } else { chars[i - 1] };
        let next = chars.get(i + 1).copied().unwrap_or(' ');
        if (ch == '_'
            && c["split_underscore"] == true
            && prev.is_alphanumeric()
            && next.is_alphanumeric())
            || (ch == '-'
                && c["split_hyphen"] == true
                && prev.is_ascii_alphabetic()
                && next.is_ascii_alphabetic())
            || (ch == '\n' && c["join_lines"] == true && prev != '\n' && next != '\n')
        {
            result.push(' ');
            continue;
        }
        if ch.is_ascii_uppercase()
            && ((prev.is_ascii_lowercase()
                && c["split_lower_camel"]
                    .as_bool()
                    .unwrap_or(c["split_camel"] == true))
                || (prev.is_ascii_uppercase()
                    && next.is_ascii_lowercase()
                    && c["split_upper_camel"]
                        .as_bool()
                        .unwrap_or(c["split_camel"] == true)))
        {
            result.push(' ')
        }
        result.push(ch)
    }
    result
}
