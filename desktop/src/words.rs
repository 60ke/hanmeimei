use super::*;
use std::collections::HashSet;
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Entry {
    pub word: String,
    us: String,
    uk: String,
    pub meaning: String,
    phrases: Vec<(String, String)>,
}
#[derive(Default)]
pub(super) struct Words {
    pub entry: Entry,
    pub list: bool,
    pub expanded: bool,
    pub click: usize,
    pub page: usize,
    items: Vec<String>,
}
fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '-' || c == '\''
}
fn tokens(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c| !is_letter(c))
        .map(|v| v.trim_matches(['-', '\'']))
        .filter(|v| !v.is_empty() && v.len() <= 60)
}
fn single_word(selection: &str) -> Option<String> {
    let text = selection.trim().replace('’', "'");
    let word = text.trim_matches(['-', '\'']);
    (!word.is_empty() && word.len() <= 60 && word.chars().all(is_letter))
        .then(|| word.to_ascii_lowercase())
}
fn unique(s: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let normalized = s.replace('’', "'");
    tokens(&normalized)
        .map(str::to_ascii_lowercase)
        .filter(|w| seen.insert(w.clone()))
        .collect()
}
impl Words {
    pub(super) fn rebuild(&mut self, text: &str) {
        self.items = unique(text);
        self.page = 0;
        if !self.items.contains(&self.entry.word) {
            self.entry = Default::default();
        }
    }
}
impl Desktop {
    pub(super) fn lookup(&mut self, word: String) {
        self.words.entry = Entry {
            word: word.to_ascii_lowercase(),
            ..Default::default()
        };
        self.words.list = false;
        send(json!({"action":"lookup","text":word}));
    }
    pub(super) fn editor_selection(&mut self, count: usize, w: &mut Window, c: &mut Context<Self>) {
        self.words.click += 1;
        let ticket = self.words.click;
        if count >= 3 {
            w.dispatch_action(Box::new(gpui_component::input::SelectAll), c);
            return;
        }
        let selected = self.input.update(c, |input, c| {
            let range = input.selected_text_range(false, w, c)?.range;
            if range.is_empty() || range.len() > 64 {
                return None;
            }
            single_word(&input.text_for_range(range, &mut None, w, c)?)
        });
        let Some(word) = selected else { return };
        // Give a third click time to cancel lookup without moving the editor.
        c.spawn(async move |weak, c| {
            let delay = if count == 2 { 400 } else { 100 };
            c.background_executor()
                .timer(std::time::Duration::from_millis(delay))
                .await;
            let _ = weak.update(c, |s, c| {
                if s.section.is_empty() && s.words.click == ticket {
                    s.words.expanded = true;
                    s.lookup(word);
                    c.notify();
                }
            });
        })
        .detach();
    }
    pub(super) fn word_panel(&self, c: &mut Context<Self>) -> Div {
        let t = &self.themes[self.active];
        let e = &self.words.entry;
        let list = self.words.list || e.word.is_empty();
        let more = |k: &'static str,
                    img: &'static str,
                    tip: &'static str,
                    c: &mut Context<Self>| {
            let color = if matches!(k, "us" | "uk") {
                t.accent
            } else {
                t.ink
            };
            row()
                .id(k)
                .size_7()
                .justify_center()
                .cursor_pointer()
                .rounded_md()
                .hover(|d| d.bg(rgb(t.active)))
                .child(glyph(img, color))
                .tooltip(move |w, c| gpui_component::tooltip::Tooltip::new(tip).build(w, c))
                .on_click(c.listener(move |s, _, _, c| {
                    let e = &s.words.entry;
                    match k {
                        "us" | "uk" => send(json!({"action":"pronounce","text":e.word,"value":k})),
                        "star" if !e.word.is_empty() => {
                            let meaning = if e.meaning.is_empty() {
                                format!("{}  {}", e.us, e.uk)
                            } else {
                                e.meaning.clone()
                            };
                            send(json!({"action":"save","text":e.word,"result":meaning}));
                        }
                        "fold" => {
                            s.words.expanded = false;
                            s.words.click += 1;
                        }
                        _ => s.words.list = !s.words.list,
                    }
                    c.notify()
                }))
        };
        let header = row()
            .gap_1()
            .child(glyph("book", t.ink))
            .child(if list { "单词列表" } else { "单词" })
            .child(div().flex_1())
            .when(!e.word.is_empty(), |d| {
                d.child(more(
                    "view",
                    if list { "back" } else { "list" },
                    if list { "返回单词" } else { "单词列表" },
                    c,
                ))
            })
            .child(more("fold", "collapse", "收起", c));
        let mut body = col()
            .id(SharedString::from(format!(
                "words-{}-{}",
                if list { "list" } else { &e.word },
                self.words.page
            )))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap_2();
        if list {
            let words = &self.words.items;
            let page = self.words.page.min(words.len().saturating_sub(1) / 40);
            body = body.child(div().text_sm().opacity(0.72).child(if words.is_empty() {
                "双击原文中的英文单词查词".to_string()
            } else {
                format!("共 {} 词 · 点击查看释义", words.len())
            }));
            for (i, word) in words
                .iter()
                .enumerate()
                .skip(page * 40)
                .take(41)
                .map(|(i, w)| (i, w.clone()))
            {
                if i == page * 40 + 40 {
                    body = body.child(self.button("nextwords", "下一页", false, c));
                    break;
                }
                body = body.child(
                    row()
                        .id(("word", i))
                        .flex_none()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(t.active)))
                        .child(word.clone())
                        .on_click(c.listener(move |s, _, _, c| {
                            s.lookup(word.clone());
                            c.notify()
                        })),
                )
            }
            if page > 0 {
                body = body.child(self.button("prevwords", "上一页", false, c))
            }
        } else {
            body = body.child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_size(px(23.))
                            .font_weight(FontWeight::BOLD)
                            .child(e.word.clone()),
                    )
                    .child(more("star", "save", "加入生词本", c)),
            );
            for (name, k, ipa) in [("美", "us", &e.us), ("英", "uk", &e.uk)] {
                body = body.child(
                    row()
                        .gap_2()
                        .child(
                            div()
                                .rounded_md()
                                .bg(rgb(t.line))
                                .text_sm()
                                .px_2()
                                .child(name),
                        )
                        .child(div().flex_1().min_w_0().text_size(px(15.)).child(
                            if ipa.is_empty() {
                                "—".into()
                            } else {
                                ipa.clone()
                            },
                        ))
                        .child(more(
                            k,
                            "speak",
                            if k == "us" {
                                "美式发音"
                            } else {
                                "英式发音"
                            },
                            c,
                        )),
                );
            }
            body = body.child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(t.line))
                    .child(e.meaning.clone()),
            );
            if e.meaning.is_empty() {
                body = body
                    .child(self.button("wordtranslate", "翻译这个词", true, c))
                    .child(
                        div()
                            .text_size(px(13.))
                            .opacity(0.7)
                            .child("可在设置的「词典与生词本」安装离线词典。"),
                    );
            }
            if !e.phrases.is_empty() {
                body = body.child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(rgb(t.line))
                        .opacity(0.72)
                        .child("相关搭配"),
                );
                for (phrase, meaning) in &e.phrases {
                    body = body.child(
                        col()
                            .flex_none()
                            .gap_1()
                            .child(phrase.clone())
                            .child(div().opacity(0.75).text_sm().child(meaning.clone())),
                    )
                }
            }
        }
        col()
            .bg(rgb(t.card))
            .border_1()
            .border_color(rgb(t.line))
            .rounded(px(t.radius))
            .p_3()
            .size_full()
            .child(header.border_b_1().border_color(rgb(t.line)).pb_2())
            .child(body)
    }
}
#[core::prelude::v1::test]
fn selection_and_words() {
    assert!(!Words::default().expanded);
    assert_eq!(single_word(" Future ").as_deref(), Some("future"));
    assert_eq!(single_word("we’re").as_deref(), Some("we're"));
    for s in ["", "未来", "a sentence", "---"] {
        assert!(single_word(s).is_none());
    }
    assert_eq!(
        unique("The cat, THE cat’s tail. 中文"),
        vec!["the", "cat", "cat's", "tail"]
    );
}
