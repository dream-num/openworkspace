//! Markdown as it is read: headings, lists, tables, code that can be copied, and links to places of the workspace. The
//! text may be anyone's, so no picture is fetched for it and a link goes only where `open_link` lets it go.

mod diagram;
mod math;
mod pages;
mod segments;
mod syntax;

pub use diagram::Diagram;
pub use pages::{AttachmentPart, Document, RANGE_LENGTH};
pub(crate) use syntax::install;

use crate::{
    look::Paints,
    open_link,
    parts::{Named, icon_button},
    workspace::Words,
};
use gpui::{
    App, ClipboardItem, ElementId, ImageSource, Overflow, Resource, SharedString, StyleRefinement,
    div, prelude::*,
};
use gpui_component::text::{MarkdownExtensions, TextView, TextViewStyle};
use std::borrow::Cow;

/// What ends an address where Chinese or Japanese is written, as `SENTENCE_ENDS` in `platform/core` has it: their stops,
/// commas, brackets and quotes. No space follows them.
fn ends_sentence(letter: char) -> bool {
    matches!(
        letter,
        '\u{3001}'
            | '\u{3002}'
            | '\u{ff0c}'
            | '\u{ff1b}'
            | '\u{ff1a}'
            | '\u{ff01}'
            | '\u{ff1f}'
            | '\u{ff08}'
            | '\u{ff09}'
            | '\u{300a}'
            ..='\u{3011}' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}' | '\u{2026}'
    )
}

/// Markdown takes everything up to the next space into a bare address. One that such a letter ends goes between `<` and
/// `>`, as `answer-code.ts` writes it on the page. Code stays as it is.
fn apart(text: &str) -> Cow<'_, str> {
    if !text.contains("://") || !text.contains(ends_sentence) {
        return text.into();
    }
    let mut fence: Option<&str> = None;
    let lines = text.split_inclusive('\n').map(|line| {
        let start = line.trim_start_matches(' ');
        let indent = line.len() - start.len();
        let mark = start.len() - start.trim_start_matches(['`', '~']).len();
        let mark = (indent < 4 && mark >= 3).then(|| &start[..mark]);
        match (fence, mark) {
            (None, Some(mark)) => fence = Some(mark),
            (Some(open), Some(mark)) if mark.starts_with(open) && start.trim_end() == mark => {
                fence = None;
            }
            (None, None) if indent < 4 => return addresses(line),
            _ => {}
        }
        Cow::Borrowed(line)
    });
    let lines: Vec<_> = lines.collect();
    match lines.iter().any(|line| matches!(line, Cow::Owned(_))) {
        true => lines.concat().into(),
        false => text.into(),
    }
}

fn addresses(line: &str) -> Cow<'_, str> {
    let mut said = String::new();
    let (mut from, mut at) = (0, 0);
    while at < line.len() {
        let rest = &line[at..];
        let ticks = rest.len() - rest.trim_start_matches('`').len();
        if ticks > 0 {
            let inside = &rest[ticks..];
            let after = inside
                .find('`')
                .map_or(inside, |end| inside[end..].trim_start_matches('`'));
            at = line.len() - after.len();
            continue;
        }
        let scheme = ["https://", "http://"].into_iter().find(|scheme| {
            let begins = rest.as_bytes().get(..scheme.len());
            begins.is_some_and(|begins| begins.eq_ignore_ascii_case(scheme.as_bytes()))
        });
        let Some(scheme) = scheme else {
            at += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let end = rest.find(|letter: char| {
            letter.is_whitespace() || "<>\"'`*".contains(letter) || ends_sentence(letter)
        });
        let link = &rest[..end.unwrap_or(rest.len())];
        let before = line[..at].trim_end();
        // One that stands in Markdown's own writing has its end already.
        let is_bare = !before.ends_with("](") && !line[..at].ends_with(['[', '<']);
        let ended = rest[link.len()..]
            .trim_start_matches('*')
            .starts_with(ends_sentence);
        if is_bare && ended && link.len() > scheme.len() {
            said += &line[from..at];
            said += &format!("<{link}>");
            from = at + link.len();
        }
        at += link.len();
    }
    if from == 0 {
        return line.into();
    }
    said += &line[from..];
    said.into()
}

