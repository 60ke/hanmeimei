use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        LazyLock, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
mod helpers;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::restore_capture;
mod media;
mod model;
mod picture;
pub mod plugin;
mod remote;
pub mod resources;
mod settings;
mod store;
mod sync;
mod transfer;
mod translate;
pub fn resident() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::RESIDENT.load(Ordering::Acquire)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}
static UI: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../assets/controls.json")).unwrap());
static REQUESTS: OnceLock<std::sync::mpsc::Sender<Value>> = OnceLock::new();
static EVENTS: OnceLock<async_channel::Sender<Value>> = OnceLock::new();
static CANCEL: AtomicBool = AtomicBool::new(false);
static RECORD: AtomicBool = AtomicBool::new(false);
fn check() -> Result<()> {
    ensure!(!CANCEL.load(Ordering::Acquire), "已取消");
    Ok(())
}
fn emit(v: Value) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.send_blocking(v);
    }
}
pub fn request(v: Value) {
    match s(&v, "action") {
        "cancel" => {
            CANCEL.store(true, Ordering::Release);
            RECORD.store(false, Ordering::Release);
            return;
        }
        "dictate" if RECORD.swap(false, Ordering::AcqRel) => return,
        "quit" => {
            emit(json!({"exit":true}));
            return;
        }
        _ => {}
    }
    if let Some(q) = REQUESTS.get() {
        let _ = q.send(v);
    }
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn root(key: &str, fallback: &str) -> PathBuf {
    std::env::var_os(key)
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(fallback))
        .join("manggo-replica")
}
fn data() -> PathBuf {
    root("XDG_DATA_HOME", ".local/share")
}
fn config() -> PathBuf {
    root("XDG_CONFIG_HOME", ".config")
}
fn read_json(p: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
fn atomic(p: &Path, b: &[u8]) -> Result<()> {
    use std::io::Write;
    let folder = p.parent().context("文件路径错误")?;
    fs::create_dir_all(folder)?;
    let mut t = tempfile::NamedTempFile::new_in(folder)?;
    t.write_all(b)?;
    t.as_file().sync_all()?;
    t.persist(p)?;
    Ok(())
}
fn client(cfg: &Value, seconds: u64) -> Result<reqwest::blocking::Client> {
    let mut b = reqwest::blocking::Client::builder()
        .user_agent("Hanmeimei/0.2")
        .timeout(Duration::from_secs(seconds))
        .connect_timeout(Duration::from_secs(12));
    match s(cfg, "proxy_mode") {
        "direct" => b = b.no_proxy(),
        "manual" => {
            let mut p = reqwest::Proxy::all(s(cfg, "proxy_url"))?;
            if cfg["proxy_auth"] == true {
                p = p.basic_auth(s(cfg, "proxy_user"), s(cfg, "proxy_password"))
            }
            b = b.proxy(p)
        }
        _ => {}
    }
    Ok(b.build()?)
}
struct Host {
    word: Option<(String, String)>,
    cfg: Value,
    db: rusqlite::Connection,
    local: Option<model::Local>,
    tmp: tempfile::TempDir,
    undo: Vec<PathBuf>,
    redo: Vec<PathBuf>,
}
impl Host {
    fn new() -> Result<Self> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let p = config().join("settings.json");
        let cfg = if p.exists() {
            read_json(&p).context("配置文件损坏，已停止写入")?
        } else {
            json!({})
        };
        ensure!(cfg.is_object(), "配置格式错误");
        Ok(Self {
            word: None,
            cfg,
            db: store::open()?,
            local: None,
            tmp: tempfile::tempdir()?,
            undo: vec![],
            redo: vec![],
        })
    }
    fn save(&self) -> Result<()> {
        atomic(
            &config().join("settings.json"),
            &serde_json::to_vec_pretty(&self.cfg)?,
        )
    }
    fn dispatch(&mut self, r: &Value) -> Result<Value> {
        let a = s(r, "action");
        let k = s(r, "value");
        let t = s(r, "text");
        match a {
            "init" => Ok(self.initial()),
            "place" | "remember" | "place_capture" => Ok(Value::Null),
            "model" => Ok(model::status()),
            "prepare" => model::prepare(&self.cfg),
            "lookup" => store::lookup(t),
            "save" => {
                self.add(t, s(r, "result"), "input-translation", true)?;
                Ok(json!({"status":"已加入生词本"}))
            }
            "records" => self.records(r),
            "translate" => self.translate(r),
            "wordtranslate" => {
                let mut v = store::lookup(t)?;
                v["entry"]["meaning"] = self.translate(r)?["result"].clone();
                Ok(v)
            }
            "panel" => self.panel(k),
            "sendword" => {
                self.word = Some((t.into(), s(r, "result").into()));
                self.panel("sendword")
            }
            "reading" | "change" | "selection" | "shortcuts" | "theme" | "engine" | "target" => {
                self.change(r)
            }
            _ => self.media(r),
        }
    }
}
pub fn start() -> async_channel::Receiver<Value> {
    let (tx, rx) = async_channel::unbounded();
    let (q, requests) = std::sync::mpsc::channel();
    EVENTS.set(tx).unwrap();
    REQUESTS.set(q).unwrap();
    std::thread::spawn(move || {
        let mut host = match Host::new() {
            Ok(h) => h,
            Err(e) => {
                emit(json!({"error":format!("{e:#}")}));
                return;
            }
        };
        emit(host.initial());
        if host.cfg["open_settings_on_start"] == true {
            emit(json!({"invoke":"panel:open:advanced"}))
        }
        #[cfg(target_os = "linux")]
        linux::start(&host.cfg);
        if host.cfg["remember_source"] == true
            && let Ok(t) = fs::read_to_string(config().join("last-input.txt"))
        {
            emit(json!({"draft":t}))
        }
        loop {
            let r = match requests.recv_timeout(Duration::from_secs(180)) {
                Ok(r) => r,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    host.local = None;
                    continue;
                }
                Err(_) => break,
            };
            CANCEL.store(false, Ordering::Release);
            let busy = matches!(
                s(&r, "cmd"),
                "download_paddle"
                    | "download_asr"
                    | "dictionary"
                    | "dictionary_extended"
                    | "sync"
                    | "upload"
            ) || matches!(
                s(&r, "action"),
                "translate"
                    | "wordtranslate"
                    | "prepare"
                    | "file"
                    | "tool"
                    | "pronounce"
                    | "speak"
                    | "dictate"
                    | "picture"
                    | "imageocr"
            );
            if busy {
                emit(
                    json!({"busy":true,"status":match s(&r,"action"){"translate"=>"翻译中…","prepare"=>"正在校验模型…","speak"|"pronounce"=>"朗读中…",_=>"正在处理…"}}),
                )
            }
            let mut v = host.dispatch(&r).unwrap_or_else(
                |e| json!({"error":format!("{e:#}").chars().take(300).collect::<String>()}),
            );
            if busy {
                v["done"] = json!(true)
            }
            if !v.is_null() {
                emit(v)
            }
        }
    });
    rx
}
pub fn diagnose() -> Result<()> {
    let mut h = Host::new()?;
    for arg in std::env::args().skip(2) {
        let r = match arg.as_str() {
            "qwen-0.6b" | "qwen-1.7b" | "whisper-tiny" => {
                h.cfg["asr_model"] = json!(arg);
                println!(
                    "{}",
                    h.recognize(Path::new(&std::env::var("HANMEIMEI_TEST_AUDIO")?))?
                );
                continue;
            }
            "plugin" => {
                json!({"action":"translate","engine":"configured","text":"hello","source":"en","target":"zh-CN"})
            }
            "us" | "uk" => json!({"action":"pronounce","text":"future","value":arg}),
            "google" | "microsoft" | "hy" | "local" => {
                json!({"action":"translate","engine":arg,"text":"Hello world!\nThe future is bright."})
            }
            "lookup" => json!({"action":"lookup","text":"future"}),
            "ocr" | "paddle" | "tesseract" => {
                if arg != "ocr" {
                    h.cfg["ocr_engine"] = json!(arg);
                }
                json!({"action":"file","value":"image","paths":[std::env::var("HANMEIMEI_TEST_IMAGE")?]})
            }
            _ => bail!("未知测试项目"),
        };
        let v = h.dispatch(&r)?;
        println!("{v}");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_roundtrip() -> Result<()> {
        if std::env::var_os("HMM_TEST_CHILD").is_none() {
            let root = tempfile::tempdir()?;
            let result = Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "backend::tests::profile_roundtrip",
                    "--nocapture",
                ])
                .env("HMM_TEST_CHILD", "1")
                .env("XDG_CONFIG_HOME", root.path().join("config"))
                .env("XDG_DATA_HOME", root.path().join("data"))
                .status()?;
            ensure!(result.success(), "子进程检查失败");
            return Ok(());
        }
        let mut h = Host::new()?;
        assert_eq!(h.initial()["engine"], "microsoft");
        for action in ["capture", "input"] {
            h.dispatch(
                &json!({"action":"change","panel":"trayclick","cmd":format!("trayclick:{action}")}),
            )?;
            assert_eq!(
                read_json(&config().join("settings.json"))?["tray_action"],
                action
            );
            assert!(
                h.panel("trayclick")?["buttons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|b| b["active"] == true && b["key"] == format!("trayclick:{action}"))
            );
        }
        assert_eq!(
            h.panel("external")?["buttons"].as_array().unwrap().len(),
            resources::GUIDES.len() + 2
        );
        for p in UI["panels"].as_object().unwrap().keys() {
            let v = h.panel(p)?;
            assert_eq!(v["panel"], p.as_str())
        }
        h.dispatch(&json!({"action":"engine","value":"hy"}))?;
        h.dispatch(&json!({"action":"reading","value":"source_size:1"}))?;
        h.dispatch(&json!({"action":"change","panel":"general","cmd":"flag:join_lines"}))?;
        h.dispatch(&json!({"action":"change","panel":"network","cmd":"proxy:manual","fields":{"proxy_url":"http://localhost:8080"}}))?;
        assert!(h.dispatch(&json!({"action":"change","panel":"network","cmd":"proxy:manual","fields":{"proxy_url":"file:///tmp/"}})).is_err());
        drop(h);
        let mut h = Host::new()?;
        assert_eq!(h.initial()["engine"], "hy");
        assert_eq!(h.initial()["source_size"], 17);
        assert_eq!(h.cfg["proxy_url"], "http://localhost:8080");
        for _ in 0..2 {
            h.dispatch(&json!({"action":"save","text":"future","result":"未来"}))?;
        }
        let query = json!({"action":"records","value":"book","query":"FUTURE"});
        let v = h.dispatch(&query)?;
        assert_eq!(v["records"].as_array().unwrap().len(), 1);
        let csv = h.tmp.path().join("test.csv");
        h.dispatch(&json!({"action":"file","value":"bookout","paths":[csv]}))?;
        h.dispatch(&json!({"action":"records","value":"book","delete":v["ids"][0]}))?;
        assert_eq!(h.dispatch(&query)?["records"], json!([]));
        h.dispatch(&json!({"action":"file","value":"bookin","paths":[csv]}))?;
        assert_eq!(h.dispatch(&query)?["records"][0][1], "未来");
        let entry = h.dispatch(&json!({"action":"lookup","text":"future"}))?;
        assert!(!s(&entry["entry"], "us").is_empty() && !s(&entry["entry"], "uk").is_empty());
        let img = h.tmp.path().join("input.png");
        image::RgbaImage::new(60, 40).save(&img)?;
        h.dispatch(&json!({"action":"file","value":"editor","paths":[img]}))?;
        let v = h.dispatch(&json!({"action":"edit","mode":"crop","points":[[2,3],[10,17]]}))?;
        assert_eq!(v["dimensions"], json!([8, 14]));
        assert_eq!(
            h.dispatch(&json!({"action":"undo"}))?["dimensions"],
            json!([60, 40])
        );
        assert_eq!(
            h.dispatch(&json!({"action":"redo"}))?["dimensions"],
            json!([8, 14])
        );
        let path = h.backup()?;
        h.dispatch(&json!({"action":"file","value":"restore","paths":[path]}))?;
        h.db.execute("DELETE FROM entries", [])?;
        h.dispatch(&json!({"action":"change","cmd":"restore","panel":"restore"}))?;
        assert_eq!(h.dispatch(&query)?["records"][0][1], "未来");
        Ok(())
    }
}
