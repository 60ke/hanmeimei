use super::*;

#[derive(Deserialize)]
pub struct Assistant {
    vertical: bool,
    buttons: Vec<(String, String)>,
}
impl Assistant {
    fn dimensions(&self) -> (f32, f32) {
        let widths = self.buttons.iter().map(|(_, s)| {
            s.chars()
                .map(|c| if c.is_ascii() { 8.0 } else { 15.0 })
                .sum::<f32>()
                + 26.
        });
        if self.vertical {
            (
                widths.fold(56., f32::max),
                44. + 38. * self.buttons.len() as f32,
            )
        } else {
            (48. + widths.sum::<f32>(), 44.)
        }
    }
}
impl Render for Assistant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        row()
            .font_family(ui_font())
            .when(self.vertical, |d| d.flex_col())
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
            .children(self.buttons.iter().cloned().map(|(id, title)| {
                div()
                    .id(SharedString::from(id.clone()))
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
            }))
    }
}
pub fn start(cx: &mut gpui::App) {
    let options: Assistant = std::env::args()
        .nth(2)
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_else(|| Assistant {
            vertical: false,
            buttons: vec![
                ("local-selection".into(), "翻译".into()),
                ("close".into(), "×".into()),
            ],
        });
    let (width, height) = options.dimensions();
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(width), px(height)),
                cx,
            ))),
            focus: false,
            titlebar: None,
            kind: WindowKind::PopUp,
            ..Default::default()
        },
        move |_, c| c.new(|_| options),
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