/// Text as a block of code, in a fence no line of it can end.
pub fn fenced(text: &str, language: &str) -> String {
    let longest = text
        .split(|letter| letter != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{text}\n{fence}")
}

/// Normalize prices and addresses before a reader parses the source.
pub fn prepared(text: impl Into<SharedString>) -> SharedString {
    let text: SharedString = text.into();
    let text = if text.contains('$') {
        math::prices(&text).into()
    } else {
        text
    };
    match apart(&text) {
        Cow::Owned(text) => text.into(),
        Cow::Borrowed(_) => text,
    }
}

fn extensions() -> MarkdownExtensions {
    MarkdownExtensions::default()
        .plugin(math::Math { block: false })
        .plugin(math::Math { block: true })
        .plugin(diagram::Mermaid)
}

fn image(_: &gpui::SharedUri) -> ImageSource {
    ImageSource::Resource(Resource::Embedded("symbols/image.svg".into()))
}

/// Show prepared source with heading spacing only Base exposes.
pub fn styled(
    id: impl Into<ElementId>,
    text: SharedString,
    style: gpui_base::TextViewStyle,
) -> gpui_base::TextView {
    gpui_base::TextView::markdown(id, text)
        .selectable(true)
        .markdown_extensions(extensions())
        .style(style)
        .image_source(image)
        .on_link_click(|link, _, window, cx| open_link(link, window, cx))
}

/// `id` tells the text from others on the screen, and stays while the text grows.
pub fn markdown(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> TextView {
    let paint = cx.paint();
    let head = StyleRefinement::default().text_color(paint.on_surface_variant);
    let mut table = StyleRefinement::default();
    table.overflow.x = Some(Overflow::Scroll);
    // The points and numbers of a list are as dark as its words.
    let marks = StyleRefinement::default().text_color(paint.on_surface);
    TextView::markdown(id, prepared(text))
        .selectable(true)
        .markdown_extensions(extensions())
        .list_style(marks)
        .style(TextViewStyle::default().table(table).table_head(head))
        .image_source(image)
        .on_link_click(|link, _, window, cx| open_link(link, window, cx))
        .code_block_actions(|block, _, cx| {
            let code = block.code();
            div()
                .relative()
                .child(
                    icon_button("copy-code", "content_copy", cx.text("ui.copyCode")).on_click(
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
                        },
                    ),
                )
                .named("copy-code")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_address_ends_where_a_sentence_of_chinese_does() {
        let link = "https://example.com/pull/3";
        for end in ["\u{ff0c}", "\u{3002}", "\u{300b}", "\u{ff09}", "\u{2026}"] {
            let text = |link: &str| format!("\u{89c1} {link}{end}\u{5df2}\u{5b8c}\u{6210}");
            assert_eq!(apart(&text(link)), text(&format!("<{link}>")));
        }
        assert_eq!(
            apart(&format!("**{link}**\u{ff0c}ok {link}\u{3002}")),
            format!("**<{link}>**\u{ff0c}ok <{link}>\u{3002}")
        );
        // Letters of the language stay in it, and what Markdown or code has is left alone.
        for same in [
            "https://example.com/\u{65b0}\u{95fb} \u{3002}".to_owned(),
            format!("[\u{3002}]({link}) \u{3002}"),
            format!("<{link}>\u{3002}"),
            format!("`{link}\u{3002}`"),
            format!("```\n{link}\u{3002}\n```"),
            format!("    {link}\u{3002}"),
            format!("{link}. \u{3002}"),
            "https://\u{3002}".to_owned(),
        ] {
            assert_eq!(apart(&same), same);
        }
    }
}
