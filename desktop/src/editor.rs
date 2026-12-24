use super::*;
use std::{cell::Cell, rc::Rc};

#[derive(Default)]
pub struct Editor {
    pub dimensions: (f32, f32),
    area: Rc<Cell<Bounds<Pixels>>>,
    start: Option<Point<Pixels>>,
    end: Option<Point<Pixels>>,
    mode: String,
    stroke: Vec<(f32, f32)>,
}
impl Editor {
    fn point(&self, pos: Point<Pixels>) -> (f32, f32) {
        let bounds = self.area.get();
        let (iw, ih) = self.dimensions;
        let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let k = (bw / iw).min(bh / ih);
        let x = (f32::from(pos.x - bounds.origin.x) - (bw - iw * k) * 0.5) / k;
        let y = (f32::from(pos.y - bounds.origin.y) - (bh - ih * k) * 0.5) / k;
        (x.clamp(0., iw), y.clamp(0., ih))
    }
    pub fn select(&mut self, mode: &str) {
        self.mode = mode.into();
        self.start = None;
        self.end = None
    }
}
impl Desktop {
    pub fn editor_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = &self.themes[self.active];
        let b = |k: &str, l: &str, h: bool, c: &mut Context<Self>| self.button(k, l, h, c);
        let area = self.editor.area.clone();
        let drag = self.editor.start.zip(self.editor.end);
        let image = div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .cursor_crosshair()
            .child(
                img(self.image.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .child(
                canvas(
                    move |bounds, _, _| area.set(bounds),
                    move |_, _, win, _| {
                        if let Some((a, b)) = drag {
                            let r = Bounds::new(
                                point(a.x.min(b.x), a.y.min(b.y)),
                                size((a.x - b.x).abs(), (a.y - b.y).abs()),
                            );
                            win.paint_quad(outline(r, rgb(0x1468f0), BorderStyle::Solid));
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    if !s.busy {
                        s.editor.stroke.clear();s.editor.start = Some(e.position);
                        s.editor.end = None;
                        cx.notify()
                    }
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.editor.start.is_some() {
                    s.editor.end = Some(e.position);if s.editor.mode=="pen"{let p=s.editor.point(e.position);s.editor.stroke.push(p);}
                    cx.notify()
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.editor.start = None;
                    s.editor.end = None;
                    cx.notify()
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, e: &MouseUpEvent, w, cx| {
                    if let Some(a) = s.editor.start.take() {
                        let p = s.editor.point(a);
                        let q = s.editor.point(e.position);
                        s.editor.end = None;
                        if s.editor.mode=="number" || (p.0 - q.0).abs() > 2. || (p.1 - q.1).abs() > 2. {
                            if s.editor.mode=="scroll" { w.minimize_window(); }
                            send(json!({"action":"edit","mode":s.editor.mode,"points":[p,q],"stroke":s.editor.stroke,"label":s.annotation.read(cx).value().to_string()}));
                        }
                        cx.notify()
                    }
                }),
            );
        let actions = [
            ("裁剪", "editmode:crop"),
            ("矩形", "editmode:box"),
            ("椭圆", "editmode:circle"),
            ("箭头", "editmode:arrow"),
            ("线条", "editmode:line"),
            ("画笔", "editmode:pen"),
            ("高亮", "editmode:highlight"),
            ("文字", "editmode:text"),
            ("数字标注", "editmode:number"),
            ("马赛克", "editmode:blur"),
            ("遮盖", "editmode:redact"),
            ("撤销", "undo"),
            ("重做", "redo"),
            ("滚动截图", "tool:scroll"),
            ("识别文字", "picture:ocr"),
            ("识别二维码和条形码", "picture:barcode"),
            ("翻译全文", "imageocr"),
            ("原图翻译", "picture:overlay"),
            ("AI 看图", "picture:vision"),
            ("贴图", "pin-image"),
            ("保存图片", "picture:quick"),
            ("复制图片", "picture:copy"),
            ("原图", "picture:source"),
            ("译图", "picture:translated"),
            ("显示文字层", "picture:layer"),
        ];
        let more = self
            .preferences
            .toolbar
            .get("more")
            .map(Vec::as_slice)
            .unwrap_or_default();
        let order = self
            .preferences
            .toolbar
            .get("toolbar")
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut tools = actions
            .into_iter()
            .filter(|(name, _)| !more.iter().any(|s| s == name))
            .collect::<Vec<_>>();
        tools.sort_by_key(|(name, _)| order.iter().position(|s| s == name).unwrap_or(usize::MAX));
        let tool = |(name, key): (&str, &str), cx: &mut Context<Self>| {
            let label = match name {
                "识别二维码和条形码" => "条码",
                "显示文字层" => "文字层",
                "数字标注" => "序号",
                "复制图片" => "复制",
                "保存图片" => "另存为",
                _ => name,
            };
            b(
                key,
                label,
                key.strip_prefix("editmode:") == Some(&self.editor.mode),
                cx,
            )
            .h(px(menu_height(self.preferences.scale)))
            .flex_none()
        };
        col()
            .size_full()
            .p_4()
            .bg(rgb(t.page))
            .text_color(rgb(t.ink))
            .child(
                menu_row()
                    .child(b("section:", "返回翻译", false, cx))
                    .when(!more.is_empty(), |d| {
                        d.child(b("more-tools", "更多", self.show_more, cx))
                    })
                    .when(self.busy, |d| d.child(b("cancel", "取消", true, cx))),
            )
            .child(
                menu_row()
                    .id("edit-tools")
                    .max_h(three_rows(self.preferences.scale))
                    .overflow_y_scroll()
                    .children(tools.into_iter().map(|item| tool(item, cx)))
                    .when(self.show_more, |d| {
                        d.children(
                            more.iter()
                                .filter_map(|name| actions.iter().find(|a| a.0 == name).copied())
                                .map(|item| tool(item, cx)),
                        )
                    }),
            )
            .when(self.editor.mode == "text", |d| {
                d.child(Input::new(&self.annotation))
            })
            .child(image)
            .when(!self.layer.is_empty(), |d| {
                d.child(
                    div()
                        .id("text-layer")
                        .max_h(px(120.))
                        .overflow_y_scroll()
                        .p_2()
                        .bg(rgb(t.card))
                        .child(self.layer.clone()),
                )
            })
            .child(div().text_sm().child(self.tr(&self.status)))
            .into_any_element()
    }
}
