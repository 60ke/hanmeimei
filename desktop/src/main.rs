mod editor;
mod popup;
mod words;

static UI_FONT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
fn ui_font() -> &'static str {
    UI_FONT.get().map(String::as_str).unwrap_or(".SystemUIFont")
}
fn init_font(cx: &App) {
    let names = cx.text_system().all_font_names();
    let choices = if cfg!(target_os = "windows") {
        ["Microsoft YaHei", "Microsoft YaHei UI", "SimHei"]
    } else if cfg!(target_os = "macos") {
        ["PingFang SC", "Hiragino Sans GB", "Heiti SC"]
    } else {
        [
            "Noto Sans CJK SC",
            "Source Han Sans CN",
            "WenQuanYi Micro Hei",
        ]
    };
    if let Some(name) = choices.iter().find(|f| names.iter().any(|n| n == **f)) {
        let _ = UI_FONT.set(name.to_string());
    }
}
fn glyph(name: &'static str, color: u32) -> Svg {
    svg()
        .path(name)
        .size(px(19.))
        .flex_none()
        .text_color(rgb(color))
}
mod icons;
mod panels;
mod preferences;
mod selection;
use gpui::{Context, Window, prelude::*, *};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
struct Theme {
    id: String,
    name: String,
    layout: String,
    radius: f32,
    #[serde(deserialize_with = "color")]
    page: u32,
    #[serde(deserialize_with = "color")]
    card: u32,
    #[serde(deserialize_with = "color")]
    ink: u32,
    #[serde(deserialize_with = "color")]
    line: u32,
    #[serde(deserialize_with = "color")]
    accent: u32,
    #[serde(deserialize_with = "color")]
    active: u32,
}
fn color<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    u32::from_str_radix(&String::deserialize(d)?, 16).map_err(serde::de::Error::custom)
}
const ENGINES: [(&str, &str); 4] = [
    ("microsoft", "微软翻译"),
    ("google", "Google 翻译"),
    ("hy", "混元翻译 · 本地"),
    ("configured", "已配置服务"),
];
fn themes() -> Vec<Theme> {
    serde_json::from_str(include_str!("../themes.json")).expect("bundled themes")
}
use gpui_component::{
    Root, ThemeMode,
    input::{Input, InputState},
    scroll::ScrollableElement,
};
use serde_json::{Value, json};
mod backend;
fn send(value: Value) {
    backend::request(value);
}
const MENU_GAP: f32 = 12.;
fn menu_height(scale: f32) -> f32 {
    40. * scale.clamp(0.90, 1.25)
}
fn three_rows(scale: f32) -> Pixels {
    px(3. * menu_height(scale) + 2. * MENU_GAP)
}
fn menu_row() -> Div {
    row().gap(px(MENU_GAP)).flex_wrap()
}
fn word_width(width: f32, expanded: bool) -> f32 {
    if expanded {
        ((width - 36.) * 0.28).clamp(204., 310.)
    } else {
        0.
    }
}
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_3()
}
fn content_height(lines: usize, available: f32) -> f32 {
    (514. + lines as f32 * 22.).clamp(560., available.clamp(560., 820.))
}
fn split(t: &Theme, width: f32) -> bool {
    t.layout == "split" && width >= 760.
}
fn index(items: &[Theme], id: &str) -> usize {
    items.iter().position(|t| t.id == id).unwrap_or(0)
}
gpui::actions!(hanmeimei, [TranslateNow]);
#[derive(Deserialize, Default)]
#[serde(default)]
struct Presentation {
    hide_source: bool,
    hide_languages: bool,
    close_blur: bool,
    enter_submit: bool,
    auto_size: bool,
    ocr_close: bool,
    accent: u32,
    source_font: String,
    result_font: String,
    source_size: u32,
    result_size: u32,
    mode: String,
    locale: String,
    login: bool,
    tray_close: bool,
    scale: f32,
    captions: std::collections::HashMap<String, String>,
    toolbar: std::collections::HashMap<String, Vec<String>>,
}
struct Desktop {
    preferences: Presentation,
    compact: bool,
    ocr: bool,
    show_more: bool,
    layer: String,
    annotation: Entity<InputState>,
    editor: editor::Editor,
    image: std::path::PathBuf,
    panel: panels::Panel,
    words: words::Words,
    search: Entity<InputState>,
    popup: Option<WindowHandle<Root>>,
    query: Entity<InputState>,
    ids: Vec<i64>,
    image_ids: Vec<i64>,
    confirm_id: Option<i64>,
    themes: Vec<Theme>,
    active: usize,

    input: Entity<InputState>,
    additional: Vec<(String, String)>,
    markdown: bool,
    original: String,
    result: String,
    progress: Option<(u64, u64)>,
    result_scroll: ScrollHandle,
    status: String,
    busy: bool,
    source: String,
    target: String,
    engine: String,
    recording: bool,
    selection: bool,
    menu: String,
    section: String,
    records: Vec<(String, String, String)>,
    more: bool,
    page: usize,
    shortcuts: bool,
    model: String,
    location: String,

