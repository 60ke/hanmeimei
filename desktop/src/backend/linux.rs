use super::*;
use ksni::blocking::TrayMethods;
use zbus::blocking::{Connection, Proxy};
struct Tray;
pub static RESIDENT: AtomicBool = AtomicBool::new(false);
static SHORTCUTS: AtomicBool = AtomicBool::new(true);
static SELECT: AtomicBool = AtomicBool::new(false);
pub fn sync(c: &Value) {
    SHORTCUTS.store(c["shortcuts_enabled"] != false, Ordering::Release);
    SELECT.store(c["selection_enabled"] == true, Ordering::Release);
}
fn action(a: &str) {
    match a {
        "local" => emit(json!({"activate":true})),
        "selection" | "quit" => request(json!({"action":a})),
        "preferences" => {
            emit(json!({"activate":true}));
            emit(json!({"invoke":"panel:open:advanced"}))
        }
        _ => emit(json!({"invoke":format!("tool:{a}")})),
    }
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "hanmeimei-gpui".into()
    }
    fn title(&self) -> String {
        "韩梅梅".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        let c = read_json(&config().join("settings.json")).unwrap_or_default();
        action(match s(&c, "tray_action") {
            "open-settings" => "preferences",
            k @ ("capture" | "ocr" | "shot") => k,
            _ => "local",
        })
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let mut data =
            image::load_from_memory(include_bytes!("../../../assets/hanmeimei/theme-icon.png"))
                .unwrap()
                .thumbnail_exact(64, 64)
                .into_rgba8()
                .into_raw();
        for p in data.chunks_exact_mut(4) {
            p.rotate_right(1)
        }
        vec![ksni::Icon {
            width: 64,
            height: 64,
            data,
        }]
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [
            ("文本翻译", "local"),
            ("截图翻译", "shot"),
            ("截图识别", "ocr"),
            ("划词助手", "selection"),
            ("设置", "preferences"),
            ("退出", "quit"),
        ]
        .into_iter()
        .map(|(label, id)| {
            ksni::menu::StandardItem {
                label: label.into(),
                activate: Box::new(move |_: &mut Self| action(id)),
                ..Default::default()
            }
            .into()
        })
        .collect()
    }
}
pub fn start(c: &Value) {
    sync(c);
    std::thread::spawn(|| {
        if let Ok(tray) = Tray.spawn() {
            RESIDENT.store(true, Ordering::Release);
            while !tray.is_closed() {
                std::thread::sleep(Duration::from_secs(1))
            }
            RESIDENT.store(false, Ordering::Release)
        }
    });
    std::thread::spawn(|| {
        let _ = keys();
    });
    std::thread::spawn(|| {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let mut last = vec![];
        let mut child: Option<std::process::Child> = None;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if !SELECT.load(Ordering::Acquire) {
                if let Some(mut p) = child.take() {
                    let _ = p.kill();
                    let _ = p.wait();
                }
                last.clear();
                continue;
            }
            if let Some(p) = child.as_mut()
                && p.try_wait().ok().flatten().is_some()
            {
                let output = child.take().unwrap().wait_with_output();
                if let Ok(o) = output {
                    let id = String::from_utf8_lossy(&o.stdout);
                    match id.trim() {
                        "local-selection" | "speak" | "copy-selection" | "translate-copy" => {
                            action(id.trim())
                        }
                        _ => {}
                    }
                }
            }
            let o = if wayland {
                Command::new("wl-paste")
                    .args(["-p", "-n", "-t", "text"])
                    .output()
            } else {
                Command::new("xclip")
                    .args(["-o", "-selection", "primary"])
                    .output()
            };
            let Ok(o) = o else { continue };
            if last == o.stdout {
                continue;
            }
            last = o.stdout;
            if let Some(mut p) = child.take() {
                let _ = p.kill();
                let _ = p.wait();
            }
            if last.is_empty() || last.len() > 16000 || !o.status.success() {
                continue;
            }
            let cfg = read_json(&config().join("settings.json")).unwrap_or_default();
            if cfg["selection_filter"] == "allow"
                || cfg["selection_apps"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
            {
                continue;
            }
            let mut buttons = vec![("local-selection", "翻译")];
            for (k, name) in [
                ("translate-copy", "翻译并复制"),
                ("speak", "朗读"),
                ("copy-selection", "复制"),
            ] {
                if cfg["native_choices"][format!("assist:{k}")]
                    .as_bool()
                    .unwrap_or(k == "copy-selection")
                {
                    buttons.push((k, name))
                }
            }
            buttons.push(("close", "×"));
            let args = json!({"buttons":buttons,"vertical":cfg["selection_vertical"]==true});
            if let Ok(exe) = std::env::current_exe() {
                child = Command::new(exe)
                    .arg("--selection")
                    .arg(args.to_string())
                    .stdout(std::process::Stdio::piped())
                    .spawn()
                    .ok()
            }
        }
    });
}
const DEST: &str = "org.kde.kglobalaccel";
fn keycode(text: &str) -> Result<Vec<i32>> {
    if text.is_empty() {
        return Ok(vec![]);
    }
    let mut bits = 0;
    let mut key = 0;
    for part in text.to_ascii_uppercase().split('+') {
        match part {
            "ALT" => bits |= 0x08000000,
            "CTRL" => bits |= 0x04000000,
            "SHIFT" => bits |= 0x02000000,
            "META" => bits |= 0x10000000,
            v if v.len() == 1 && v.as_bytes()[0].is_ascii_alphanumeric() => {
                key = v.as_bytes()[0] as i32
            }
            _ => bail!("请使用修饰键加字母或数字"),
        }
    }
    ensure!(
        bits != 0
            && key != 0
            && !(key == 86 && matches!(bits, 0x04000000 | 0x06000000 | 0x10000000)),
        "快捷键无效或已保留"
    );
    Ok(vec![bits | key])
}
pub fn bind(id: &str, text: &str) -> Result<()> {
    let conn = Connection::session()?;
    let proxy = Proxy::new(&conn, DEST, "/kglobalaccel", "org.kde.KGlobalAccel")?;
    let codes = keycode(text)?;
    let actual: Vec<i32> = proxy.call(
        "setShortcut",
        &(vec!["manggoreplica", id, "韩梅梅", id], &codes, 6u32),
    )?;
    ensure!(actual == codes, "快捷键已被占用");
    Ok(())
}
fn keys() -> Result<()> {
    let conn = Connection::session()?;
    let proxy = Proxy::new(&conn, DEST, "/kglobalaccel", "org.kde.KGlobalAccel")?;
    for a in UI["initial"]["actions"].as_array().unwrap() {
        let id = a[0].as_str().unwrap();
        let ident = vec!["manggoreplica", id, "韩梅梅", a[1].as_str().unwrap()];
        let _: () = proxy.call("doRegister", &(&ident,))?;
        let keys: Vec<i32> = proxy.call("setShortcut", &(&ident, Vec::<i32>::new(), 2u32))?;
        if keys.is_empty() && !config().join("default-shortcuts-v1").exists() {
            let key = match id {
                "local" => "Alt+G",
                "local-selection" => "Alt+D",
                "capture" => "Alt+Z",
                "ocr" => "Alt+X",
                "shot" => "Alt+C",
                _ => continue,
            };
            let _ = bind(id, key);
        }
    }
    atomic(&config().join("default-shortcuts-v1"), b"")?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(DEST)?
        .interface("org.kde.kglobalaccel.Component")?
        .member("globalShortcutPressed")?
        .build();
    for msg in zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(32))? {
        let msg = msg?;
        if let Ok((component, id, _)) = msg.body().deserialize::<(String, String, i64)>()
            && component == "manggoreplica"
            && SHORTCUTS.load(Ordering::Acquire)
            && UI["initial"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a[0] == id)
        {
            action(&id)
        }
    }
    Ok(())
}

