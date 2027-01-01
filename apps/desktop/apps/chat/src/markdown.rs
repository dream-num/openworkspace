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
    let text = table_source(&text)
        .map(|(copy, _)| copy.into())
        .unwrap_or(text);
    let text = if needs_bold_check(&text)
        && let Some((copy, _)) = parse(&text).and_then(|root| bold_copy(&text, &root))
    {
        copy.into()
    } else {
        text
    };
    if !text.contains('\n') {
        return text;
    }
    preserve_breaks(&text).map(Into::into).unwrap_or(text)
}

pub(crate) fn parse(text: &str) -> Option<Node> {
    // Match GPUI's fallback for malformed input (wooorm/markdown-rs#275).
    std::panic::catch_unwind(|| {
        let mut options = ParseOptions::gfm();
        options.constructs.math_flow = true;
        options.constructs.math_text = true;
        to_mdast(text, &options).ok()
    })
    .ok()?
}

// As in chatBold on the page, only consider delimiters in prose and strong
// nodes. CommonMark can pair the middle two stars in "use**C++**and**C#**here".
const JOINER: char = '\u{2060}';

fn needs_bold_check(text: &str) -> bool {
    static EDGE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[\p{L}\p{N}\p{M}]\*\*[\p{P}\p{S}]|[\p{P}\p{S}]\*\*[\p{L}\p{N}\p{M}]").unwrap()
    });
    text.contains("**") && EDGE.is_match(text)
}

fn bold_copy(text: &str, root: &Node) -> Option<(String, Vec<usize>)> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}\p{M}]").unwrap());
    static SYMBOL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{P}\p{S}]").unwrap());
    let word = |c: char| WORD.is_match(c.encode_utf8(&mut [0; 4]));
    let symbol = |c: char| SYMBOL.is_match(c.encode_utf8(&mut [0; 4]));
    // Only contiguous prose can share a pair. In particular an autolink's
    // visible text doubles as its destination and must never be rewritten.
    let mut prose = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let span = node.position()?;
        let (start, end) = (span.start.offset, span.end.offset);
        match node {
            Node::Link(_) if !text[start..].starts_with('[') => continue,
            Node::Text(_) => prose.push(start..end),
            Node::Strong(_) if text[start..].starts_with("**") => {
                prose.extend([start..start + 2, end - 2..end]);
            }
            _ => {}
        }
        if let Some(children) = node.children() {
            pending.extend(children);
        }
    }
    prose.sort_unstable_by_key(|span| span.start);
    let mut copy = String::new();
    let mut added = Vec::new();
    let mut from = 0;
    let mut insert = |at| {
        copy.push_str(&text[from..at]);
        added.push(copy.len());
        copy.push(JOINER);
        from = at;
    };
    for run in prose.chunk_by(|a, b| a.end == b.start) {
        let start = run.first()?.start;
        let mut opening = None;
        for (i, _) in text.get(start..run.last()?.end)?.match_indices("**") {
            let at = start + i;
            let previous = opening.take();
            if text[..at].ends_with(['\\', '*']) || text[at + 2..].starts_with('*') {
                continue;
            }
            let Some(left) = previous else {
                opening = Some(at);
                continue;
            };
            let inner = &text[left + 2..at];
            if inner.is_empty() || inner.trim() != inner || inner.contains(['*', '\r', '\n']) {
                opening = Some(at);
                continue;
            }
            if text[..left].ends_with(word) && inner.starts_with(symbol) {
                insert(left + 2);
            }
            if inner.ends_with(symbol) && text[at + 2..].starts_with(word) {
                insert(at);
            }
        }
    }
    if added.is_empty() {
        return None;
    }
    copy.push_str(&text[from..]);
    Some((copy, added))
}