    languages: Vec<(String, String)>,
}
impl Desktop {
    fn new(win: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|c| InputState::new(win, c).placeholder("搜索设置"));
        cx.observe(&search, |_, _, c| c.notify()).detach();
        let input = cx.new(|cx| {
            InputState::new(win, cx)
                .multi_line(true)
                .rows(5)
                .placeholder("输入或粘贴文字，Ctrl + Enter 翻译")
        });
        cx.subscribe(
            &input,
            |s, input, event: &gpui_component::input::InputEvent, c| {
                if matches!(event, gpui_component::input::InputEvent::Change) {
                    s.words.rebuild(&input.read(c).value());
                    s.words.click += 1;
                    c.notify();
                }
            },
        )
        .detach();
        input.update(cx, |i, cx| i.focus(win, cx));
        let rx = backend::start();
        let this = cx.weak_entity();
        win.on_window_should_close(cx, move |w, c| {
            if backend::resident()
                && this
                    .upgrade()
                    .is_some_and(|s| s.read(c).preferences.tray_close)
            {
                w.minimize_window();
                false
            } else {
                true
            }
        });
        cx.spawn_in(win, async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this.update_in(cx, |s, w, c| s.event(event, w, c)).is_err() {
                    break;
                }
            }
        })
        .detach();
        win.observe_window_appearance({
            let weak = cx.weak_entity();
            move |w, c| {
                let _ = weak.update(c, |s, c| {
                    let id = s.themes[s.active].id.clone();
                    s.theme(&id, w, c);
                    c.notify()
                });
            }
        })
        .detach();
        cx.observe_window_activation(win, |this, w, _| {
            if !w.is_window_active() && this.section.is_empty() {
                send(json!({"action":"remember"}));
            }
            if (if this.ocr {
                this.preferences.ocr_close
            } else {
                this.preferences.close_blur
            }) && this.section.is_empty()
                && !this.busy
                && !this.compact
                && !w.is_window_active()
            {
                w.minimize_window();
            }
        })
        .detach();
        Self {
            preferences: Default::default(),
            compact: false,
            ocr: false,
            show_more: false,
            layer: String::new(),
            annotation: cx
                .new(|c| InputState::new(win, c).placeholder("标注文字，拖动确定位置与字号")),
            editor: Default::default(),
            image: Default::default(),
            panel: Default::default(),
            query: cx.new(|cx| InputState::new(win, cx).placeholder("搜索原文或译文")),
            ids: vec![],
            image_ids: vec![],
            confirm_id: None,
            themes: themes(),
            words: Default::default(),
            search,
            popup: None,
            active: 0,
            input,
            additional: vec![],
            markdown: false,
            original: String::new(),
            result: String::new(),
            progress: None,
            result_scroll: ScrollHandle::new(),
            status: "正在连接桌面服务…".into(),
            busy: false,
            source: "auto".into(),
            target: "auto".into(),
            engine: "microsoft".into(),
            recording: false,
            selection: false,
            menu: String::new(),
            section: String::new(),
            records: vec![],
            page: 0,
            more: false,
            shortcuts: true,
            model: String::new(),
            location: String::new(),

            languages: vec![],
        }
    }
    fn theme(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.active = index(&self.themes, id);
        self.themes = themes();
        let dark = self.dark(w);
        let t = &mut self.themes[self.active];
        if dark {
            t.page = 0x171b23;
            t.card = 0x232934;
            t.ink = 0xf4f6fb;
            t.line = 0x414857;
            t.active = 0x243956;
            t.accent = 0x79adff;
        } else if id == "focus" {
            t.page = 0xf7f7f8;
            t.card = 0xffffff;
            t.ink = 0x18191a;
            t.line = 0xd8dee9;
            t.active = 0xffefee;
            t.accent = 0xbf4034;
        }
        if self.preferences.accent > 0 {
            t.accent = self.preferences.accent;
        }
        gpui_component::Theme::change(
            if self.dark(w) {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(w),
            cx,
        );
    }
    fn event(&mut self, v: Value, w: &mut Window, cx: &mut Context<Self>) {
        if v["entry"]["word"].as_str() == Some(&self.words.entry.word) {
            if let Ok(entry) = serde_json::from_value(v["entry"].clone()) {
                self.words.entry = entry;
            }
        }
        let floating = v["floating"] == true;
        if !floating && (v["activate"] == true || v["input"].is_string() || v["draft"].is_string())
        {
            if let Some(old) = self.popup.take() {
                let _ = old.update(cx, |_, win, _| win.remove_window());
            }
        }
        if !floating && (v["activate"] == true || v["input"].is_string() || v["actions"].is_array())
        {
            let mode = if matches!(
                v["kind"].as_str(),
                Some("selection-translation" | "screenshot-translation")
            ) {
                "selection"
            } else {
                "input"
            };
            send(json!({"action":"place","value":mode}));
        }
        if v["captions"].is_object() {
            if let Ok(p) = serde_json::from_value(v.clone()) {
                self.preferences = p;
                w.set_rem_size(px(16. * self.preferences.scale.clamp(0.85, 1.25)));
                let id = self.themes[self.active].id.clone();
                self.theme(&id, w, cx);
            }
            let tip = self.tr(if self.preferences.enter_submit {
                "按 Enter 翻译，Shift + Enter 换行"
            } else {
                "输入或粘贴文字，Ctrl + Enter 翻译"
            });
            self.input.update(cx, |i, c| i.set_placeholder(tip, w, c));
        }
        if v["input"].is_string() || v["activate"] == true || v["draft"].is_string() {
            self.ocr = v["ocr"] == true;
        }
        if v["activate"] == true || v["draft"].is_string() {
            self.compact = false;
        }
        if self.popup.is_some_and(|handle| handle.read(cx).is_err()) {
            self.popup = None;
        }
        if v["error"].is_string() && self.popup.is_none() {
            w.activate_window();
        }
        if let Some(action) = v["invoke"].as_str() {
            self.click(action, w, cx)
        }
        if let Some(path) = v["copy_path"].as_str() {
            if let Ok(bytes) = std::fs::read(path) {
                cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
                    ImageFormat::Png,
                    bytes,
                )));
            }
        }
        if let Some(layer) = v["layer"].as_str() {
            self.layer = layer.into();
        }
        if let Some(path) = v["image"].as_str() {
            self.status.clear();
            self.layer.clear();
            self.image = path.into();
            self.editor.dimensions =
                serde_json::from_value(v["dimensions"].clone()).unwrap_or((1., 1.));
            if v["fresh"] == true {
                self.editor.select(if v["scroll"] == true {
                    "scroll"
                } else {
                    "crop"
                });
            }
            if v["copyimage"] == true {
                self.click("copyimage", w, cx);
            }

            self.section = "image".into();
            w.activate_window();
            if v["pin"] == true {
                self.click("pin-image", w, cx)
            }
        }
        if v["panel"].is_string() {
            self.load_panel(&v, w, cx);
        }
        if v["busy"] == true {
            self.busy = true
        }
        if v["exit"] == true {
            cx.quit();
            return;
        }
        if let Some(clip) = v["clipboard"].as_str() {
            cx.write_to_clipboard(ClipboardItem::new_string(clip.to_owned()));
        }
        if let Some(page) = v["navigate"].as_str() {
            self.click(&format!("section:{page}"), w, cx)
        }
        if let Some(s) = v["draft"].as_str() {
            self.input
                .update(cx, |i, c| i.set_value(s.to_string(), w, c));
            self.section.clear();
            if !v["result"].is_string() {
                self.additional.clear();
                self.result.clear();
                self.progress = None;
            }
            if self.ocr {
                popup::present_capture(w, cx, false);
            } else {
                w.activate_window();
            }
        }
        if let Some(enabled) = v["shortcuts"].as_bool() {
            self.shortcuts = enabled;
        }
        if let Some(model) = v["model"].as_str() {
            self.model = model.into();
            self.location = v["location"].as_str().unwrap_or_default().into();
        }
        if v["section"].as_str() == Some(self.section.as_str()) && v["records"].is_array() {
            self.image_ids = serde_json::from_value(v["image_ids"].clone()).unwrap_or_default();
            self.ids = serde_json::from_value(v["ids"].clone()).unwrap_or_default();
            self.confirm_id = None;
            self.records = serde_json::from_value(v["records"].clone()).unwrap_or_default();
            self.more = v["more"] == true;
            self.page = v["page"].as_u64().unwrap_or(0) as usize;
        }
        if let Some(on) = v["recording"].as_bool() {
            self.recording = on;
        }
        if v["done"] == true {
            self.recording = false;
            self.busy = false
        }
        if let Some(id) = v["theme"].as_str() {
            self.theme(id, w, cx);
            self.status = "Ctrl + Enter 翻译".into();
        }
        if let Some(s) = v["engine"].as_str() {
            self.engine = s.into()
        }
        if let Some(s) = v["target"].as_str() {
            self.target = s.into()
        }
        if let Some(b) = v["selection"].as_bool() {
            self.selection = b
        }
        if let Ok(items) = serde_json::from_value(v["languages"].clone()) {
            self.languages = items
        }
        if let Some(p) = v["progress"].as_u64() {
            self.status = format!("正在下载混元模型  {p}%")
        }
        if let Some(s) = v["status"]
            .as_str()
            .or(v["error"].as_str())
            .filter(|s| *s != "设置已自动保存" || self.section == "panel")
        {
            self.status = s.into();
        }
        if let (Some(delta), Some(completed), Some(total)) = (
            v["delta"].as_str(),
            v["completed"].as_u64(),
            v["total"].as_u64(),
        ) {
            if self.busy {
                if completed == 1 {
                    self.result.clear();
                    self.markdown = false;
                    self.result_scroll.set_offset(Point::default());
                }
                self.result.push_str(delta);
                self.progress = Some((completed, total));
            }
        }
        if let Some(result) = v["result"].as_str() {
            self.additional = serde_json::from_value(v["additional"].clone()).unwrap_or_default();
            self.markdown = v["markdown"] == true;

            self.original = v["original"].as_str().unwrap_or_default().into();
            self.ocr = false;
            if let Some(text) = v["processed"].as_str() {
                self.input
                    .update(cx, |i, c| i.set_value(text.to_owned(), w, c));
            }
            // Preserve the reading position as the last paragraph arrives.
            if self.progress.take().is_none() || !result.starts_with(&self.result) {
                self.result_scroll.set_offset(Point::default());
            }
            self.result = result.into();
            if self.words.entry.word == self.original.trim().to_ascii_lowercase()
                && self.words.entry.meaning.is_empty()
            {
                self.words.entry.meaning = result.into();
            }
            if self.popup.is_none()
                && self.preferences.auto_size
                && !w.is_maximized()
                && !w.is_fullscreen()
            {
                let lines = self
                    .original
                    .lines()
                    .chain(result.lines())
                    .map(|text| 1 + text.chars().count() / 45)
                    .sum::<usize>()
                    .min(14);
                // Leave space for window decorations and the desktop panel.
                let available = w
                    .display(cx)
                    .map(|screen| f32::from(screen.bounds().bottom() - w.bounds().top()) - 48.)
                    .unwrap_or(820.);
                let height = content_height(lines, available);
                w.resize(size(w.viewport_size().width, px(height)));
            }
            self.status = "翻译完成".into();
        }
        if v["activate"] == true || v["input"].is_string() {
            self.section.clear();
            if !floating {
                w.activate_window()
            }
        }
        if let Some(text) = v["input"].as_str() {
            if self.busy {
                self.status = "任务进行中，请完成后重试".into()
            } else {
                self.input
                    .update(cx, |i, c| i.set_value(text.to_owned(), w, c));
                self.translate(v["kind"].as_str().unwrap_or("input-translation"), cx);
                if floating {
                    let cursor = serde_json::from_value(v["cursor"].clone()).ok();
                    self.show_capture(w, cx, cursor, false, None);
                }
            }
        }
        cx.notify()
    }
    fn translate(&mut self, kind: &str, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        if self.busy {
            return;
        }
        if text.trim().is_empty() {
            self.status = "请先输入原文".into();
            return;
        }
        self.words.page = 0;
        self.words.click += 1;
        self.words.list = true;
        self.original = text.clone();
        self.additional.clear();
        self.result.clear();
        self.progress = None;
        self.busy = true;
        self.compact = kind != "input-translation";
        self.status = "翻译中…".into();
        send(
            json!({"action":"translate","kind":kind,"text":text,"engine":self.engine,"source":self.source,"target":self.target}),
        )
    }
    fn click(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let menu = std::mem::take(&mut self.menu);
        let (action, value) = key.split_once(':').unwrap_or((key, ""));
        let text = self.input.read(cx).value().to_string();
        match action {
            "nextwords" => self.words.page += 1,
            "prevwords" => self.words.page = self.words.page.saturating_sub(1),
            "wordtranslate" if !self.busy => send(
                json!({"action":"wordtranslate","text":self.words.entry.word,"engine":self.engine}),
            ),
            "unfold" => {
                self.words.expanded = true;
                self.words.list = true;
            }
            "pref" => send(json!({"action":"reading","value":value})),
            "paste-only" => {
                if let Some(s) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    self.input.update(cx, |i, c| i.set_value(s, w, c));
                }
            }

            "text-mode" => {
                self.compact = false;
                self.menu.clear();
                self.input.update(cx, |i, c| i.focus(w, c));
            }
            "expand" => self.compact = false,
            "more-tools" => self.show_more = !self.show_more,
            "join" => {
                self.input.update(cx, |i, c| {
                    i.set_value(text.lines().collect::<Vec<_>>().join(" "), w, c)
                });
            }
            "copyimage" => match std::fs::read(&self.image) {
                Ok(bytes) => {
                    cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
                        ImageFormat::Png,
                        bytes,
                    )));
                    self.status = "图片已复制".into()
                }
                Err(e) => self.status = e.to_string(),
            },
            "picture" if value == "layer" && !self.layer.is_empty() => self.layer.clear(),
            "undo" | "redo" | "picture" => send(json!({"action":action,"value":value})),
            "editmode" => self.editor.select(value),
            "pin-image" => {
                let path = self.image.clone();
                let bounds = Bounds::centered(None, size(px(500.), px(360.)), cx);
                let _ = cx.open_window(
                    WindowOptions {
                        kind: WindowKind::Floating,
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |_, c| c.new(|_| selection::Pin(path)),
                );
            }
            "imageocr" => send(json!({"action":"imageocr"})),

            "panel" => self.panel_command(value, cx),
            "panelbtn" => {
                if let Ok(i) = value.parse() {
                    self.panel_btn(i, cx)
                }
            }
            "mic" if self.recording || !self.busy => send(json!({"action":"dictate"})),
            "section" if value == "settings" => {
                self.search.update(cx, |i, c| i.set_value("", w, c));
                self.panel_command("open:advanced", cx)
            }
            "image" if !self.busy => self.pick("image", cx),
            "search" | "page" | "delete" => {
                if action == "delete" {
                    let Ok(id) = value.parse::<i64>() else { return };
                    if self.confirm_id != Some(id) {
                        self.confirm_id = Some(id);
                        cx.notify();
                        return;
                    }
                }
                let page = if action == "page" {
                    value.parse().unwrap_or(0)
                } else if action == "delete" {
                    self.page
                } else {
                    0
                };
                send(
                    json!({"action":"records","value":self.section,"page":page,"query":self.query.read(cx).value().to_string(),"delete":if action=="delete"{self.confirm_id}else{None}}),
                );
            }
            "tool" if matches!(value, "document" | "stitch") => self.pick(value, cx),
            "tool" if value == "preferences" => self.panel_command("open:advanced", cx),
            "tool" if value == "glossary" => self.panel_command("open:glossary", cx),
            "tool" if value == "history" => self.click("section:history", w, cx),
            "tool" if value == "paste" => {
                if let Some(s) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    self.input.update(cx, |i, c| i.set_value(s, w, c));
                    self.translate("input-translation", cx)
                }
            }
            "menu" => {
                if menu != value {
                    self.menu = value.into()
                }
            }
            "theme" => {
                self.theme(value, w, cx);
                send(json!({"action":"theme","value":value}))
            }
            "source" => self.source = value.into(),
            "target" => {
                self.target = value.into();
                send(json!({"action":"target","value":value}))
            }
            "engine" => {
                self.engine = value.into();
                send(json!({"action":"engine","value":value}))
            }
            "translate" => self.translate("input-translation", cx),
            "swap" if !self.busy => {
                std::mem::swap(&mut self.source, &mut self.target);
                send(json!({"action":"target","value":self.target}));
                if !self.result.is_empty() {
                    self.additional.clear();
                    let result = std::mem::take(&mut self.result);
                    self.input.update(cx, |i, c| i.set_value(result, w, c));
                }
            }
            "clear" if !self.busy => {
                self.input.update(cx, |i, c| i.set_value("", w, c));
                self.words = Default::default();
                self.additional.clear();
                self.result.clear();
                self.progress = None;
                self.status.clear()
            }
            "copy" | "speak" => {
                let t = if value == "out" {
                    self.result.clone()
                } else {
                    text
                };
                if t.trim().is_empty() {
                    self.status = "暂无内容".into()
                } else if action == "copy" {
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    self.status = "已复制".into()
                } else if !self.busy {
                    self.busy = true;
                    self.status = "朗读中…".into();
                    send(json!({"action":"speak","text":t}))
                }
            }
            "sendword" | "save" => {
                if !self.result.is_empty() {
                    send(json!({"action":action,"text":self.original,"result":self.result}))
                }
            }
            "prepare" if !self.busy => {
                self.busy = true;
                self.status = if action == "prepare" {
                    "检查共享模型…"
                } else {
                    "正在识别图片…"
                }
                .into();
                send(json!({"action":action}))
            }
            "tool" if !self.busy => {
                if value == "shot" {
                    self.status = "请选择截图区域".into();
                }
                if matches!(
                    value,
                    "shot"
                        | "ocr"
                        | "capture"
                        | "overlay"
                        | "scroll"
                        | "barcode"
                        | "capture-copy"
                        | "pin"
                        | "shot-copy"
                        | "ocr-copy"
                ) {
                    w.minimize_window()
                }
                send(json!({"action":"tool","value":value}))
            }
            "section" => {
                if value.is_empty() && self.section == "panel" {
                    self.status.clear();
                }
                self.query.update(cx, |i, c| i.set_value("", w, c));
                self.confirm_id = None;
                self.panel = Default::default();
                self.section = value.into();
                self.records.clear();
                self.more = false;
                self.page = 0;
                if !value.is_empty() {
                    send(json!({"action":"records","value":value,"page":0}))
                }
            }

            "restore" if !self.busy => {
                if let Some(id) = value.parse::<usize>().ok().and_then(|i| self.ids.get(i)) {
                    if self.image_ids.contains(id) {
                        send(json!({"action":"wordimage","value":id}));
                        return;
                    }
                }
                if let Some((src, res, _)) = value
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| self.records.get(i))
                {
                    self.input.update(cx, |i, c| i.set_value(src.clone(), w, c));
                    self.original = src.clone();
                    self.additional.clear();
                    self.progress = None;
                    self.result = res.clone();
                    self.result_scroll.set_offset(Point::default());
                    self.section.clear();
                    self.status = "已载入记录".into()
                }
            }
            "cancel" | "selection" | "quit" | "shortcuts" => send(json!({"action":action})),
            _ => {}
        }
        cx.notify()
    }
    fn tr(&self, label: &str) -> String {
        let base = label.trim_end_matches(" ⌄");
        match self.preferences.captions.get(base) {
            Some(value) => format!("{}{}", value, &label[base.len()..]),
            None => label.to_owned(),
        }
    }
    fn button(
        &self,
        key: &str,
        label: &str,
        highlight: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = &self.themes[self.active];
        let k = key.to_owned();
        let icon = match key {
            "prepare"
            | "panel:confirm:download_paddle"
            | "panel:confirm:dictionary"
            | "panel:open:voice"
                if label != "语音输入" =>
            {
                Some("download")
            }
            v if v.starts_with("panel:folder:") => Some("folder"),
            "engine:hy" if label == "使用本地模型" => {
                Some(if highlight { "check" } else { "model" })
            }
            "panel:open:external" if label != "外部工具" => Some("info"),
            "panel:open:backup" if label == "导入与备份" => Some("sync"),
            "panel:check" => Some("network"),
            "search" => Some("search"),
            "section:" => Some("back"),
            "unfold" => Some("book"),
            "cancel" => Some("close"),
            v if v.starts_with("delete:") => Some("clear"),
            _ => None,
        };
        let color = if highlight { t.accent } else { t.ink };
        row()
            .id(SharedString::from(k.clone()))
            .cursor_pointer()
            .justify_center()
            .gap(px(6.))
            .px_3()
            .py(px(6.))
            .min_h(px(34.))
            .border_1()
            .border_color(rgb(if highlight { t.accent } else { t.line }))
            .rounded(px(t.radius.min(8.)))
            .text_sm()
            .bg(rgb(if highlight { t.active } else { t.card }))
            .text_color(rgb(color))
            .hover(|s| s.bg(rgb(t.active)).border_color(rgb(t.accent)))
            .when_some(icon, |d, i| d.child(glyph(i, color).size(px(16.))))
            .child(self.tr(label))
            .on_click(cx.listener(move |s, _, w, c| s.click(&k, w, c)))
    }
    fn lang(&self, key: &str) -> &str {
        self.languages
            .iter()
            .find(|(_, code)| code == key)
            .map(|i| i.0.as_str())
            .unwrap_or("自动")
    }
}
impl Desktop {
    fn dark(&self, w: &Window) -> bool {
        match self.preferences.mode.as_str() {
            "dark" => true,
            "light" => false,
            _ => {
                self.themes[self.active].id == "focus"
                    || matches!(
                        w.appearance(),
                        WindowAppearance::Dark | WindowAppearance::VibrantDark
                    )
            }
        }
    }
    fn switch(
        &self,
        key: &'static str,
        label: &str,
        on: bool,
        c: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = &self.themes[self.active];
        row()
            .id(key)
            .cursor_pointer()
            .text_sm()
            .child(self.tr(label))
            .child(
                row()
                    .w(px(36.))
                    .h(px(20.))
                    .px(px(2.))
                    .rounded_full()
                    .bg(rgb(if on { t.accent } else { 0xaeb8c6 }))
                    .when(on, |d| d.justify_end())
                    .child(div().size_4().rounded_full().bg(rgb(0xffffff))),
            )
            .on_click(c.listener(move |s, _, w, c| s.click(key, w, c)))
    }
    fn title(&self, c: &mut Context<Self>) -> impl IntoElement {
        let t = &self.themes[self.active];
        let nav = |k: &'static str, img: &'static str, l: &str, c: &mut Context<Self>| {
            row()
                .id(k)
                .text_sm()
                .px_2()
                .py_1()
                .rounded_md()
                .hover(|d| d.bg(rgb(t.line)))
                .cursor_pointer()
                .child(glyph(img, t.ink))
                .when(!l.is_empty(), |d| d.child(self.tr(l)))
                .on_click(c.listener(move |s, _, w, c| s.click(k, w, c)))
        };
        let settings = self.section == "panel";
        gpui_component::TitleBar::new()
            .bg(rgb(t.page))
            .h(px(42.))
            .child(
                row()
                    .flex_1()
                    .pr_2()
                    .justify_between()
                    .when(settings, |d| {
                        d.child(nav("section:", "back", "返回翻译", c))
                    })
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .child(if settings {
                                "韩梅梅 · 设置"
                            } else {
                                "韩梅梅"
                            }),
                    )
                    .when(settings, |d| d.child(div().w_8()))
                    .when(self.section.is_empty(), |d| {
                        d.child(
                            row()
                                .gap_2()
                                .child(nav("section:history", "history", "历史", c))
                                .child(nav("section:book", "book", "生词本", c))
                                .child(nav("section:settings", "gear", "", c))
                                .child(div().h_5().w_px().bg(rgb(t.line))),
                        )
                    }),
            )
    }
}
impl Render for Desktop {
    fn render(&mut self, w: &mut Window, c: &mut Context<Self>) -> impl IntoElement {
        let t = &self.themes[self.active];
        let bar = self.title(c).into_any_element();
        col()
            .size_full()
            .gap_0()
            .font_family(ui_font())
            .font_weight(FontWeight::NORMAL)
            .text_color(rgb(t.ink))
            .text_size(px(14.))
            .child(bar)
            .child(div().flex_1().min_h_0().child(self.content(w, c)))
    }
}
impl Desktop {
    fn content(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = &self.themes[self.active];
        let width = f32::from(w.viewport_size().width);
        let dock = self.words.expanded;
        let sidebar = word_width(width, dock);
        let available = width - 24. - sidebar - if dock { MENU_GAP } else { 0. };
        let wide = split(t, available);
        let compact_actions = wide || available < 445.;
        let b = |k: &str, l: &str, h: bool, c: &mut Context<Self>| self.button(k, l, h, c);
        if self.section == "image" {
            return self.editor_view(cx);
        }
        if self.section == "panel" {
            return self.render_panel(width, cx);
        }
        if !self.section.is_empty() {
            let title = match self.section.as_str() {
                "book" => "生词本",
                "history" => "历史记录",
                _ => "设置",
            };
            let mut content = col()
                .size_full()
                .bg(rgb(t.page))
                .text_color(rgb(t.ink))
                .p_5()
                .child(
                    row()
                        .justify_between()
                        .child(b("section:", "返回翻译", false, cx))
                        .child(div().text_lg().font_weight(FontWeight::NORMAL).child(title))
                        .child(b("panel:open:backup", "导入与备份", false, cx)),
                );
            {
                content = content.child(
                    row()
                        .child(div().flex_1().child(Input::new(&self.query)))
                        .child(b("search", "搜索", true, cx)),
                );
                let list =
                    col()
                        .id("entries")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .when(self.records.is_empty(), |el| el.child("暂无记录"))
                        .children(
                            self.records
                                .iter()
                                .enumerate()
                                .map(|(i, (src, res, time))| {
                                    col()
                                        .p_3()
                                        .flex_shrink_0()
                                        .rounded(px(t.radius))
                                        .bg(rgb(t.card))
                                        .child(
                                            row()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_sm()
                                                        .child(time.clone()),
                                                )
                                                .when_some(self.ids.get(i), |d, id| {
                                                    d.child(b(
                                                        &format!("delete:{id}"),
                                                        if self.confirm_id == Some(*id) {
                                                            "确认删除"
                                                        } else {
                                                            "删除"
                                                        },
                                                        false,
                                                        cx,
                                                    ))
                                                })
                                                .child(b(
                                                    &format!("restore:{i}"),
                                                    if self.ids.get(i).is_some_and(|id| {
                                                        self.image_ids.contains(id)
                                                    }) {
                                                        "查看图片"
                                                    } else {
                                                        "载入翻译"
                                                    },
                                                    true,
                                                    cx,
                                                )),
                                        )
                                        .child(src.chars().take(160).collect::<String>())
                                        .child(
                                            div()
                                                .text_color(rgb(t.accent))
                                                .child(res.chars().take(160).collect::<String>()),
                                        )
                                }),
                        );
                content = content.child(list).child(
                    row()
                        .justify_center()
                        .when(self.page > 0, |el| {
                            el.child(b(&format!("page:{}", self.page - 1), "上一页", false, cx))
                        })
                        .child(format!("第 {} 页", self.page + 1))
                        .when(self.more, |el| {
                            el.child(b(&format!("page:{}", self.page + 1), "下一页", false, cx))
                        }),
                );
            }
            return content.into_any_element();
        }
        let mut options = vec![];
        match self.menu.as_str() {
            "tools" => {
                for (key, label) in [
                    ("join", "合并换行"),
                    ("tool:paste", "粘贴翻译"),
                    ("tool:ocr", "截图识别"),
                    ("panel:file:editor", "打开图片编辑"),
                    ("tool:document", "文档文本翻译"),
                    ("panel:open:glossary", "术语库"),
                ] {
                    options.push(b(key, label, false, cx));
                }
            }
            "source" | "target" => {
                for (name, code) in &self.languages {
                    options.push(b(&format!("{}:{code}", self.menu), name, false, cx))
                }
            }
            "engine" => {
                for (id, label) in ENGINES {
                    options.push(b(&format!("engine:{id}"), label, self.engine == id, cx));
                }
                options.push(b("panel:open:network", "网络代理", false, cx));
            }
            _ => {}
        }
        let icon = |name: &'static str| {
            svg()
                .path(name)
                .text_color(rgb(t.ink))
                .size(px(18.))
                .flex_none()
        };
        let action = |key: &'static str, label: &str, cx: &mut Context<Self>| {
            let hint = self.tr(label);
            div()
                .id(key)
                .size_8()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .text_color(rgb(t.ink))
                .opacity(0.9)
                .hover(|d| d.bg(rgb(t.line)).opacity(1.))
                .child(if key == "mic" && self.recording {
                    icon("stop").text_color(rgb(0xd23535))
                } else {
                    icon(key.split(':').next().unwrap())
                })
                .tooltip(move |w, c| {
                    gpui_component::tooltip::Tooltip::new(hint.clone()).build(w, c)
                })
                .on_click(cx.listener(move |s, _, w, c| s.click(key, w, c)))
        };
        let hidden_source = self.compact && self.preferences.hide_source;
        let shortcut = if self.preferences.enter_submit {
            "Enter"
        } else if cfg!(target_os = "macos") {
            "⌘ ↵"
        } else {
            "Ctrl ↵"
        };
        let primary = |cx: &mut Context<Self>| {
            let key = if self.busy { "cancel" } else { "translate" };
            row()
                .id(key)
                .flex_none()
                .justify_center()
                .h_10()
                .min_w(px(if compact_actions { 76. } else { 116. }))
                .px_4()
                .rounded(px(t.radius))
                .cursor_pointer()
                .bg(rgb(t.accent))
                .text_color(rgb(if t.accent == 0x79adff {
                    t.page
                } else {
                    0xffffff
                }))
                .hover(|d| d.opacity(0.88))
                .child(
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .child(self.tr(if self.busy { "取消" } else { "翻译" })),
                )
                .when(!self.busy && !compact_actions, |d| {
                    d.child(div().text_xs().opacity(0.85).child(shortcut))
                })
                .on_click(cx.listener(move |s, _, w, c| s.click(key, w, c)))
        };
        let panel = |bg| {
            col()
                .min_w_0()
                .min_h_0()
                .flex_1()
                .p_3()
                .rounded(px(t.radius))
                .bg(rgb(bg))
                .border_1()
                .border_color(rgb(t.line))
        };
        col()
            .size_full()
            .bg(rgb(t.page))
            .text_color(rgb(t.ink))
            .px_3().pt_2().pb_1().gap_2()
            .capture_action(cx.listener(|s, _: &TranslateNow, w, c| {
                c.stop_propagation();
                w.prevent_default();
                s.click("translate", w, c)
            }))
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, c| {
                if e.keystroke.key == "enter"
                    && (e.keystroke.modifiers.control
                        || e.keystroke.modifiers.platform
                        || (s.preferences.enter_submit
                            && !e.keystroke.modifiers.shift
                            && !e.keystroke.modifiers.alt))
                {
                    c.stop_propagation();
                    w.prevent_default();
                    s.click("translate", w, c)
                } else if e.keystroke.key == "escape" {
                    s.menu.clear();s.words.expanded=false;s.words.click+=1;
                    c.notify()
                }
            }))
            .when(self.compact&&(self.preferences.hide_source||self.preferences.hide_languages),|d|d.child(b("expand","显示原文",true,cx)))
            .child(
                row()
                    .when(self.compact && self.preferences.hide_languages, |d| {
                        d.hidden().h_0().overflow_hidden()
                    })
                    .justify_between()
                    .child(
                        row()
                            .child(b(
                                "menu:source",
                                if self.source == "auto" {
                                    "自动检测 ⌄"
                                } else {
                                    self.lang(&self.source)
                                },
                                false,
                                cx,
                            ).border_1().border_color(rgb(t.line)).min_w(px(126.)))
                            .child(b("swap", "⇄", false, cx))
                            .child(b(
                                "menu:target",
                                if self.target == "auto" {
                                    "自动中英 ⌄"
                                } else {
                                    self.lang(&self.target)
                                },
                                false,
                                cx,
                            ).border_1().border_color(rgb(t.line)).min_w(px(126.))),
                    )
                    .child(b(
                        "menu:engine",
                        &format!(
                            "{} ⌄",
                            ENGINES
                                .iter()
                                .find(|v| v.0 == self.engine)
                                .unwrap_or(&ENGINES[0])
                                .1
                        ),
                        false,
                        cx,
                    ).border_1().border_color(rgb(t.line)).min_w(px(154.))),
            )
            .when(!options.is_empty(), |d| {
                d.child(
                    menu_row()
                        .id("options")
                        .max_h(three_rows(self.preferences.scale))
                        .overflow_y_scroll()
                        .children(options.into_iter().map(|item|item.h(px(menu_height(self.preferences.scale))).flex_none())),
                )
            })
            .child(row().gap(px(MENU_GAP)).items_start().flex_1().min_h_0().child(div().flex_1().min_w_0().h_full().flex().flex_col()
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .when(wide, |d| d.flex_row())
                    .child(
                        panel(t.card)
                            .when(self.compact && self.preferences.hide_source, |d| {
                                d.hidden().flex_none().p_0().h_0().w_0().overflow_hidden()
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .id("source-editor")
                                    .on_mouse_down(MouseButton::Left,cx.listener(|s,_,_,_|s.words.click+=1))
                                    .on_mouse_up(MouseButton::Left,cx.listener(|s,e:&MouseUpEvent,w,c|s.editor_selection(e.click_count,w,c)))
                                    .on_key_up(cx.listener(|s,e:&KeyUpEvent,w,c|{
                                        if e.keystroke.modifiers.shift && matches!(e.keystroke.key.as_str(),"left"|"right"|"up"|"down"|"home"|"end"){s.editor_selection(1,w,c)}
                                    }))
                                    .child(Input::new(&self.input).appearance(false).h_full().font_family(self.preferences.read_font(false)).text_size(px(self.preferences.read_size(false)))) ,
                            )
                            .child(
                                row()
                                    .justify_between()
                                    .flex_wrap()
                                    .child(
                                        row()
                                            .gap(px(8.))
                                            .child(action(
                                                "mic",
                                                if self.recording {
                                                    "结束录音"
                                                } else {
                                                    "语音输入"
                                                },
                                                cx,
                                            ))
                                            .child(div().w_px().h_4().bg(rgb(t.line)))
                                            .child(row().id("paste").gap_1().cursor_pointer().text_sm().child(icon("paste")).when(!compact_actions,|d|d.child(self.tr("粘贴"))).on_click(cx.listener(|s,_,w,c|s.click("paste-only",w,c))))
                                            .child(action("speak:in", "朗读", cx))
                                            .child(action("copy:in", "复制", cx)).child(action("clear","清空",cx)).child(action("menu:tools","更多操作",cx)),
                                    )
                                    .child(primary(cx)),
                            ),
                    )
                    .child(
                        panel(t.active)
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .id("output")
                                            .size_full()
                                            .pr_3()
                                            .overflow_y_scroll()
                                            .track_scroll(&self.result_scroll)
                                            .text_size(px(self.preferences.read_size(true))).font_family(self.preferences.read_font(true))
                                            .child(if self.result.is_empty() {
                                                div()
                                                    .opacity(0.6)
                                                    .child(self.tr(if self.busy {
                                                        "翻译中…"
                                                    } else {
                                                        "译文"
                                                    }))
                                                    .into_any_element()
                                            } else if self.markdown
                                                && !self.result.contains("![")
                                                && !self.result.contains('<')
                                            {
                                                gpui_component::text::TextView::markdown(
                                                    "result-markdown",
                                                    self.result.clone(),
                                                    w,
                                                    cx,
                                                )
                                                .selectable(true)
                                                .h_auto()
                                                .into_any_element()
                                            } else {
                                                div().child(self.result.clone()).into_any_element()
                                            })
                                            .children(self.additional.iter().map(
                                                |(name, value)| {
                                                    col()
                                                        .mt_3()
                                                        .pt_3()
                                                        .border_t_1()
                                                        .border_color(rgb(t.line))
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .text_color(rgb(t.accent))
                                                                .child(name.clone()),
                                                        )
                                                        .child(value.clone())
                                                },
                                            )),
                                    )
                                    .vertical_scrollbar(&self.result_scroll),
                            )
                            .child(
                                row()
                                    .justify_between()
                                    .child(
                                        row()
                                            .gap(px(8.))
                                            .child(action("speak:out", "朗读", cx))
                                            .child(action("copy:out", "复制", cx)),
                                    )
                                    .when_some(self.progress, |d, (i, n)| {
                                        d.child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(t.accent))
                                                .child(format!("{i} / {n}")),
                                        )
                                    })
                                    .child(
                                        row()
                                            .gap(px(8.))
                                            .child(action("sendword", "发送", cx))
                                            .child(action("save", "收藏", cx))
                                            .when(hidden_source && self.busy, |d| {
                                                d.child(primary(cx))
                                            }),
                                    ),
                            ),
                    ),
            )
            ).when(dock,|d|d.child(div().w(px(sidebar)).flex_none().h_full().child(self.word_panel(cx)))))
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .child(
                        menu_row().children(
                            [
                                ("text-mode", "text", "文本翻译"),
                                ("tool:shot", "shot", "截图翻译"),
                                ("image", "image", "图片翻译"),
                            ]
                            .into_iter()
                            .map(|(key, glyph, label)| {
                                row()
                                    .id(key)
                                    .px_3()
                                    .py_2()
                                    .text_sm()
                                    .rounded(px(t.radius))
                                    .cursor_pointer()
                                    .when(key == "text-mode", |d| {
                                        d.rounded_none().border_b_2().border_color(rgb(t.accent)).text_color(rgb(t.accent))
                                    })
                                    .hover(|d| d.bg(rgb(t.line)))
                                    .when(key!="text-mode", |d| d.child(icon(glyph).text_color(rgb(if key == "text-mode" {
                                        t.accent
                                    } else {
                                        t.ink
                                    }))))
                                    .child(self.tr(label))
                                    .on_click(cx.listener(move |s, _, w, c| s.click(key, w, c)))
                            }),
                        ),
                    )
                    .when(!dock,|d|d.child(b("unfold","单词",false,cx))).child(self.switch("selection","划词助手",self.selection,cx)),
            )
            .when(
                !matches!(
                    self.status.as_str(),
                    "" | "翻译完成" | "翻译中…" | "Ctrl + Enter 翻译"
                ),
                |d| {
                    d.child(
                        div()
                            .text_sm()
                            .text_color(rgb(t.accent))
                            .child(self.tr(&self.status)),
                    )
                },
            )
            .into_any_element()
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--plugin-worker") {
        if backend::plugin::worker().is_err() {
            std::process::exit(1)
        }
        return;
    }
    if std::env::args().any(|a| a == "--native-check") {
        if let Err(e) = backend::diagnose() {
            eprintln!("{e:#}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args().any(|v| v == "--self-test") {
        let list = themes();
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].id, "native");
        println!(
            "韩梅梅 {}",
            option_env!("HANMEIMEI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
        );
        return;
    }
    Application::new().with_assets(icons::Icons).run(|cx| {
        gpui_component::init(cx);
        init_font(cx);
        if std::env::args().any(|arg| arg == "--selection") {
            selection::start(cx);
            return;
        }
        cx.bind_keys([KeyBinding::new("secondary-enter", TranslateNow, None)]);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.open_window(
            WindowOptions {
                app_id: Some("hanmeimei-gpui".into()),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(820.), px(670.)),
                    cx,
                ))),
                kind: if std::env::args().any(|v| v == "--pin") {
                    WindowKind::Floating
                } else {
                    WindowKind::Normal
                },
                window_min_size: Some(size(px(610.), px(560.))),
                titlebar: Some(gpui_component::TitleBar::title_bar_options()),
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            },
            |w, c| {
                w.set_window_title("韩梅梅");
                let view = c.new(|cx| Desktop::new(w, cx));
                c.new(|cx| Root::new(view, w, cx))
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
#[::core::prelude::v1::test]
fn presets() {
    let items = themes();
    assert_eq!(index(&items, "bad"), 0);
    assert_eq!(items.len(), 5);
    assert!(split(&items[2], 820.));
    assert!(!split(&items[2], 610.));
}

#[::core::prelude::v1::test]
fn reading_layout_limits() {
    let t = &themes()[2];
    assert!(!split(t, 759.));
    assert!(split(t, 760.));
    assert_eq!(content_height(2, 900.), 560.);
    assert_eq!(content_height(40, 900.), 820.);
    assert_eq!(content_height(40, 690.), 690.);
    assert_eq!(content_height(40, 500.), 560.);
}

#[core::prelude::v1::test]
fn sidebar_reserves_editor_space() {
    for width in [610., 798., 800., 1000., 1600.] {
        assert_eq!(word_width(width, false), 0.);
        let sidebar = word_width(width, true);
        assert!(sidebar >= 204. && width - 24. - MENU_GAP - sidebar >= 370.);
    }
}
