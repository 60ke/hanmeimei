use super::*;
use edge_tts_rust::{EdgeTtsClient, SpeakOptions};
use std::process::Stdio;
pub fn run(c: &mut Command) -> Result<String> {
    let o = c
        .output()
        .with_context(|| format!("无法运行 {}", c.get_program().to_string_lossy()))?;
    check()?;
    ensure!(
        o.status.success(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
            .chars()
            .take(200)
            .collect::<String>()
    );
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
pub fn inference() -> Result<Command> {
    let exe = std::env::current_exe()?.with_file_name(format!(
        "hanmeimei-inference{}",
        std::env::consts::EXE_SUFFIX
    ));
    Ok(Command::new(exe))
}
fn util(name: &str) -> Command {
    let d = dirs::home_dir()
        .unwrap_or_default()
        .join(".local/lib/manggo-replica/deps/usr");
    let bin = d.join("bin").join(name);
    if !bin.exists() {
        return Command::new(name);
    }
    let mut c = Command::new(bin);
    let lib = d.join("lib/x86_64-linux-gnu");
    c.env("LD_LIBRARY_PATH", &lib);
    if name == "whisper-cli" {
        let cpu = lib.join("ggml/backends0/libggml-cpu-x64.so");
        if cpu.is_file() {
            c.env("GGML_BACKEND_PATH", cpu);
        }
    }
    c
}
fn capture(p: &Path) -> Result<()> {
    std::thread::sleep(Duration::from_millis(220));
    if cfg!(target_os = "macos") {
        run(Command::new("screencapture").args(["-i", "-x"]).arg(p))?;
    } else if cfg!(windows) {
        run(Command::new("powershell").env("HMM_SHOT",p).args(["-NoProfile","-STA","-Command",r#"Add-Type -AssemblyName System.Windows.Forms; Add-Type -Name Clip -Namespace Native -MemberDefinition '[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();'; $seq=[Native.Clip]::GetClipboardSequenceNumber(); Start-Process 'ms-screenclip:'; for($i=0;$i -lt 600;$i++){Start-Sleep -Milliseconds 150; if($seq -ne [Native.Clip]::GetClipboardSequenceNumber() -and [Windows.Forms.Clipboard]::ContainsImage()){[Windows.Forms.Clipboard]::GetImage().Save($env:HMM_SHOT,[Drawing.Imaging.ImageFormat]::Png); break}}"#]))?;
    } else {
        let status = Command::new("spectacle")
            .args(["-i", "-b", "-n", "-r", "-o"])
            .arg(p)
            .status()
            .or_else(|_| {
                Command::new("gnome-screenshot")
                    .args(["-a", "-f"])
                    .arg(p)
                    .status()
            })
            .context("请安装 Spectacle 或 gnome-screenshot")?;
        ensure!(status.success(), "已取消截图")
    }
    for _ in 0..20 {
        if image::image_dimensions(p).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(60))
    }
    bail!("已取消截图")
}
impl Host {
    pub fn paddle_dir() -> PathBuf {
        std::env::var_os("MANGGO_REPLICA_OCR_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                dirs::home_dir()
                    .unwrap_or_default()
                    .join(".local/share/manggo-replica/ocr/paddle-1")
            })
    }
    pub fn ocr_default() -> &'static str {
        if Self::paddle_dir()
            .join("pp-ocrv6-small/PP-OCRv6_small_det.onnx")
            .is_file()
        {
            "paddle"
        } else {
            "tesseract"
        }
    }
    pub fn paddle_tsv(&self, p: &Path) -> Result<String> {
        let dir = Self::paddle_dir();
        ensure!(
            dir.is_dir(),
            "未找到 PaddleOCR 模型，请安装模型或选择 Tesseract"
        );
        run(inference()?
            .arg("ocr")
            .arg(dir)
            .arg(p)
            .arg(s(&self.cfg, "paddle_language")))
    }
    pub fn tesseract_cmd(&self, p: &Path) -> Command {
        let td = dirs::home_dir()
            .unwrap_or_default()
            .join(".local/share/manggo-replica/offline/tessdata");
        let mut cmd = Command::new("tesseract");
        if td.join("eng.traineddata").exists() {
            cmd.env("TESSDATA_PREFIX", td);
        }
        let langs = self.cfg["ocr_language"].as_str().unwrap_or("chi_sim+eng");
        cmd.arg(p).args(["stdout", "-l", langs]);
        cmd
    }
    pub fn tesseract(&self, p: &Path) -> Result<String> {
        let t = run(&mut self.tesseract_cmd(p)).context("识别失败，请检查 Tesseract 和语言包")?;
        ensure!(!t.is_empty(), "未识别到文字，请重新框选");
        Ok(t)
    }
    fn speech(&self, t: &str, k: &str) -> Result<Value> {
        ensure!(!t.is_empty(), "暂无朗读内容");
        let voice = match k {
            "uk" => "en-GB-SoniaNeural",
            "us" => "en-US-JennyNeural",
            _ if t.chars().any(|c| ('一'..='鿿').contains(&c)) => "zh-CN-XiaoxiaoNeural",
            _ => "en-US-JennyNeural",
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let p = self.tmp.path().join("speech.mp3");
        let mut audio = vec![];
        let service = s(&self.cfg, "speech_service");
        if k.is_empty() && !service.is_empty() {
            if service == "ordered" {
                let mut last = None;
                for (id, on) in self.order("speech")? {
                    if !on {
                        continue;
                    }
                    if id.is_empty() {
                        break;
                    }
                    match self.custom_voice(&id, t) {
                        Ok(v) => {
                            audio = v;
                            break;
                        }
                        Err(e) => last = Some(e),
                    }
                }
                if audio.is_empty()
                    && let Some(err) = last
                {
                    return Err(err);
                }
            } else {
                audio = self.custom_voice(service, t)?
            }
        }
        if audio.is_empty() {
            let chars: Vec<char> = t.chars().collect();
            for piece in chars.chunks(600) {
                check()?;
                let text = piece.iter().collect::<String>();
                let bytes = rt.block_on(async {
                    let c = EdgeTtsClient::new()?;
                    c.synthesize(
                        text,
                        SpeakOptions {
                            voice: voice.into(),
                            output_format: "audio-24khz-48kbitrate-mono-mp3".into(),
                            ..Default::default()
                        },
                    )
                    .await
                })?;
                audio.extend(bytes.audio);
            }
        }
        ensure!(!audio.is_empty(), "未获取到语音");
        fs::write(&p, audio)?;
        check()?;
        if cfg!(target_os = "macos") {
            run(Command::new("afplay").arg(&p))?;
        } else if cfg!(windows) {
            run(Command::new("powershell").env("HMM_AUDIO",&p).args(["-NoProfile","-Command","Add-Type -AssemblyName PresentationCore; $p=New-Object System.Windows.Media.MediaPlayer; $p.Open([Uri]$env:HMM_AUDIO); $p.Play(); Start-Sleep -Milliseconds 600; while($p.Position -lt $p.NaturalDuration.TimeSpan){Start-Sleep -Milliseconds 100}; $p.Close()"]))?;
        } else {
            let mut child = Command::new("ffplay")
                .args(["-v", "error", "-nodisp", "-autoexit"])
                .arg(&p)
                .spawn()
                .or_else(|_| Command::new("mpv").arg("--no-video").arg(&p).spawn())?;
            loop {
                if let Some(status) = child.try_wait()? {
                    ensure!(status.success(), "播放失败");
                    break;
                }
                if check().is_err() {
                    let _ = child.kill();
                    let _ = child.wait();
                    check()?
                }
                std::thread::sleep(Duration::from_millis(60))
            }
        }
        Ok(json!({"status":"朗读完成"}))
    }
    fn dictate(&self) -> Result<Value> {
        use std::io::Write;
        let p = self.tmp.path().join("voice.wav");
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-loglevel", "error", "-y", "-f"]);
        let device = match s(&self.cfg, "microphone") {
            "" | "默认" => "default",
            d => d,
        };
        if cfg!(target_os = "macos") {
            cmd.args(["avfoundation", "-i", ":0"]);
        } else if cfg!(windows) {
            cmd.args(["dshow", "-i", &format!("audio={device}")]);
        } else {
            cmd.args(["pulse", "-i", device]);
        }
        let mut child = cmd
            .args([
                "-ac",
                "1",
                "-ar",
                "16000",
                "-t",
                self.cfg["seconds"].as_str().unwrap_or("60"),
            ])
            .arg(&p)
            .stdin(Stdio::piped())
            .spawn()?;
        RECORD.store(true, Ordering::Release);
        emit(json!({"recording":true,"status":"正在录音，再次点击麦克风结束"}));
        while RECORD.load(Ordering::Acquire) && child.try_wait()?.is_none() {
            std::thread::sleep(Duration::from_millis(80))
        }
        RECORD.store(false, Ordering::Release);
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
        }
        ensure!(child.wait()?.success(), "无法录音，请检查麦克风");
        check()?;
        emit(json!({"recording":false,"status":"正在识别语音…"}));
        let text = self.recognize(&p)?;
        Ok(json!({"draft":text,"status":"识别完成"}))
    }
    pub fn recognize(&self, p: &Path) -> Result<String> {
        let home = dirs::home_dir().context("找不到用户目录")?;
        let root = home.join(".local/share/manggo-replica/offline");
        let key = self.cfg["asr_model"].as_str().unwrap_or("whisper-tiny");
        let models: Value = serde_json::from_str(include_str!("../../../asr_models.json"))?;
        let files = models[key].as_array().context("未支持的语音模型")?;
        let text = if key.starts_with("qwen-") {
            let dir = root.join(key);
            for file in files {
                ensure!(
                    fs::metadata(dir.join(s(file, "file")))
                        .ok()
                        .map(|m| m.len())
                        == file["size"].as_u64(),
                    "请先完整下载 {key}"
                );
            }
            run(inference()?.arg("qwen").arg(dir).arg(p))?
        } else {
            let file = s(&files[0], "file");
            let custom =
                s(&self.cfg, "whisper_path").replacen("~/", &format!("{}/", home.display()), 1);
            let candidate = PathBuf::from(custom);
            let model = if candidate.is_file()
                && (candidate.parent() != Some(root.as_path()) || candidate.ends_with(file))
            {
                candidate
            } else {
                root.join(file)
            };
            ensure!(model.is_file(), "请先下载 {key}");
            run(util("whisper-cli")
                .arg("-m")
                .arg(model)
                .args([
                    "-l",
                    self.cfg["voice_language"].as_str().unwrap_or("auto"),
                    "-nt",
                    "-np",
                    "-f",
                ])
                .arg(p))?
        };
        ensure!(!text.is_empty(), "没有识别到语音");
        Ok(text)
    }
    fn preview(&mut self, p: PathBuf, fresh: bool) -> Result<Value> {
        let size = image::image_dimensions(&p)?;
        if fresh {
            self.undo.clear();
            self.redo.clear()
        }
        self.undo.push(p.clone());
        Ok(json!({"image":p,"dimensions":size,"fresh":fresh}))
    }
    fn file(&mut self, r: &Value) -> Result<Value> {
        let p = PathBuf::from(r["paths"][0].as_str().context("请选择文件")?);
        match s(r, "value") {
            "editor" => self.preview(p, true),
            "image" => Ok(json!({"input":self.extract(&p)?,"kind":"image-translation"})),
            "document" => {
                let t = if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
                    run(Command::new("pdftotext").arg(&p).arg("-"))?
                } else {
                    fs::read_to_string(&p)?
                };
                Ok(json!({"input":t,"kind":"document-translation"}))
            }
            "saveimage" => {
                image::open(self.undo.last().context("没有图片")?)?.save(p)?;
                Ok(json!({"status":"图片已保存"}))
            }
            "stitch" => {
                let mut images = vec![];
                for item in r["paths"].as_array().unwrap() {
                    images.push(image::open(item.as_str().context("图片路径错误")?)?.to_rgba8())
                }
                let width = images.iter().map(|v| v.width()).max().unwrap_or(0);
                let height = images.iter().map(|v| v.height()).sum::<u32>();
                ensure!(width as u64 * (height as u64) < 150000000, "图片过大");
                let mut img = image::RgbaImage::new(width, height);
                let mut y = 0;
                for part in images {
                    image::imageops::replace(&mut img, &part, 0, y);
                    y += part.height() as i64
                }
                let out = self.tmp.path().join("merged.png");
                img.save(&out)?;
                self.preview(out, true)
            }
            _ => self.transfer(r, &p),
        }
    }
    pub fn media(&mut self, r: &Value) -> Result<Value> {
        let k = s(r, "value");
        match s(r, "action") {
            "pronounce" | "speak" => self.speech(s(r, "text"), k),
            "dictate" => self.dictate(),
            "file" => self.file(r),
            "wordimage" => {
                let png: Vec<u8> = self.db.query_row(
                    "SELECT png FROM images WHERE entry_id=?",
                    [&r["value"].to_string().trim_matches('"')],
                    |r| r.get(0),
                )?;
                let p = self.tmp.path().join("history.png");
                fs::write(&p, png)?;
                self.preview(p, true)
            }
            "undo" | "redo" | "edit" | "picture" | "imageocr" => self.picture(r),
            "tool" => {
                if k == "local" {
                    return Ok(json!({"activate":true}));
                }
                if k == "voice" {
                    return self.dictate();
                }
                if matches!(
                    k,
                    "local-selection"
                        | "speak"
                        | "translate-copy"
                        | "replace"
                        | "field"
                        | "copy-selection"
                ) {
                    let text = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                        run(Command::new("wl-paste").args(["-p", "-n"]))?
                    } else {
                        run(Command::new("xclip").args(["-selection", "primary", "-o"]))?
                    };
                    if k == "speak" {
                        return self.speech(&text, "");
                    }
                    if k == "copy-selection" {
                        return Ok(json!({"clipboard":text}));
                    }
                    if k == "translate-copy" {
                        let mut v =
                            self.translate(&json!({"text":text,"kind":"selection-translation"}))?;
                        v["clipboard"] = v["result"].clone();
                        return Ok(v);
                    }
                    return Ok(json!({"input":text,"kind":"selection-translation"}));
                }
                ensure!(
                    matches!(
                        k,
                        "shot"
                            | "shot-copy"
                            | "capture"
                            | "pin"
                            | "capture-copy"
                            | "ocr"
                            | "ocr-copy"
                            | "overlay"
                            | "barcode"
                            | "scroll"
                    ),
                    "无法识别的工具"
                );
                let p = self.tmp.path().join(format!("shot-{}.png", stamp()));
                if k == "scroll" {
                    std::thread::sleep(Duration::from_millis(350));
                    picture::screen(&p)?;
                } else {
                    capture(&p)?;
                }
                if self.cfg["save_captures"] == true {
                    let dir = data().join("captures");
                    fs::create_dir_all(&dir)?;
                    fs::copy(&p, dir.join(p.file_name().unwrap()))?;
                }
                if k == "capture-copy" {
                    return Ok(json!({"copy_path":p,"status":"截图已复制"}));
                }
                if matches!(k, "capture" | "pin" | "scroll" | "overlay" | "barcode") {
                    let mut v = self.preview(p, true)?;
                    v["pin"] = json!(k == "pin");
                    v["scroll"] = json!(k == "scroll");
                    if matches!(k, "overlay" | "barcode") {
                        return self.picture(&json!({"action":"picture","value":k}));
                    }
                    return Ok(v);
                }
                let text = self.extract(&p)?;
                match k {
                    "ocr" | "ocr-copy" => {
                        let mut v = json!({"draft":text,"ocr":true,"status":"识别完成"});
                        if k == "ocr-copy" {
                            v["clipboard"] = json!(text)
                        }
                        Ok(v)
                    }
                    "shot-copy" => {
                        let mut v =
                            self.translate(&json!({"text":text,"kind":"screenshot-translation"}))?;
                        v["clipboard"] = v["result"].clone();
                        Ok(v)
                    }
                    _ => Ok(json!({"input":text,"kind":"screenshot-translation","floating":true})),
                }
            }
            _ => bail!("未识别操作"),
        }
    }
    fn picture(&mut self, r: &Value) -> Result<Value> {
        let a = s(r, "action");
        let k = s(r, "value");
        if a == "undo" && self.undo.len() > 1 {
            self.redo.push(self.undo.pop().unwrap())
        }
        if a == "redo"
            && let Some(p) = self.redo.pop()
        {
            self.undo.push(p)
        }
        let p = self.undo.last().context("请打开图片")?.clone();
        let view = |p: &Path| -> Result<Value> {
            Ok(json!({"image":p,"dimensions":image::image_dimensions(p)?}))
        };
        if a == "edit" {
            let pts: Vec<(f32, f32)> = serde_json::from_value(r["points"].clone())?;
            ensure!(pts.len() == 2, "请选择区域");
            let ((x, y), (u, v)) = (pts[0], pts[1]);
            let (l, t, w, h) = (
                x.min(u) as u32,
                y.min(v) as u32,
                (x - u).abs().max(1.) as u32,
                (y - v).abs().max(1.) as u32,
            );
            let mut img = image::open(&p)?.to_rgba8();
            ensure!(l < img.width() && t < img.height(), "超出图片范围");
            let w = w.min(img.width() - l);
            let h = h.min(img.height() - t);
            let out = self.tmp.path().join(format!("edit-{}.png", stamp()));
            match s(r, "mode") {
                "crop" => img = image::imageops::crop_imm(&img, l, t, w, h).to_image(),
                "blur" => {
                    let part = image::imageops::blur(
                        &image::imageops::crop_imm(&img, l, t, w, h).to_image(),
                        9.,
                    );
                    image::imageops::replace(&mut img, &part, l as i64, t as i64)
                }
                "redact" | "highlight" => {
                    for i in l..l + w {
                        for j in t..t + h {
                            let col = img.get_pixel_mut(i, j);
                            if r["mode"] == "redact" {
                                col.0 = [0, 0, 0, 255]
                            } else {
                                col.0[2] /= 3
                            }
                        }
                    }
                }
                "scroll" => {
                    img = picture::scroll(
                        &self.tmp.path().join("screen.png"),
                        [l, t, w, h],
                        img.dimensions(),
                    )?
                }
                mode => picture::paint(&mut img, mode, (x, y), (u, v), r, &self.cfg)?,
            }
            img.save(&out)?;
            self.redo.clear();
            return self.preview(out, false);
        }
        match k {
            "copy" => Ok(json!({"copy_path":p,"status":"已复制"})),
            "source" => view(&self.undo[0]),
            "layer" => Ok(json!({"layer":self.extract(&p)?})),
            "quick" => {
                let dir = dirs::picture_dir().unwrap_or(data());
                fs::create_dir_all(&dir)?;
                let dest = dir.join(format!("韩梅梅-{}.png", stamp()));
                image::open(p)?.save(&dest)?;
                Ok(json!({"status":format!("已保存到 {}",dest.display())}))
            }
            "barcode" => Ok(json!({"draft":run(util("ZXingReader").arg(p))?})),
            "ocr" => Ok(json!({"draft":self.extract(&p)?,"ocr":true})),
            "overlay" => {
                let out = self.tmp.path().join(format!("overlay-{}.png", stamp()));
                self.overlay(&p, &out)?;
                self.redo.clear();
                self.preview(out, false)
            }
            "vision" => self.panel("vision"),
            _ if a == "imageocr" => {
                Ok(json!({"input":self.extract(&p)?,"kind":"image-translation"}))
            }
            _ => view(&p),
        }
    }
}
fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