// Keep the field selection, table edits and mentions in the original bytes.
pub(crate) fn parse_draft(text: &str) -> Option<Node> {
    let root = parse(text)?;
    if !needs_bold_check(text) {
        return Some(root);
    }
    let Some((copy, added)) = bold_copy(text, &root) else {
        return Some(root);
    };
    let mut parsed = parse(&copy)?;
    let mut pending = vec![&mut parsed];
    while let Some(node) = pending.pop() {
        if let Some(span) = node.position_mut() {
            for point in [&mut span.start, &mut span.end] {
                point.offset -= added.partition_point(|at| *at < point.offset) * JOINER.len_utf8();
            }
        }
        if let Some(children) = node.children_mut() {
            pending.extend(children);
        }
    }
    Some(parsed)
}

// markdown-rs gives leading formatting marks precedence over a pipe table.
// Hide just the first marker of a possible row to locate the cells at their
// original byte offsets. Never change the source sent or shown in the field.
fn table_probe(text: &str) -> Option<String> {
    static ROW: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^ {0,3}(\*\*|~~|_|`)[^\s`~|][^\n|]*\|").unwrap());
    let mut probe = None;
    for row in ROW.captures_iter(text) {
        let at = row.get(1)?.start();
        let copy = probe.get_or_insert_with(|| text.to_owned());
        copy.replace_range(at..at + 1, "x");
    }
    probe
}

/// Positions of the added pipes let the editor map the parsed copy back to the draft.
pub(crate) fn table_source(text: &str) -> Option<(String, Vec<usize>)> {
    let probe = table_probe(text)?;
    let root = parse(&probe)?;
    let mut result = String::new();
    let mut added = Vec::new();
    let mut from = 0;
    for block in root.children()? {
        let Node::Table(table) = block else { continue };
        for row in &table.children {
            let at = row.position()?.start.offset;
            if probe.as_bytes().get(at) != text.as_bytes().get(at) {
                result.push_str(text.get(from..at)?);
                added.push(result.len());
                result.push('|');
                from = at;
            }
        }
    }
    if result.is_empty() {
        return None;
    }
    result.push_str(&text[from..]);
    Some((result, added))
}