// A Wayland activation request can turn into a taskbar alert after Spectacle
// takes focus. Restore only our requested result, never change global rules.
pub(crate) fn restore_capture(popup: bool) -> Result<()> {
    use std::io::Write;
    let dir = std::env::var_os("XDG_RUNTIME_DIR").context("missing runtime dir")?;
    let mut script = tempfile::Builder::new().suffix(".js").tempfile_in(dir)?;
    let pid = std::process::id();
    let title = if popup {
        "韩梅梅 · 截图翻译"
    } else {
        "韩梅梅"
    };
    writeln!(
        script,
        r#"
        const result = workspace.windowList().find(w =>
            w.pid === {pid} && w.caption === "{title}");
        if (result && !result.active && (result.minimized || result.demandsAttention)) {{
            result.minimized = false;
            workspace.activeWindow = result;
        }}"#
    )?;
    let bus = Connection::session()?;
    let scripting = Proxy::new(&bus, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting")?;
    let path = script.path().to_str().context("invalid runtime path")?;
    let id: i32 = scripting.call("loadScript", &(path, path))?;
    ensure!(id >= 0, "KWin rejected activation script");
    let run = (|| -> Result<()> {
        let proxy = Proxy::new(
            &bus,
            "org.kde.KWin",
            format!("/Scripting/Script{id}"),
            "org.kde.kwin.Script",
        )?;
        let _: () = proxy.call("run", &())?;
        Ok(())
    })();
    let _: bool = scripting.call("unloadScript", &(path,))?;
    run
}
