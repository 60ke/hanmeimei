use super::*;

pub(super) fn present_capture(w: &Window, _cx: &App, _popup: bool) {
    w.activate_window();
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .any(|d| d.eq_ignore_ascii_case("KDE"))
    {
        w.spawn(_cx, async move |cx| {
            Timer::after(std::time::Duration::from_millis(200)).await;
            if let Ok(false) = cx.update(|w, _| w.is_window_active()) {
                std::thread::spawn(move || {
                    if let Err(e) = backend::restore_capture(_popup) {
                        eprintln!("KWin capture activation: {e:#}");
                    }
                });
            }
        })
        .detach();
    }
}

struct Screenshot {
    desktop: Entity<Desktop>,
    main: AnyWindowHandle,
    edit: Entity<InputState>,
    editing: bool,
    pinned: bool,
    engines: bool,
}

fn area(screen: Bounds<Pixels>, cursor: Option<(f32, f32)>, length: usize) -> Bounds<Pixels> {
    let width = px(560.).min(screen.size.width - px(24.));
    let height = px(298. + (length / 48).min(6) as f32 * 44.).min(screen.size.height - px(32.));
    let mut bounds = Bounds::centered_at(screen.center(), size(width, height));
    if let Some((x, y)) = cursor {
        bounds.origin.x =
            (px(x) - width / 2.).clamp(screen.left() + px(8.), screen.right() - width - px(8.));
        let top = if px(y + 16.) + height > screen.bottom() {
            px(y - 16.) - height
        } else {
            px(y + 16.)
        };
        bounds.origin.y = top.clamp(screen.top() + px(8.), screen.bottom() - height - px(8.));
    }
    bounds
}
impl Desktop {
    pub(super) fn show_capture(
        &mut self,
        w: &mut Window,
        c: &mut Context<Self>,
        cursor: Option<(f32, f32)>,
        pinned: bool,
        existing: Option<Bounds<Pixels>>,
    ) {
        if let Some(old) = self.popup.take() {
            let _ = old.update(c, |_, w, _| w.remove_window());
        }
        let desktop = c.entity();
        let main = w.window_handle();
        let screen = cursor
            .and_then(|(x, y)| {
                c.displays()
                    .into_iter()
                    .find(|d| d.bounds().contains(&point(px(x), px(y))))
            })
            .or_else(|| w.display(c));
        let Some(screen) = screen else {
            w.activate_window();
            return;
        };
        let text = self.original.clone();
        let bounds =
            existing.unwrap_or_else(|| area(screen.bounds(), cursor, text.chars().count()));
        let options = WindowOptions {
            titlebar: None,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(350.), px(255.))),
            app_id: Some("hanmeimei-gpui".into()),
            kind: if pinned {
                WindowKind::Floating
            } else {
                WindowKind::Normal
            },
            ..Default::default()
        };
        let owner = c.weak_entity();
        c.defer(move |c| {
            match c.open_window(options, move |win, c| {
                win.set_window_title("韩梅梅 · 截图翻译");
                let view = c.new(|c| {
                    c.observe(&desktop, |_, _, c| c.notify()).detach();
                    let edit =
                        c.new(|c| InputState::new(win, c).multi_line(true).default_value(text));
                    Screenshot {
                        desktop,
                        main,
                        edit,
                        editing: false,
                        pinned,
                        engines: false,
                    }
                });
                c.new(|c| Root::new(view, win, c))
            }) {
                Ok(handle) => {
                    let _ = owner.update(c, |s, c| {
                        s.popup = Some(handle);
                        c.notify()
                    });
                    if existing.is_none() {
                        let _ = handle.update(c, |_, w, cx| {
                            w.on_next_frame(|w, cx| present_capture(w, cx, true));
                            cx.notify();
                        });
                    }
                }
                Err(_) => {
                    let _ = main.update(c, |_, w, _| w.activate_window());
                }
            }
        });
    }
}
impl Screenshot {
    fn act(&mut self, key: &str, w: &mut Window, c: &mut Context<Self>) {
        let text = self.edit.read(c).value().to_string();
        match key {
            "close" | "open" | "expand-main" => {
                self.desktop.update(c, |s, c| {
                    s.popup = None;
                    s.compact = false;
                    c.notify()
                });
                if key != "close" {
                    let _ = self.main.update(c, |_, w, _| w.activate_window());
                }
                w.remove_window();
                return;
            }
            "pin" if self.editing => return,
            "pin" => {
                let bounds = w.bounds();
                let pinned = !self.pinned;
                let desktop = self.desktop.clone();
                let main = self.main;
                c.defer(move |c| {
                    let _ = main.update(c, |_, w, c| {
                        desktop.update(c, |s, c| s.show_capture(w, c, None, pinned, Some(bounds)))
                    });
                });
            }
            "menu" => self.engines = !self.engines,
            "edit" if !self.editing => {
                self.editing = true;
                self.edit.update(c, |i, c| i.focus(w, c));
            }
            _ => {
                if self.desktop.read(c).busy
                    && (key.starts_with("engine:") || key == "edit" || key == "retry")
                {
                    return;
                }
                if key == "edit" && text.trim().is_empty() {
                    return;
                }
                self.engines = false;
                let desktop = self.desktop.clone();
                let _ = self.main.update(c, |_, win, c| {
                    desktop.update(c, |s, c| {
                        if key == "edit" || key == "retry" || key.starts_with("engine:") {
                            if key.starts_with("engine:") {
                                s.click(key, win, c);
                            }
                            if key == "edit" {
                                s.input.update(c, |i, c| i.set_value(text.clone(), win, c));
                            }
                            s.translate("screenshot-translation", c);
                            c.notify();
                        } else {
                            s.click(key, win, c);
                        }
                    })
                });
                if key == "edit" {
                    self.editing = false
                }
            }
        }
        c.notify()
    }
}
impl Render for Screenshot {
    fn render(&mut self, _: &mut Window, c: &mut Context<Self>) -> impl IntoElement {
        let s = self.desktop.read(c);
        let t = &s.themes[s.active];
        let ink = t.ink;
        let accent = t.accent;
        let line = t.line;
        let card = t.card;
        let active = t.active;
        let input = s.original.clone();
        let result = s.result.clone();
        let status = s.status.clone();
        let src = if s.source == "auto" {
            if input
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
            {
                "中文"
            } else if input.is_ascii() {
                "英语"
            } else {
                "自动检测"
            }
        } else {
            s.lang(&s.source)
        }
        .to_string();
        let dst = if s.target == "auto" {
            if src == "中文" {
                "英语"
            } else {
                "简体中文"
            }
        } else {
            s.lang(&s.target)
        }
        .to_string();
        let engine = ENGINES
            .iter()
            .find(|(id, _)| *id == s.engine)
            .unwrap_or(&ENGINES[0])
            .1;
        let failed = !s.busy && result.is_empty();
        let src_font = s.preferences.read_font(false);
        let dst_font = s.preferences.read_font(true);
        let src_size = s.preferences.read_size(false);
        let dst_size = s.preferences.read_size(true);
        let btn =
            |key: &'static str, icon: &'static str, label: &'static str, c: &mut Context<Self>| {
                row()
                    .id(key)
                    .text_sm()
                    .cursor_pointer()
                    .rounded_md()
                    .px_1()
                    .h_7()
                    .hover(move |d| d.bg(rgb(line)))
                    .when(!icon.is_empty(), |d| {
                        d.child(glyph(
                            icon,
                            if key == "pin" && self.pinned {
                                accent
                            } else {
                                ink
                            },
                        ))
                    })
                    .when(!label.is_empty(), |d| d.child(label))
                    .on_click(c.listener(move |s, _, w, c| s.act(key, w, c)))
            };
        col()
            .size_full()
            .font_family(ui_font())
            .text_size(px(14.))
            .gap_0()
            .bg(rgb(card))
            .text_color(rgb(ink))
            .border_1()
            .border_color(rgb(line))
            .child(
                row()
                    .px_3()
                    .h_10()
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(line))
                    .child(glyph("shot", ink))
                    .child(
                        div()
                            .flex_1()
                            .child("截图翻译")
                            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move()),
                    )
                    .child(btn("pin", "pin", "", c))
                    .child(btn("open", "open", "", c))
                    .child(btn("close", "close", "", c)),
            )
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .gap_1()
                    .px_4()
                    .py_2()
                    .child(
                        row()
                            .child(src)
                            .child(btn(
                                "edit",
                                if self.editing { "" } else { "edit" },
                                if self.editing { "重新翻译" } else { "" },
                                c,
                            ))
                            .child(div().flex_1())
                            .child(btn("speak:in", "speak", "", c))
                            .child(btn("copy:in", "copy", "", c)),
                    )
                    .child(if self.editing {
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(
                                Input::new(&self.edit)
                                    .h_full()
                                    .text_size(px(src_size))
                                    .font_family(src_font),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .id("source")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .text_size(px(src_size))
                            .font_family(src_font)
                            .child(input)
                            .into_any_element()
                    }),
            )
            .child(
                col()
                    .bg(rgb(active))
                    .gap_1()
                    .flex_1()
                    .min_h_0()
                    .px_4()
                    .py_2()
                    .child(
                        row()
                            .child(dst)
                            .child(div().flex_1())
                            .when(failed, |d| d.child(btn("retry", "", "重试", c)))
                            .child(btn("speak:out", "speak", "", c))
                            .child(btn("copy:out", "copy", "", c)),
                    )
                    .child(
                        div()
                            .id("translation")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .text_size(px(dst_size))
                            .font_family(dst_font)
                            .child(if result.is_empty() { status } else { result }),
                    ),
            )
            .when(self.engines, |d| {
                d.child(
                    menu_row()
                        .px_3()
                        .py_2()
                        .children(ENGINES.map(|(key, name)| {
                            row()
                                .id(key)
                                .p_1()
                                .cursor_pointer()
                                .hover(move |e| e.bg(rgb(line)))
                                .child(name)
                                .on_click(c.listener(move |s, _, w, c| {
                                    s.act(&format!("engine:{key}"), w, c)
                                }))
                        })),
                )
            })
            .child(
                row()
                    .justify_between()
                    .px_3()
                    .h_10()
                    .flex_none()
                    .child(btn("menu", "", engine, c).child("⌄"))
                    .child(btn("expand-main", "", "在主窗口打开 →", c).text_color(rgb(accent))),
            )
    }
}
#[core::prelude::v1::test]
fn stays_visible() {
    let screen = Bounds::new(point(px(-800.), px(0.)), size(px(800.), px(600.)));
    for pos in [(-799., 0.), (-10., 595.)] {
        let b = area(screen, Some(pos), 500);
        assert!(
            b.left() >= screen.left()
                && b.right() <= screen.right()
                && b.top() >= screen.top()
                && b.bottom() <= screen.bottom()
        );
    }
}