fn preserve_breaks(text: &str) -> Option<String> {
    let root = parse(text)?;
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

/// Use the inline content of each cell. The pipes, alignment row and
/// surrounding spaces must stay outside the marks.
fn selected_cells(text: &str, chosen: &Range<usize>) -> Option<Vec<Range<usize>>> {
    if chosen.is_empty() || !text.contains('|') {
        return None;
    }
    let probe = table_probe(text);
    let root = parse(probe.as_deref().unwrap_or(text))?;
    let selected = &text[chosen.clone()];
    let chosen = chosen.end - selected.trim_start().len()..chosen.start + selected.trim_end().len();
    for block in root.children()? {
        let Node::Table(table) = block else { continue };
        let span = block.position()?;
        if chosen.start < span.start.offset || chosen.end > span.end.offset {
            continue;
        }
        let mut cells = Vec::new();
        for row in &table.children {
            for cell in row.children()? {
                let content = cell.children()?;
                let (Some(first), Some(last)) = (content.first(), content.last()) else {
                    continue;
                };
                let start = chosen.start.max(first.position()?.start.offset);
                let end = chosen.end.min(last.position()?.end.offset);
                if start < end {
                    let selected = text.get(start..end)?;
                    let from = end - selected.trim_start().len();
                    let to = start + selected.trim_end().len();
                    if from < to {
                        cells.push(from..to);
                    }
                }
            }
        }
        return Some(cells);
    }
    None
}

/// When cells share a selection, the closing marks of the first cell
/// and the opening marks of the last one lie inside the selection.
fn enclosed(text: &str, span: &Range<usize>, signs: &str) -> Option<Range<usize>> {
    let start = if text[..span.start].ends_with(signs) {
        span.start
    } else if text[span.clone()].starts_with(signs) {
        span.start + signs.len()
    } else {
        return None;
    };
    let end = if text[span.end..].starts_with(signs) {
        span.end
    } else if text[span.clone()].ends_with(signs) {
        span.end - signs.len()
    } else {
        return None;
    };
    (start <= end).then_some(start..end)
}

/// The selection stays between the delimiters. A second press takes them away.
pub fn toggle(looks: &mut Looks, chosen: Range<usize>, signs: &str) -> Range<usize> {
    let cells = selected_cells(&looks.text, &chosen);
    let spans: Vec<_> = match cells {
        Some(cells) => cells
            .into_iter()
            .map(|span| match enclosed(&looks.text, &span, signs) {
                Some(inner) => (inner, true),
                None => (span, false),
            })
            .collect(),
        None => {
            let marked = looks.text[..chosen.start].ends_with(signs)
                && looks.text[chosen.end..].starts_with(signs);
            vec![(chosen.clone(), marked)]
        }
    };
    let remove = spans.iter().all(|(_, marked)| *marked);
    let plain = Look::default();
    let original = looks.text.len();
    let size = signs.len();
    let mut result = chosen;
    for (index, (span, marked)) in spans.into_iter().enumerate() {
        let mut start = span.start + looks.text.len() - original;
        let mut end = span.end + looks.text.len() - original;
        if remove {
            looks.replace(end..end + size, "", plain);
            looks.replace(start - size..start, "", plain);
            start -= size;
            end -= size;
        } else if !marked {
            looks.replace(end..end, signs, plain);
            looks.replace(start..start, signs, plain);
            start += size;
            end += size;
        }
        if index == 0 {
            result.start = start;
        }
        result.end = end;
    }
    result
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
fn punctuation_bold_keeps_code_and_destinations_literal() {
    use gpui_base::text::editor_host::{BlockNode, parse_markdown};
    let source = "a**C++**b**#1**c**「重要！」**d";
    let blocks = parse_markdown(&for_display(source), Default::default()).unwrap();
    let [BlockNode::Paragraph(paragraph)] = blocks.as_slice() else {
        panic!()
    };
    let shown: String = paragraph.children().iter().map(|run| run.text()).collect();
    assert_eq!(shown.replace(JOINER, ""), "aC++b#1c「重要！」d");
    for literal in [
        "`a**C++**b`",
        "```\na**C++**b\n```",
        "[x](https://example.org/a**C++**b)",
        r"a\**C++**b",
        "***OK!***",
    ] {
        assert_eq!(for_display(literal), literal);
    }
}

#[test]
fn literal_markers_do_not_consume_bold_or_change_autolinks() {
    let url = "https://example.org/a**C++**b";
    for link in [url.to_string(), format!("<{url}>")] {
        assert_eq!(for_display(&link).as_ref(), link);
        let mixed = format!("{link} `**` use**C++**here");
        assert_eq!(
            for_display(&mixed).as_ref(),
            format!("{link} `**` use**C++{JOINER}**here")
        );
    }
    let label = format!("`**` [use**C++**here]({url})");
    assert_eq!(
        for_display(&label).as_ref(),
        format!("`**` [use**C++{JOINER}**here]({url})")
    );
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
fn bold_first_cells_keep_rows_in_a_table_without_outer_pipes() {
    use gpui_base::text::editor_host::{BlockNode, parse_markdown};
    let source = "Stage | Status\n:-- | --:\n**QA** | **Open**\n**UI** | **Ready**";
    let display = for_display(source);
    let blocks = parse_markdown(&display, Default::default()).unwrap();
    assert!(matches!(blocks.as_slice(), [BlockNode::Table(_)]));
    let header = "**Stage** | **Status**\n:-- | --:\nQA | Open";
    let blocks = parse_markdown(&for_display(header), Default::default()).unwrap();
    assert!(matches!(blocks.as_slice(), [BlockNode::Table(_)]));
    let separator = "| A | B |\n| --- | --- |\n***\nNext paragraph";
    assert_eq!(for_display(separator), separator);
    let code = format!("```text\n{source}\n```");
    assert_eq!(for_display(&code), code);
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
