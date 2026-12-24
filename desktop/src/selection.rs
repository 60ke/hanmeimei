use super::*;
pub struct Assistant;
impl Render for Assistant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        row()
            .size_full()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x172438))
            .justify_center()
            .child(
                img(Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    include_bytes!("../../assets/hanmeimei/theme-icon.png").to_vec(),
                )))
                .size_6(),
            )
            .children(
                [
                    ("local-selection", "翻译"),
                    ("translate-copy", "译并复制"),
                    ("speak", "朗读"),
                    ("replace", "替换"),
                ]
                .into_iter()
                .map(|(id, title)| {
                    div()
                        .id(id)
                        .text_sm()
                        .rounded_md()
                        .px_2()
                        .py_1()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(0xddeaff)))
                        .child(title)
                        .on_click(cx.listener(move |_, _, _, c| {
                            println!("{id}");
                            c.quit()
                        }))
                }),
            )
    }
}
pub fn start(cx: &mut gpui::App) {
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(310.), px(44.)),
                cx,
            ))),
            focus: false,
            titlebar: None,
            kind: WindowKind::PopUp,
            ..Default::default()
        },
        |_, c| c.new(|_| Assistant),
    )
    .unwrap();
}
pub struct Pin(pub std::path::PathBuf);
impl Render for Pin {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        img(self.0.clone())
            .size_full()
            .object_fit(ObjectFit::Contain)
    }
}
