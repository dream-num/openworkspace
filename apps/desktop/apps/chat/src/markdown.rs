//! Select the same reader as modules/chat/client/markdown.ts. Chat's single-star
//! bold and unlabelled toolbar code remain Chat, even if the code contains Markdown.

use crate::{
    looks::{Look, Looks},
    text::Mark,
};
use markdown::{ParseOptions, mdast::Node, to_mdast};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

pub fn source(text: &str) -> bool {
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^ {0,3}(?:#{1,6}(?:\s|$)|`{3,}[^`]|`{4}|~{3}|[-*+] +\[[ xX]\]|\+ |>\s*>|\[.+?\]:|(?:[-*_] *){3,}$|=+ *$)").unwrap()
    });
    static TABLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^ {0,3}(?:\|.*\||:?-+:? *\| *:?-+)").unwrap());
    static INLINE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:\*\*|~~|(?:^|[^\p{L}\p{N}])__)\S|!\[.*?\]\(|<https?://|\\[*_`~#]").unwrap()
    });
    static INDENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?: {4}\S| +(?:[-*+]|\d+\.) )").unwrap());

    if text.contains('\t') && text.contains('\n') {
        let columns = text.lines().next().unwrap_or_default().split('\t').count();
        if columns > 1 && text.lines().all(|line| line.split('\t').count() == columns) {
            return false;
        }
    }
    let mut code = false;
    for line in text.lines() {
        if line.trim() == "```" {
            code = !code;
        } else if !code
            && (BLOCK.is_match(line)
                || TABLE.is_match(line)
                || INLINE.is_match(line)
                || INDENT.is_match(line))
        {
            return true;
        }
    }
    // A list or quote inside an unfinished fence must never continue on Enter.
    code
}

/// A table header or the start of a fence is enough to keep Enter in the field.
pub fn continues(text: &str) -> bool {
    static START: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^ {0,3}``` *$|^\s*\|.*\S|\S *\| *\S").unwrap());
    START.is_match(text)
}

/// Chat on the page keeps soft breaks. GPUI joins them, so in the display copy
/// alone give each one the Markdown spelling of a hard break. Only prose text
/// can contain a soft break. In particular, leave fences and inline code alone.
pub fn for_display(text: &str) -> gpui::SharedString {
    let text = ows_ui::markdown::prepared(text.to_owned());
    if !text.contains('\n') {
        return text;
    }
    // Match GPUI's fallback for malformed input (wooorm/markdown-rs#275).
    std::panic::catch_unwind(|| preserve_breaks(&text))
        .ok()
        .flatten()
        .map(Into::into)
        .unwrap_or(text)
}

fn preserve_breaks(text: &str) -> Option<String> {
    let mut options = ParseOptions::gfm();
    options.constructs.math_flow = true;
    options.constructs.math_text = true;
    let root = to_mdast(text, &options).ok()?;
    let mut display = String::new();
    let mut from = 0;
    let mut pending = vec![&root];
    while let Some(node) = pending.pop() {
        match node {
            Node::Text(run) if run.value.contains('\n') => {
                let Some(span) = &run.position else { continue };
                let start = span.start.offset;
                for (index, _) in text.get(start..span.end.offset)?.match_indices('\n') {
                    let at = start + index;
                    let end = if text[..at].ends_with('\r') {
                        at - 1
                    } else {
                        at
                    };
                    display.push_str(text.get(from..end)?);
                    display.push_str("  ");
                    from = end;
                }
            }
            Node::Heading(_) | Node::Table(_) => {}
            _ => {
                if let Some(children) = node.children() {
                    pending.extend(children.iter().rev());
                }
            }
        }
    }
    if from == 0 {
        return None;
    }
    display.push_str(&text[from..]);
    Some(display)
}

/// An opening fence can carry a language. Only the same delimiter on its
/// own can close it, and that delimiter must be at least as long.
pub fn opening_fence(line: &str) -> Option<&str> {
    let body = line.trim_start_matches(' ');
    if line.len() - body.len() > 3 || !(body.starts_with("```") || body.starts_with("~~~")) {
        return None;
    }
    let sign = body.as_bytes()[0] as char;
    let info = body.trim_start_matches(sign);
    if sign == '`' && info.contains('`') {
        return None;
    }
    Some(&body[..body.len() - info.len()])
}

pub fn closes_fence(line: &str, open: &str) -> bool {
    opening_fence(line).is_some_and(|mark| mark.starts_with(open) && line.trim() == mark)
}

/// As in the page's inCodeFence: typing a name in code must not offer a mention.
pub fn in_fence(before: &str) -> bool {
    if !before.contains("```") && !before.contains("~~~") {
        return false;
    }
    let mut fence: Option<&str> = None;
    for line in before.lines() {
        if let Some(open) = fence {
            if closes_fence(line, open) {
                fence = None;
            }
        } else {
            fence = opening_fence(line);
        }
    }
    fence.is_some()
}

/// The selection stays between the delimiters. A second press takes them away.
pub fn toggle(looks: &mut Looks, chosen: Range<usize>, signs: &str) -> Range<usize> {
    let Range { start, end } = chosen;
    let size = signs.len();
    let plain = Look::default();
    if looks.text[..start].ends_with(signs) && looks.text[end..].starts_with(signs) {
        looks.replace(end..end + size, "", plain);
        looks.replace(start - size..start, "", plain);
        start - size..end - size
    } else {
        looks.replace(end..end, signs, plain);
        looks.replace(start..start, signs, plain);
        start + size..end + size
    }
}

pub fn signs(mark: Mark) -> Option<&'static str> {
    match mark {
        Mark::Bold => Some("**"),
        Mark::Italic => Some("_"),
        Mark::Strike => Some("~~"),
        Mark::Code => Some("`"),
        Mark::Underline | Mark::Color(_) => None,
    }
}

#[test]
fn the_bubble_keeps_each_line_around_and_inside_bold_text() {
    use gpui_base::text::editor_host::{BlockNode, parse_markdown};

    for (source, expected) in [
        ("Before\n**Review**\nAfter", "Before\nReview\nAfter"),
        ("**First**\n**Second**", "First\nSecond"),
        ("之前\n**请复核**\n之后", "之前\n请复核\n之后"),
        ("**first\nsecond**", "first\nsecond"),
        (
            "**Budget**\nPlan A $5\nPlan B $10",
            "Budget\nPlan A $5\nPlan B $10",
        ),
    ] {
        let blocks = parse_markdown(&for_display(source), Default::default()).unwrap();
        let [BlockNode::Paragraph(paragraph)] = blocks.as_slice() else {
            panic!("expected one paragraph for {source:?}");
        };
        let shown: String = paragraph.children().iter().map(|run| run.text()).collect();
        assert_eq!(shown, expected);
    }
}

#[test]
fn only_soft_breaks_change_in_the_display_copy() {
    let blocks = "## Review\n\n| A | B |\n| --- | --- |\n| **ok** | 2 |\n\n```ts\none\ntwo\n```";
    assert_eq!(for_display(blocks), blocks);
    let literal = "`one\ntwo`  \n**three**\\\nfour\n\n$$\nx\ny\n$$";
    assert_eq!(for_display(literal), literal);
    assert_eq!(for_display("a\r\n**b**"), "a  \r\n**b**");
}

#[test]
fn a_name_in_fenced_code_is_literal_even_after_a_shorter_fence() {
    assert!(in_fence("````ts\n```\n@Ada"));
    assert!(in_fence("~~~py\n```\n@Ada"));
    assert!(!in_fence("~~~py\npass\n~~~~\n@Ada"));
}
