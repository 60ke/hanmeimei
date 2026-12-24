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

    pub fn preferences_header(&self, cx: &mut Context<Self>) -> Div {
        let t = &self.themes[self.active];
        let b = |k: &str, l: &str, h: bool, c: &mut Context<Self>| self.button(k, l, h, c);
        let label = |name: &str| {
            div()
                .text_sm()
                .text_color(rgb(t.accent))
                .child(self.tr(name))
        };
        col()
            .flex_none()
            .gap_2()
            .pb_2()
            .child(label("界面主题"))
            .child(
                row()
                    .items_start()
                    .children(self.themes.iter().map(|item| self.theme_preview(item, cx))),
            )
            .child(label("默认翻译服务"))
            .child(
                row().flex_wrap().gap_1().children(
                    ENGINES
                        .iter()
                        .map(|(id, name)| b(&format!("engine:{id}"), name, self.engine == *id, cx)),
                ),
            )
            .when(self.engine == "hy", |d| {
                d.child(
                    row()
                        .flex_wrap()
                        .child(if self.busy {
                            b("cancel", "取消", true, cx)
                        } else {
                            b("prepare", "下载 / 校验共享模型", true, cx)
                        })
                        .child(div().text_sm().child(self.model.clone())),
                )
            })
            .when(self.engine == "microsoft" || self.engine == "google", |d| {
                d.child(
                    div().text_sm().opacity(0.8).child(
                        self.tr("在线翻译会将原文发送至所选服务。网络连接可在代理设置中调整。"),
                    ),
                )
            })
            .child(
                row()
                    .flex_wrap()
                    .child(b(
                        "selection",
                        if self.selection {
                            "划词助手 · 开"
                        } else {
                            "划词助手 · 关"
                        },
                        self.selection,
                        cx,
                    ))
                    .child(b(
                        "shortcuts",
                        if self.shortcuts {
                            "全局快捷键 · 开"
                        } else {
                            "全局快捷键 · 关"
                        },
                        self.shortcuts,
                        cx,
                    )),
            )
    }
}
