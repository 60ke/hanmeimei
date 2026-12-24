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
        self.panel = panel;
        self.section = "panel".into();
        self.status.clear();
    }
    pub fn panel_command(&mut self, cmd: &str, c: &mut Context<Self>) {
        if let Some(key) = cmd.strip_prefix("confirm:") {
            self.panel.confirm = key.into();
            return;
        }
        if cmd == "dismiss" {
            self.panel.confirm.clear();
            return;
        }
        if let Some(page) = cmd.strip_prefix("open:") {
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
    pub fn render_panel(&self, c: &mut Context<Self>) -> AnyElement {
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
            .flex_1()
            .min_h_0()
            .p_4()
            .bg(rgb(t.card))
            .rounded(px(t.radius))
            .when(!p.note.is_empty(), |d| {
                d.child(div().text_sm().child(self.tr(&p.note)))
            });
        let advanced = p.id == "advanced";
        let columns = if advanced || p.buttons.len() >= 6 {
            2
        } else {
            1
        };
        if advanced {
            body = body.gap_2().child(self.preferences_header(c));
        }
        let mut i = 0;
        while i < p.buttons.len() {
            if advanced && i % 4 == 0 {
                let group = [
                    "翻译与输入",
                    "阅读与快捷键",
                    "外观与窗口",
                    "截图与识别",
                    "生词与数据",
                    "扩展",
                ]
                .get(i / 4)
                .unwrap_or(&"其他");
                body = body.child(
                    div()
                        .mt_1()
                        .text_sm()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(t.accent))
                        .child(*group),
                );
            }
            let mut line = row().flex_shrink_0();
            for _ in 0..columns {
                if let Some((title, key, on)) = p.buttons.get(i) {
                    let idx = i;
                    let active = *on;
                    let indicator = if key.starts_with("open:") {
                        "›"
                    } else if active {
                        "✓"
                    } else {
                        ""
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
                            .child(div().flex_1().text_sm().child(self.tr(title)))
                            .child(div().child(indicator))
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
                    .gap_1()
                    .child(div().text_sm().child(self.tr(label)))
                    .child(Input::new(input)),
            );
        }
        if !p.submit.is_empty() {
            body = body.child(row().child(b("panel:submit", &p.submit, true, c)).when(
                p.id.starts_with("create:") || p.id.starts_with("edit:"),
                |d| d.child(b("panel:check", "测试连接", false, c)),
            ))
        }
        if !p.confirm.is_empty() {
            let name = p
                .buttons
                .iter()
                .find(|(_, key, _)| key == &format!("confirm:{}", p.confirm))
                .map(|x| x.0.as_str())
                .unwrap_or("此操作");
            body = col()
                .id("confirm-pane")
                .flex_1()
                .justify_center()
                .items_center()
                .child(format!("确认执行「{name}」？"))
                .child(row().child(b("panel:dismiss", "取消", false, c)).child(b(
                    &format!("panel:{}", p.confirm),
                    "确认",
                    true,
                    c,
                )));
        }
        col()
            .size_full()
            .bg(rgb(t.page))
            .text_color(rgb(t.ink))
            .p_5()
            .child(
                row()
                    .justify_between()
                    .when(!advanced, |d| {
                        d.child(b(
                            match p.id.split(':').next().unwrap_or_default() {
                                "term" => "panel:open:glossary",
                                "key" => "panel:open:keys",
                                "plugin" | "pluginsettings" => "panel:open:plugins",
                                "remote" => "panel:open:sync",
                                "voiceout" => "panel:open:speech",
                                "ocrlang" => "panel:open:ocr",
                                "edit" | "create" | "new" => "panel:open:translation",
                                _ => "panel:open:advanced",
                            },
                            "‹ 设置",
                            false,
                            c,
                        ))
                    })
                    .when(advanced, |d| d.child(b("section:", "‹ 返回翻译", false, c)))
                    .child(div().font_weight(FontWeight::NORMAL).child(self.tr(title)))
                    .when(!advanced, |d| d.child(b("section:", "返回翻译", false, c)))
                    .when(advanced, |d| d.child(div().w_24())),
            )
            .child(body.overflow_y_scrollbar())
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(t.accent))
                    .child(self.tr(&self.status)),
            )
            .into_any_element()
    }
    pub fn panel_btn(&mut self, i: usize, c: &mut Context<Self>) {
        if let Some((_, key, _)) = self.panel.buttons.get(i) {
            self.panel_command(&key.clone(), c)
        }
    }
}
