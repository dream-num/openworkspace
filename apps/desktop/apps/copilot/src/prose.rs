//! The words of an answer as the page sets them (`cp-text`, `cp-code` and `CopyText` in `modules/copilot/client`): its
//! tables, quotes and code have the looks of the conversation, and not those of a note.

use crate::math::{Math, prices};
use gpui::{
    AnyElement, App, ClipboardItem, HighlightStyle, IntoElement, ParentElement, RenderOnce,
    SharedString, StyleRefinement, Styled, Task, Window, div, px,
};
use gpui_component::text::{TextView, TextViewStyle};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    markdown::markdown,
    parts::{Worded, bare, column, glyph, row, small_button},
};
use std::{rc::Rc, time::Duration};

pub fn prose(id: impl Into<SharedString>, text: impl Into<SharedString>, cx: &App) -> TextView {
    let paint = cx.paint();
    let plain = StyleRefinement::default;
    let mut table = plain().rounded(px(12.)).border_color(paint.outline_variant);
    table.overflow.x = Some(gpui::Overflow::Scroll);
    let head = plain()
        .bg(paint.surface_container_low)
        .text_color(paint.on_surface)
        .font_weight(MEDIUM);
    // Lines stand between the rows alone.
    let cell = plain()
        .px(px(12.))
        .py(px(8.))
        .line_height(px(20.))
        .border_color(gpui::transparent_black());
    let inline = HighlightStyle {
        background_color: Some(paint.surface_container),
        ..Default::default()
    };
    let style = TextViewStyle::default()
        .heading_font_size(|level, _| px(if level == 1 { 18. } else { 16. }))
        .inline_code(inline)
        .table(table)
        .table_head(head)
        .table_cell(cell);
    let quote = plain()
        .px(px(14.))
        .py(px(10.))
        .border_s(px(3.))
        .border_color(paint.primary)
        .rounded(px(12.))
        .rounded_s(px(4.))
        .bg(paint.surface_container_low)
        .text_color(paint.on_surface);
    let text: SharedString = text.into();
    let text = match text.contains('$') {
        true => prices(&text).into(),
        false => text,
    };
    markdown(id.into(), text, cx)
        .style(style)
        .blockquote_style(quote)
        .plugin(Math { block: false })
        .plugin(Math { block: true })
}

/// The languages whose name is not how a block calls them.
fn language(name: &str) -> Option<&'static str> {
    Some(match name.to_lowercase().as_str() {
        "ts" | "typescript" => "TypeScript",
        "js" | "javascript" => "JavaScript",
        "json" => "JSON",
        "html" => "HTML",
        "xml" => "XML",
        "yaml" | "yml" => "YAML",
        "css" => "CSS",
        "tsx" => "TSX",
        "jsx" => "JSX",
        "sql" => "SQL",
        "python" | "py" => "Python",
        "go" => "Go",
        "java" => "Java",
        "rust" => "Rust",
        "cpp" => "C++",
        "csharp" => "C#",
        "bash" => "Bash",
        "shell" => "Shell",
        _ => return None,
    })
}

/// A block of code under its name. It can be taken along once it is whole.
pub fn code(id: &str, name: &str, source: &str, whole: bool, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let label = match language(name) {
        Some(known) => known.into(),
        None if name.is_empty() => cx.text("copilot.answer.code"),
        None => SharedString::from(name.to_owned()),
    };
    let text = source.to_owned();
    let copy = whole.then(|| {
        let id = format!("{id}-copy");
        Copy::new(id, "copy-code", "copilot.answer.copyCode", move |_| {
            text.clone()
        })
    });
    let head = row()
        .justify_between()
        .gap(px(8.))
        .min_h(px(28.))
        .py(px(6.))
        .ps(px(16.))
        .pe(px(8.))
        .border_b_1()
        .border_color(paint.outline_variant)
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(MEDIUM)
        .text_color(paint.on_surface_variant)
        .child(div().min_w_0().truncate().says(label))
        .children(copy);
    let bare = StyleRefinement::default()
        .px(px(16.))
        .pt(px(14.))
        .pb(px(16.))
        .border_0()
        .bg(gpui::transparent_black())
        .text_size(px(13.))
        .line_height(px(22.));
    // The mark around the text is longer than any in it.
    let longest = source.split(|letter| letter != '`').map(str::len).max();
    let mark = "`".repeat(longest.unwrap_or(0).max(2) + 1);
    let text = format!("{mark}{name}\n{source}\n{mark}");
    let text = markdown(SharedString::from(format!("{id}-code")), text, cx)
        .style(TextViewStyle::default().code_block(bare))
        .code_block_actions(|_, _, _| gpui::Empty);
    column()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .rounded(px(16.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container_low)
        .child(head)
        .child(text)
        .into_any_element()
}

type Text = Rc<dyn Fn(&App) -> String>;

/// Takes a text along, and says so for two seconds.
#[derive(IntoElement)]
pub struct Copy {
    id: SharedString,
    name: &'static str,
    words: &'static str,
    text: Text,
}
impl Copy {
    pub fn new(
        id: impl Into<SharedString>,
        name: &'static str,
        words: &'static str,
        text: impl Fn(&App) -> String + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name,
            words,
            text: Rc::new(text),
        }
    }
}

impl RenderOnce for Copy {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let copied = window.use_keyed_state(self.id, cx, |_, _| None::<Task<()>>);
        let (icon, words) = match copied.read(cx) {
            Some(_) => ("check", "copilot.answer.copied"),
            None => ("content_copy", self.words),
        };
        let text = self.text;
        let copy = small_button(self.name)
            .icon(glyph(icon))
            .worded(cx.text(words))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text(cx)));
                copied.update(cx, |copied, cx| {
                    *copied = Some(cx.spawn(async move |this, cx| {
                        let wait = Duration::from_secs(2);
                        cx.background_executor().timer(wait).await;
                        _ = this.update(cx, |copied, cx| {
                            *copied = None;
                            cx.notify();
                        });
                    }));
                    cx.notify();
                });
            });
        div()
            .relative()
            .flex_none()
            .child(bare(copy, cx).named(self.name))
    }
}
