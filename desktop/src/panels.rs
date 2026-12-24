use super::*;

#[derive(Default)]
pub(super) struct Panel {
    pub id: String,
    fields: Vec<(String, String, Entity<InputState>)>,
    buttons: Vec<(String, String, bool)>,
    note: String,
    submit: String,
    confirm: String,
}
fn val(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().into()
}
impl Desktop {
    pub fn load_panel(&mut self, v: &Value, w: &mut Window, c: &mut Context<Self>) {
        let mut panel = Panel {
            id: val(v, "panel"),
            note: val(v, "note"),
            submit: val(v, "submit"),
            ..Default::default()
        };
        if let Some(fields) = v["fields"].as_array() {
            for f in fields {
                let input = c.new(|cx| {
                    InputState::new(w, cx)
                        .masked(f["secret"] == true)
                        .default_value(val(f, "value"))
                });
                panel.fields.push((val(f, "title"), val(f, "key"), input));
            }
        }
        if let Some(buttons) = v["buttons"].as_array() {
            for b in buttons {
                panel
                    .buttons
                    .push((val(b, "title"), val(b, "key"), b["active"] == true))
            }
        }
        self.menu.clear();
        self.panel = panel;
        self.section = "panel".into();
        self.status.clear();
    }
    pub fn panel_command(&mut self, cmd: &str, c: &mut Context<Self>) {
        if let Some(id) = cmd.strip_prefix("folder:") {
            let result = backend::resources::folder(id).and_then(|path| {
                std::fs::create_dir_all(&path)?;
                let url = reqwest::Url::from_directory_path(path)
                    .map_err(|_| anyhow::anyhow!("目录无效"))?;
                c.open_url(url.as_str());
                Ok(())
            });
            if let Err(e) = result {
                self.status = e.to_string()
            }
            return;
        }
        if let Some(id) = cmd.strip_prefix("guide:") {
            if let Some((_, _, url)) = backend::resources::GUIDES.iter().find(|g| g.0 == id) {
                c.open_url(url)
            }
            return;
        }
        if let Some(key) = cmd.strip_prefix("confirm:") {
            self.panel.confirm = key.into();
            return;
        }
        if cmd == "dismiss" {
            self.panel.confirm.clear();
            return;
        }
        if let Some(page) = cmd.strip_prefix("open:") {
            if matches!(page, "localmodel" | "about") {
                self.panel = Panel {
                    id: page.to_owned(),
                    ..Default::default()
                };
                self.status.clear();
                if page == "localmodel" {
                    send(json!({"action":"model"}));
                }
                c.notify();
                return;
            }
            if page == "advanced" {
                send(json!({"action":"model"}));
            }
            send(json!({"action":"panel","value":page}));
            return;
        }
        if let Some(file) = cmd.strip_prefix("file:") {
            self.pick(file, c);
            return;
        }
        let mut fields = serde_json::Map::new();
        if matches!(cmd, "submit" | "check" | "proxy:manual") {
            for (_, key, input) in &self.panel.fields {
                fields.insert(key.clone(), json!(input.read(c).value().to_string()));
            }
        }
        self.status = "处理中…".into();
        self.panel.confirm.clear();
        send(json!({"action":"change","panel":self.panel.id,"cmd":cmd,"fields":fields}));
    }
    pub fn pick(&mut self, key: &str, c: &mut Context<Self>) {
        let key = key.to_owned();
        if matches!(key.as_str(), "bookout" | "termsout" | "saveimage") {
            let name = match key.as_str() {
                "bookout" => "韩梅梅生词.csv",
                "termsout" => "韩梅梅术语.csv",
                _ => "韩梅梅截图.png",
            };
            let path = std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(std::path::PathBuf::from)
                .unwrap_or_default();
            let rx = c.prompt_for_new_path(&path, Some(name));
            c.spawn(async move |_, _| {
                if let Ok(Ok(Some(path))) = rx.await {
                    send(json!({"action":"file","value":key,"paths":[path]}))
                }
            })
            .detach();
        } else {
            let rx = c.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: key == "stitch",
                prompt: Some("选择文件".into()),
            });
            c.spawn(async move |_, _| {
                if let Ok(Ok(Some(paths))) = rx.await {
                    send(json!({"action":"file","value":key,"paths":paths}))
                }
            })
            .detach();
        }
    }
    pub fn render_panel(&self, width: f32, c: &mut Context<Self>) -> AnyElement {
        let t = &self.themes[self.active];
        let p = &self.panel;
        let title = match p.id.split(':').next().unwrap_or_default() {
            "typography" => "字体与强调色",
            "selectionbar" => "划词工具栏",
            "visible" => "翻译结果显示",
            "pair" => "语言组合",
            "detector" => "语言检测服务",
            "placement" => "窗口位置",
            "trayclick" => "托盘单击操作",
            "locale" => "界面语言",
            "effects" => "截图与导出",
            "toolbar" => "截图工具栏",
            "general" => "文本与行为",
            "network" => "网络代理",
            "term" | "glossary" => "术语库",
            "translation" => "翻译服务",
            "speech" | "voiceout" => "语音朗读",
            "plugins" | "plugin" | "pluginsettings" => "插件管理",
            "key" | "keys" => "全局快捷键",
            "backup" => "备份与恢复",
            "sync" | "remote" => "生词同步",
            "edit" | "create" | "new" => "服务配置",
            "retention" => "历史记录",
            "order" => "服务顺序",
            "ocr" | "ocrlang" => "图片识别",
            "voice" => "语音输入",
            "selectionfilter" => "划词应用范围",
            "vision" | "visionask" => "AI 看图",
            "webdav" => "WebDAV 备份",
            "languages" => "常用语言",
            "appearance" => "窗口与启动",
            "wordbooks" | "sendword" => "生词服务",
            "eudic" => "欧路词典",
            "anki" => "AnkiConnect",
            "restore" => "恢复备份",
            _ => "设置",
        };
        let b = |k: &str, l: &str, h: bool, c: &mut Context<Self>| self.button(k, l, h, c);
        let mut body = col()
            .id(SharedString::from(format!("panel-body-{}", p.id)))
            .w_full()
            .flex_none()
            .p_5()
            .bg(rgb(t.card))
            .rounded(px(t.radius));
        let advanced = p.id == "advanced";
        let groups: [(&str, &str, &[(&str, &str)]); 12] = [
            (
                "gear",
                "通用与外观",
                &[
                    ("advanced", "通用与外观"),
                    ("appearance", "窗口行为"),
                    ("trayclick", "托盘单击"),
                    ("typography", "强调色"),
                    ("general", "文本行为"),
                    ("locale", "界面语言"),
                ],
            ),
            (
                "text",
                "翻译服务",
                &[
                    ("translation", "自定义服务"),
                    ("languages", "常用语言"),
                    ("glossary", "术语库"),
                ],
            ),
            (
                "model",
                "本地模型",
                &[("localmodel", "模型与词典"), ("external", "外部工具")],
            ),
            (
                "shot",
                "截图与识别",
                &[
                    ("ocr", "图片识别"),
                    ("ocrlang", "识别语言"),
                    ("toolbar", "工具栏"),
                    ("effects", "截图与导出"),
                ],
            ),
            (
                "cursor",
                "划词助手",
                &[
                    ("selectionbar", "划词工具栏"),
                    ("selectionfilter", "应用范围"),
                ],
            ),
            (
                "mic",
                "语音输入与朗读",
                &[("voice", "语音输入"), ("speech", "朗读")],
            ),
            ("keys", "快捷键", &[("keys", "全局快捷键")]),
            (
                "book",
                "词典与生词本",
                &[
                    ("wordbooks", "生词服务"),
                    ("sync", "生词同步"),
                    ("retention", "历史记录"),
                ],
            ),
            ("network", "网络代理", &[("network", "网络代理")]),
            (
                "sync",
                "备份与同步",
                &[("backup", "备份与恢复"), ("webdav", "WebDAV")],
            ),
            ("list", "插件管理", &[("plugins", "插件管理")]),
            ("info", "关于", &[("about", "关于")]),
        ];
        let page = p.id.split(':').next().unwrap_or_default();
        let parent = match page {
            "term" => "glossary",
            "key" => "keys",
            "plugin" | "pluginsettings" => "plugins",
            "remote" => "sync",
            "voiceout" => "speech",
            "edit" | "create" | "new" | "order" => match p.id.split(':').nth(1) {
                Some("ocr") => "ocr",
                Some("speech") => "speech",
                _ => "translation",
            },
            "visible" | "detector" | "pair" => "translation",
            "placement" => "appearance",
            "restore" => "backup",
            "eudic" | "anki" | "sendword" => "wordbooks",
            "vision" | "visionask" => "ocr",
            _ => page,
        };
        let current = groups
            .iter()
            .position(|(_, _, pages)| pages.iter().any(|(id, _)| *id == parent))
            .unwrap_or(0);
        let (_, name, links) = groups[current];
        let query = self.search.read(c).value().to_lowercase();
        let mut side = col()
            .id("sidebar")
            .gap(px(6.))
            .p_2()
            .h_full()
            .w(px(174.))
            .overflow_y_scroll()
            .border_r_1()
            .border_color(rgb(t.line))
            .child(Input::new(&self.search));
        for (i, (img, title, pages)) in groups.iter().enumerate() {
            if let Some((id, _)) = pages.iter().find(|(_, child)| {
                self.tr(title).to_lowercase().contains(&query)
                    || self.tr(child).to_lowercase().contains(&query)
            }) {
                let cmd = format!("open:{id}");
                let color = if i == current { t.accent } else { t.ink };
                side = side.child(
                    row()
                        .id(("category", i))
                        .flex_none()
                        .rounded_md()
                        .px_2()
                        .py_2()
                        .text_sm()
                        .text_color(rgb(color))
                        .child(glyph(img, color))
                        .child(self.tr(title))
                        .when(i == current, |d| d.bg(rgb(t.active)))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(t.line)))
                        .on_click(c.listener(move |s, _, _, c| s.panel_command(&cmd, c))),
                );
            }
        }
        let title = match p.id.as_str() {
            "remote:gist" => "生词同步 · GitHub Gist",
            "remote:drive" => "生词同步 · Google Drive",
            "remote:onedrive" => "生词同步 · OneDrive",
            "remote:s3" => "生词同步 · S3",
            "remote:webdav" => "生词同步 · WebDAV",
            _ => title,
        };
        let mut intro = col().gap_3().flex_none().child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::BOLD)
                .child(self.tr(if parent == page { name } else { title })),
        );
        if links.len() > 1 || parent != page {
            // Keep tab outlines visible even when the pointer is elsewhere.
            intro = intro.child(menu_row().gap_2().children(links.iter().map(|(id, label)| {
                let selected = *id == parent;
                b(&format!("panel:open:{id}"), label, selected, c)
                    .flex_none()
                    .min_h(px(34.))
                    .px_3()
                    .py_1()
                    .when(!selected, |d| d.bg(rgb(t.page)))
            })));
        }
        if advanced {
            intro = intro.child(self.preferences_header(c));
        }
        if page == "translation" {
            intro = intro.child(self.tr("默认翻译服务"));
            let columns = if width < 720. * self.preferences.scale.max(1.) {
                2
            } else {
                4
            };
            for engines in ENGINES.chunks(columns) {
                intro = intro.child(row().gap(px(MENU_GAP)).children(engines.iter().map(
                    |(id, label)| {
                        b(&format!("engine:{id}"), label, self.engine == *id, c)
                            .flex_1()
                            .min_w_0()
                            .px_1()
                            .text_center()
                    },
                )));
            }
        }
        if page == "localmodel" {
            let heading = |icon, label: &'static str| {
                row()
                    .gap_2()
                    .child(glyph(icon, t.accent))
                    .child(div().font_weight(FontWeight::MEDIUM).child(label))
            };
            let line = || div().h_px().bg(rgb(t.line)).flex_none();
            let mut path = std::path::PathBuf::from(&self.location);
            path.pop();
            let location = dirs::home_dir()
                .and_then(|home| {
                    path.strip_prefix(home)
                        .ok()
                        .map(|relative| std::path::Path::new("~").join(relative))
                })
                .unwrap_or(path);
            let limit = ((width - 224.) / (8. * self.preferences.scale.max(1.))).max(12.) as usize;
            let mut suffix = std::path::PathBuf::new();
            for part in location.components().rev() {
                let next = if suffix.as_os_str().is_empty() {
                    std::path::PathBuf::from(part.as_os_str())
                } else {
                    std::path::Path::new(part.as_os_str()).join(&suffix)
                };
                if !suffix.as_os_str().is_empty() && next.to_string_lossy().chars().count() > limit
                {
                    break;
                }
                suffix = next;
            }
            let location = if suffix == location {
                location
            } else {
                std::path::Path::new("…").join(suffix)
            }
            .to_string_lossy()
            .into_owned();
            if width < 740. {
                intro = intro.gap_2();
            }
            intro = intro
                .child(heading("model", "腾讯混元 · Hy-MT2 1.8B"))
                .child(div().text_sm().child(format!(
                    "{} · 优先复用浏览器模型，首次下载约 1.13 GB",
                    self.model
                )))
                .child(
                    div()
                        .text_size(px(13.))
                        .flex_none()
                        .min_h(px(22.))
                        .text_ellipsis()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(location),
                )
                .child(
                    menu_row()
                        .child(if self.busy {
                            b("cancel", "取消", true, c)
                        } else {
                            b("prepare", "下载 / 校验", false, c)
                        })
                        .child(b("panel:folder:hy", "打开目录", false, c))
                        .child(b("engine:hy", "使用本地模型", self.engine == "hy", c)),
                );
            for (icon, label, folder, action, title) in [
                (
                    "shot",
                    "PaddleOCR · 截图与图片识别",
                    "ocr",
                    "confirm:download_paddle",
                    "下载 / 校验",
                ),
                (
                    "mic",
                    "Whisper / 千问 · 语音输入",
                    "voice",
                    "open:voice",
                    "选择与下载",
                ),
                (
                    "book",
                    "ECDICT · 离线词典",
                    "dictionary",
                    "confirm:dictionary",
                    "下载词典",
                ),
            ] {
                let actions = menu_row()
                    .flex_none()
                    .child(b(&format!("panel:{action}"), title, false, c).min_w(px(118.)))
                    .child(b(&format!("panel:folder:{folder}"), "打开目录", false, c));
                intro = intro.child(line()).child(
                    menu_row()
                        .justify_between()
                        .when(width < 740. * self.preferences.scale.max(1.), |d| {
                            d.flex_col().flex_nowrap().items_start().gap_2().flex_none()
                        })
                        .child(heading(icon, label))
                        .child(actions),
                );
            }
        }
        if matches!(page, "voice" | "ocr") {
            intro = intro.child(
                menu_row()
                    .child(b(&format!("panel:folder:{page}"), "打开模型目录", false, c))
                    .child(b("panel:open:external", "外部工具安装指南", false, c))
                    .when(page == "ocr", |d| {
                        d.child(b(
                            "panel:confirm:download_paddle",
                            "下载 / 校验 PaddleOCR",
                            false,
                            c,
                        ))
                    }),
            );
        }
        if self.busy && matches!(page, "voice" | "ocr") {
            intro = intro.child(b("cancel", "取消", false, c));
        }
        if page == "about" {
            intro = intro
                .child(format!(
                    "韩梅梅  {}",
                    option_env!("HANMEIMEI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
                ))
                .child("GPL-3.0 · 英美音标数据来自 ipa-dict");
        }
        if page == "keys" {
            intro = intro.child(self.switch("shortcuts", "全局快捷键", self.shortcuts, c));
        }
        if page == "selectionbar" {
            intro = intro.child(self.switch("selection", "划词助手", self.selection, c));
        }
        body = body
            .gap(px(MENU_GAP))
            .child(intro)
            .when(!p.note.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(13.))
                        .opacity(0.82)
                        .child(self.tr(&p.note)),
                )
            });
        let columns = if page != "external"
            && width >= 720. * self.preferences.scale.max(1.)
            && p.buttons.len() >= 6
        {
            2
        } else {
            1
        };
        let mut i = 0;
        while !advanced && i < p.buttons.len() {
            let mut line = row().gap(px(MENU_GAP)).flex_shrink_0();
            for _ in 0..columns {
                if let Some((title, key, on)) = p.buttons.get(i) {
                    let idx = i;
                    let active = *on;
                    let indicator = if active {
                        Some("check")
                    } else if key.starts_with("open:") {
                        Some(if key == "open:external" {
                            "sync"
                        } else {
                            "next"
                        })
                    } else if key.starts_with("guide:") {
                        Some("open")
                    } else if key.starts_with("folder:") {
                        Some("folder")
                    } else if key.starts_with("confirm:download")
                        || key.starts_with("confirm:dictionary")
                    {
                        Some("download")
                    } else {
                        None
                    };
                    let color = if active { t.accent } else { t.ink };
                    line = line.child(
                        row()
                            .id(("choice", i))
                            .flex_1()
                            .min_w_0()
                            .justify_between()
                            .px_4()
                            .py_2()
                            .border_1()
                            .border_color(rgb(if active { t.accent } else { t.line }))
                            .bg(rgb(if active { t.active } else { t.page }))
                            .rounded(px(t.radius))
                            .cursor_pointer()
                            .hover(|d| d.border_color(rgb(t.accent)))
                            .text_color(rgb(color))
                            .child(div().flex_1().min_w_0().text_sm().child(self.tr(title)))
                            .when_some(indicator, |d, i| d.child(glyph(i, color).size(px(16.))))
                            .on_click(c.listener(move |s, _, _, cx| {
                                s.panel_btn(idx, cx);
                                cx.notify()
                            })),
                    );
                } else {
                    line = line.child(div().flex_1())
                }
                i += 1;
            }
            body = body.child(line);
        }
        for (label, _, input) in &p.fields {
            body = body.child(
                col()
                    .flex_shrink_0()
                    .gap_2()
                    .child(div().text_sm().child(self.tr(label)))
                    .child(Input::new(input)),
            );
        }
        if !p.submit.is_empty() {
            body = body.child(
                menu_row()
                    .child(b("panel:submit", &p.submit, true, c))
                    .when(
                        p.id.starts_with("create:") || p.id.starts_with("edit:"),
                        |d| d.child(b("panel:check", "测试连接", false, c)),
                    ),
            )
        }
        if !p.confirm.is_empty() {
            let name = p
                .buttons
                .iter()
                .find(|(_, key, _)| key == &format!("confirm:{}", p.confirm))
                .map(|x| x.0.as_str())
                .unwrap_or(match p.confirm.as_str() {
                    "download_paddle" => "下载 / 校验 PaddleOCR 模型（约 53 MB）",
                    "dictionary" => "下载 ECDICT 词典",
                    _ => "此操作",
                });
            body = col()
                .id("confirm-pane")
                .flex_1()
                .justify_center()
                .items_center()
                .child(format!("确认执行「{name}」？"))
                .child(
                    menu_row()
                        .child(b("panel:dismiss", "取消", false, c))
                        .child(b(&format!("panel:{}", p.confirm), "确认", true, c)),
                );
        }
        row()
            .size_full()
            .gap_0()
            .items_start()
            .bg(rgb(t.page))
            .text_color(rgb(t.ink))
            .child(side)
            .child(
                col()
                    .h_full()
                    .min_w_0()
                    .flex_1()
                    .gap_0()
                    .bg(rgb(t.card))
                    // The scrollbar takes the outer styles. Keep the column and its gaps inside.
                    .child(
                        div()
                            .id(SharedString::from(format!("scroll-{}", p.id)))
                            .flex_1()
                            .min_h_0()
                            .child(body.rounded_none())
                            .overflow_y_scrollbar(),
                    )
                    .when(!self.status.is_empty(), |d| {
                        d.child(
                            div()
                                .px_4()
                                .pb_2()
                                .text_right()
                                .text_size(px(13.))
                                .text_color(rgb(t.accent))
                                .child(self.tr(&self.status)),
                        )
                    }),
            )
            .into_any_element()
    }
    pub fn panel_btn(&mut self, i: usize, c: &mut Context<Self>) {
        if let Some((_, key, _)) = self.panel.buttons.get(i) {
            self.panel_command(&key.clone(), c)
        }
    }
}
