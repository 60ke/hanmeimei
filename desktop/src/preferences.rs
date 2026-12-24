use super::*;

impl Desktop {
    fn theme_preview(&self, item: &Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let current = &self.themes[self.active];
        let selected = current.id == item.id;
        let key = format!("theme:{}", item.id);
        let pane = |color| {
            col()
                .flex_1()
                .gap_1()
                .p_1()
                .rounded_sm()
                .bg(rgb(color))
                .child(
                    div()
                        .h(px(3.))
                        .w(relative(0.85))
                        .rounded_full()
                        .bg(rgb(item.ink))
                        .opacity(0.7),
                )
                .child(
                    div()
                        .h(px(3.))
                        .w(relative(0.56))
                        .rounded_full()
                        .bg(rgb(item.ink))
                        .opacity(0.35),
                )
        };
        col()
            .id(SharedString::from(key.clone()))
            .flex_1()
            .min_w_0()
            .gap_1()
            .cursor_pointer()
            .child(
                col()
                    .gap_1()
                    .p_2()
                    .h(px(89.))
                    .rounded_lg()
                    .border_2()
                    .border_color(rgb(if selected {
                        current.accent
                    } else {
                        current.line
                    }))
                    .hover(|s| s.border_color(rgb(current.accent)))
                    .bg(rgb(item.page))
                    .child(
                        row()
                            .gap_1()
                            .child(
                                div()
                                    .w_4()
                                    .h_1()
                                    .rounded_full()
                                    .bg(rgb(item.ink))
                                    .opacity(0.5),
                            )
                            .child(div().flex_1())
                            .child(div().w_5().h_1().rounded_full().bg(rgb(item.accent))),
                    )
                    .child(
                        col()
                            .gap_1()
                            .flex_1()
                            .when(item.layout == "split", |d| d.flex_row())
                            .child(
                                pane(item.card).child(row().justify_end().child(
                                    div().w_4().h(px(5.)).bg(rgb(item.accent)).rounded_sm(),
                                )),
                            )
                            .child(pane(item.active)),
                    ),
            )
            .child(
                div()
                    .text_center()
                    .text_sm()
                    .text_color(rgb(if selected {
                        current.accent
                    } else {
                        current.ink
                    }))
                    .child(self.tr(&item.name)),
            )
            .on_click(cx.listener(move |s, _, w, c| s.click(&key, w, c)))
    }

    pub fn preferences_header(&self, c: &mut Context<Self>) -> Div {
        let t = &self.themes[self.active];
        let prefs = &self.preferences;
        let label = |name: &str| div().w(px(105.)).text_sm().child(self.tr(name));
        let rule = || div().h_px().flex_none().bg(rgb(t.line));
        let button = |key: &str, name: &str, c: &mut Context<Self>| {
            self.button(key, name, false, c)
                .border_1()
                .border_color(rgb(t.line))
                .py_1()
        };
        let mut page = col()
            .flex_none()
            .gap_2()
            .child(self.tr("主题"))
            .child(
                row()
                    .items_start()
                    .children(themes().iter().map(|item| self.theme_preview(item, c))),
            )
            .child(rule())
            .child(row().child(label("外观模式")).children(
                [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")].map(|(key, name)| {
                    button(&format!("pref:mode:{key}"), name, c).when(prefs.mode == key, |d| {
                        d.bg(rgb(t.accent)).text_color(rgb(if self.dark_palette() {
                            0x141a23
                        } else {
                            0xffffff
                        }))
                    })
                }),
            ))
            .child(row().child(label("界面语言")).child(
                button("panel:open:locale", &format!("{}  ⌄", prefs.locale), c).min_w(px(176.)),
            ))
            .child(rule())
            .child(self.tr("阅读字体"));
        for (out, key, label_text, font) in [
            (false, "source", "原文字体", &prefs.source_font),
            (true, "result", "译文字体", &prefs.result_font),
        ] {
            let menu = format!("{key}_font");
            page = page.child(
                row()
                    .child(label(label_text))
                    .child(
                        button(
                            &format!("menu:{menu}"),
                            &format!(
                                "{}  ⌄",
                                if font.is_empty() {
                                    "系统默认"
                                } else {
                                    font
                                }
                            ),
                            c,
                        )
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .child(button(&format!("pref:{key}_size:-1"), "−", c))
                    .child(div().text_sm().child(prefs.read_size(out).to_string()))
                    .child(button(&format!("pref:{key}_size:1"), "+", c)),
            );
            if self.menu == menu {
                let mut names = c.text_system().all_font_names();
                names.sort();
                names.dedup();
                names.insert(0, String::new());
                page = page.child(
                    col()
                        .id("font-list")
                        .gap_2()
                        .h(px(144.))
                        .flex_none()
                        .overflow_y_scroll()
                        .children(names.into_iter().filter(|n| !n.starts_with('.')).map(|n| {
                            button(
                                &format!("pref:{menu}:{n}"),
                                if n.is_empty() { "系统默认" } else { &n },
                                c,
                            )
                            .flex_none()
                        })),
                );
            }
        }
        page.child(
            col()
                .p_2()
                .gap_1()
                .rounded_md()
                .bg(rgb(t.page))
                .child(
                    div()
                        .font_family(prefs.read_font(false))
                        .text_size(px(prefs.read_size(false)))
                        .child("The best way to predict the future is to create it."),
                )
                .child(
                    div()
                        .font_family(prefs.read_font(true))
                        .text_size(px(prefs.read_size(true)))
                        .child("预测未来最好的方式，就是创造未来。"),
                ),
        )
        .child(rule())
        .child(self.tr("启动与窗口"))
        .child(
            self.switch("pref:login", "开机自动启动", prefs.login, c)
                .justify_between(),
        )
        .child(
            self.switch(
                "pref:tray_close",
                "关闭窗口时最小化到托盘",
                prefs.tray_close,
                c,
            )
            .justify_between(),
        )
    }
    fn dark_palette(&self) -> bool {
        self.themes[self.active].page < 0x808080
    }
}
impl Presentation {
    pub(super) fn read_font(&self, out: bool) -> String {
        let f = if out {
            &self.result_font
        } else {
            &self.source_font
        };
        if f.is_empty() {
            ui_font().into()
        } else {
            f.clone()
        }
    }
    pub(super) fn read_size(&self, out: bool) -> f32 {
        match (
            if out {
                self.result_size
            } else {
                self.source_size
            },
            out,
        ) {
            (0, true) => 18.,
            (0, false) => 16.,
            (n, _) => n.clamp(12, 36) as f32,
        }
    }
}
