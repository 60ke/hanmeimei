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
        col()
            .size_full()
            .p_4()
            .bg(rgb(t.page))
            .text_color(rgb(t.ink))
            .child(
                row()
                    .flex_wrap()
                    .child(b("section:", "返回翻译", false, cx))
                    .child(b("pin-image", "贴图", false, cx))
                    .child(b("copyimage", "复制图片", false, cx))
                    .child(b("panel:file:saveimage", "另存为", false, cx))
                    .child(b("imageocr", "识别并翻译", true, cx)),
            )
            .child(
                row()
                    .flex_wrap()
                    .children(
                        [
                            ("crop", "裁剪"),
                            ("box", "矩形"),
                            ("circle", "椭圆"),
                            ("arrow", "箭头"),
                            ("line", "线条"),
                            ("pen", "画笔"),
                            ("highlight", "高亮"),
                            ("text", "文字"),
                            ("number", "序号"),
                            ("blur", "马赛克"),
                            ("redact", "遮盖"),
                        ]
                        .iter()
                        .map(|(mode, label)| {
                            b(
                                &format!("editmode:{mode}"),
                                label,
                                self.editor.mode == *mode,
                                cx,
                            )
                        }),
                    )
                    .child(b("undo", "撤销", false, cx))
                    .child(b("redo", "重做", false, cx)),
            )
            .when(self.editor.mode == "text", |d| {
                d.child(Input::new(&self.annotation))
            })
            .child(image)
            .child(
                row()
                    .flex_wrap()
                    .child(b("picture:ocr", "提取文字", false, cx))
                    .child(b("picture:barcode", "识别条码", false, cx))
                    .child(b("picture:overlay", "原图翻译", false, cx))
                    .child(b("picture:vision", "AI 看图", false, cx)),
            )
            .child(div().text_sm().child(self.status.clone()))
            .into_any_element()
    }
}
