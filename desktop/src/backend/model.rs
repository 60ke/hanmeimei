use super::*;
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
const NAME: &str = "Hy-MT2-1.8B-Q4_K_M.gguf";
const HASH: &str = "dc5f44fcf1fa496ee7ad725982c0c8c553a4de00259b53af84c4b89fb0c06699";
const SIZE: u64 = 1133080448;
pub fn path() -> PathBuf {
    if let Some(root) = std::env::var_os("HANMEIMEI_HELPER") {
        return PathBuf::from(root).join("hy").join(NAME);
    }
    let home = dirs::home_dir().unwrap_or_default();
    let mut manifests = vec![];
    for browser in [
        ".config/google-chrome",
        ".config/chromium",
        ".config/microsoft-edge",
        "Library/Application Support/Google/Chrome",
        "Library/Application Support/Microsoft Edge",
        "Library/Application Support/Chromium",
    ] {
        manifests.push(
            home.join(browser)
                .join("NativeMessagingHosts/local.duidu.chat.json"),
        );
    }
    #[cfg(windows)]
    for browser in [r"Google\Chrome", r"Chromium", r"Microsoft\Edge"] {
        if let Ok(out) = Command::new("reg")
            .args([
                "query",
                &format!(r"HKCU\Software\{browser}\NativeMessagingHosts\local.duidu.chat"),
                "/ve",
            ])
            .output()
        {
            if let Some((_, v)) = String::from_utf8_lossy(&out.stdout).split_once("REG_SZ") {
                manifests.push(v.trim().into())
            }
        }
    }
    let mut target = data().join("hy").join(NAME);
    for m in manifests {
        if let Ok(v) = read_json(&m) {
            if v["name"] == "local.duidu.chat"
                && let Some(root) = Path::new(s(&v, "path"))
                    .parent()
                    .filter(|p| p.is_absolute())
            {
                let p = root.join("hy").join(NAME);
                if p.is_file() {
                    return p;
                }
                if !target.exists() {
                    target = p
                }
            }
        }
    }
    target
}
pub fn status() -> Value {
    let p = path();
    json!({"model":if p.exists(){"已找到模型，加载时校验"}else{"尚未下载"},"location":p})
}
fn verify(p: &Path) -> Result<()> {
    let mut f = fs::File::open(p).context("请先在设置中下载混元模型")?;
    ensure!(f.metadata()?.len() == SIZE, "模型不完整");
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1024 * 1024];
    loop {
        check()?;
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n])
    }
    ensure!(format!("{:x}", hash.finalize()) == HASH, "混元模型校验失败");
    Ok(())
}
pub fn prepare(cfg: &Value) -> Result<Value> {
    let p = path();
    fs::create_dir_all(p.parent().unwrap())?;
    if verify(&p).is_err() {
        check()?;
        let part = p.with_extension("gguf.desktop.part");
        let mut f = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&part)?;
        f.try_lock().context("正在下载模型")?;
        let mut n = f.metadata()?.len();
        if n >= SIZE {
            n = 0
        }
        let mut res = client(cfg, 3600)?
            .get(format!(
                "https://huggingface.co/tencent/Hy-MT2-1.8B-GGUF/resolve/main/{NAME}"
            ))
            .header("Range", format!("bytes={n}-"))
            .send()?
            .error_for_status()?;
        if res.status() == 200 {
            n = 0
        } else {
            ensure!(
                res.headers()
                    .get("content-range")
                    .and_then(|h| h.to_str().ok())
                    .is_some_and(|v| v.starts_with(&format!("bytes {n}-"))),
                "续传位置错误"
            )
        }
        use std::io::{Seek, SeekFrom};
        f.set_len(n)?;
        f.seek(SeekFrom::Start(n))?;
        let mut buf = vec![0; 1048576];
        let mut last = 0;
        loop {
            check()?;
            let count = res.read(&mut buf)?;
            if count == 0 {
                break;
            }
            n += count as u64;
            ensure!(n <= SIZE, "模型文件过大");
            f.write_all(&buf[..count])?;
            let pct = n * 100 / SIZE;
            if pct != last {
                emit(json!({"progress":pct}));
                last = pct
            }
        }
        f.sync_all()?;
        verify(&part)?;
        drop(f);
        fs::rename(part, &p)?;
    }
    Ok(json!({"model":"模型已就绪","location":p,"status":"校验通过"}))
}
pub struct Local {
    backend: LlamaBackend,
    model: LlamaModel,
}
impl Local {
    pub fn load() -> Result<Self> {
        let p = path();
        verify(&p)?;
        let mut backend = LlamaBackend::init()?;
        backend.void_logs();
        let model = LlamaModel::load_from_file(
            &backend,
            p,
            &LlamaModelParams::default().with_n_gpu_layers(0),
        )?;
        Ok(Self { backend, model })
    }
    pub fn translate(&self, text: &str, target: &str) -> Result<String> {
        let lang = match target {
            "en" => "英语",
            "zh-CN" => "简体中文",
            _ => bail!("混元仅支持中英文目标"),
        };
        let v = self.model.vocab();
        let mut prompt = v.tokenize(
            "<｜hy_begin▁of▁sentence｜><｜hy_User｜>".as_bytes(),
            false,
            true,
        );
        prompt.extend(
            v.tokenize(
                format!(
                    "将以下文本翻译为{lang}，注意只需要输出翻译后的结果，不要额外解释：\n\n{text}"
                )
                .as_bytes(),
                false,
                false,
            ),
        );
        prompt.extend(v.tokenize("<｜hy_Assistant｜>".as_bytes(), false, true));
        let end = v.tokenize("<｜hy_place▁holder▁no▁2｜>".as_bytes(), false, true);
        ensure!(prompt.len() < 3500, "段落过长");
        let threads = std::thread::available_parallelism().map_or(4, |t| t.get().min(8)) as i32;
        let mut ctx = self.model.new_context(
            &self.backend,
            LlamaContextParams::default()
                .with_n_ctx(std::num::NonZeroU32::new(4096))
                .with_n_batch(4096)
                .with_n_threads(threads)
                .with_n_threads_batch(threads),
        )?;
        let mut batch = LlamaBatch::new(4096, 1);
        batch.add_sequence(&prompt, 0, false)?;
        let mut sampler = LlamaSampler::greedy();
        let mut bytes = vec![];
        for pos in prompt.len()..4096.min(prompt.len() + 1900) {
            check()?;
            ctx.decode(&mut batch)?;
            let tok = sampler.sample(&ctx, -1);
            if v.is_eog(tok) || end == [tok] {
                return Ok(String::from_utf8(bytes)?.trim().into());
            }
            bytes.extend(v.token_to_piece(tok, false, None));
            batch.clear();
            batch.add(tok, pos as i32, &[0], true)?;
        }
        bail!("段落过长，请缩短后重试")
    }
}
