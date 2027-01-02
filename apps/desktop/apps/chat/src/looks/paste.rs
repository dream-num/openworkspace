//! What survives an HTML paste, as in modules/chat/client/rich-clipboard.ts. No browser, resources or mention ids.

use super::{Look, Looks};
use crate::{
    format::COLORS,
    stickers,
    text::{LIMIT, Mark, is_space, units},
};
use gpui::http_client::Url;
use html5ever::{Attribute, namespace_url, ns, parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

/// The page's clipboard limit, before building a tree.
pub(crate) const MAX_HTML: usize = 2_000_000;

#[derive(Default)]
struct Imported {
    emoji: HashSet<String>,
    literal: String,
    has_labels: bool,
    include_labels: bool,
    tables: usize,
    markers: usize,
    rows: Vec<Vec<String>>,
    merged_cells: bool,
    links: Vec<(usize, String, String)>,
    paragraphs: Vec<(std::ops::Range<usize>, Option<Look>)>,
}

impl Imported {
    // Chrome can put line breaks instead of tabs between cells containing
    // blocks. Recover the boundaries only if both formats describe this grid.
    fn grid(&mut self, text: &str, plain: &str) -> Option<String> {
        if self.tables != 1 || self.merged_cells || plain.is_empty() {
            return None;
        }
        // A selection through the last row may include the next row's empty first cell.
        if self
            .rows
            .last()
            .is_some_and(|row| row.len() == 1 && row[0].is_empty())
        {
            self.rows.pop();
        }
        let (header, body) = self.rows.split_first_mut()?;
        let width = header.len();
        // Some sites add an unlabeled icon column to every body row.
        if width > 1
            && body
                .iter()
                .all(|row| row.len() == width + 1 && row[0].is_empty())
        {
            for row in &mut *body {
                row.remove(0);
            }
        }
        if width < 2 || body.iter().any(|row| row.len() != width) {
            return None;
        }
        let grid = self
            .rows
            .iter()
            .map(|row| row.join("\t"))
            .collect::<Vec<_>>()
            .join("\n");
        let matches = |value: &str| {
            grid.chars()
                .filter(|c| !is_space(*c))
                .eq(value.chars().filter(|c| !is_space(*c)))
        };
        (!grid.trim().is_empty() && units(&grid) <= LIMIT && matches(plain) && matches(text))
            .then_some(grid)
    }

    // Some document selections leave the heading empty or omit the plain suffix after
    // a formatted run. Only fill the gaps if the other paragraphs match the same lines.
    fn complete(&mut self, out: &mut Looks, plain: &str) {
        if !self.paragraphs.iter().any(|(_, style)| style.is_some()) || units(plain) > LIMIT {
            return;
        }
        let mut lines: Vec<_> = plain.split('\n').collect();
        if lines.len() == self.paragraphs.len() + 1 && lines.last() == Some(&"") {
            lines.pop();
        }
        if lines.len() != self.paragraphs.len() {
            return;
        }
        let mut gaps = Vec::new();
        for ((range, style), line) in self.paragraphs.iter().zip(lines) {
            let text = &out.text[range.clone()];
            if text.trim() == line.trim() {
                continue;
            }
            let Some(look) = style else { return };
            let Some(suffix) = line.strip_prefix(text) else {
                return;
            };
            gaps.push((range.end, range.is_empty(), *look, suffix));
        }
        for (at, empty, look, words) in gaps.into_iter().rev() {
            // A list marker already leaves a line break after its empty paragraph.
            let mut part = Looks::of(words, look);
            if empty && !out.text[at..].starts_with('\n') {
                part.newline();
            }
            out.put(at..at, &part);
            for (end, _, _) in &mut self.links {
                if *end > at {
                    *end += part.text.len();
                }
            }
        }
    }
}

impl Looks {
    /// A sheet's plain text keeps empty cells that disappear in HTML. Plain text also wins where the HTML adds nothing.
    pub fn html(html: &str, plain: &str) -> Option<Self> {
        // Bound the number of nodes too, before a deeply nested fragment reaches the tree builder.
        if html.len() > MAX_HTML || html.match_indices('<').nth(4 * LIMIT).is_some() {
            return None;
        }
        // Excel on Windows can put just the rows inside the selected fragment. Parsing those as
        // a standalone document discards the cell boundaries. A cell may itself look like Markdown.
        static CELLS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)<(?:tr|th|td)[\s/>]").unwrap());
        static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<table[\s/>]").unwrap());
        let cells = !plain.is_empty() && CELLS.is_match(html);
        let tabs = |line: &str| line.matches('\t').count();
        let width = plain.lines().next().map_or(0, tabs);
        let mixed = cells
            && plain.contains('\t')
            && plain.lines().any(|line| tabs(line) != width)
            && TABLE.is_match(html);
        if cells && !mixed && (plain.contains('\t') || !TABLE.is_match(html)) {
            return (units(plain) <= LIMIT).then(|| Self::of(plain, Look::default()));
        }
        let document = parse_document(RcDom::default(), Default::default()).one(html);
        let mut out = Self::default();
        let mut imported = Imported::default();
        out.children(
            &document.document,
            "",
            Look::default(),
            false,
            0,
            &mut imported,
        )?;
        // Browsers may copy image descriptions and input hints. Accept them only
        // when the full text including those labels matches the selection.
        if imported.has_labels
            && !plain.is_empty()
            && imported
                .literal
                .chars()
                .filter(|c| !is_space(*c))
                .eq(plain.chars().filter(|c| !is_space(*c)))
        {
            imported = Imported {
                include_labels: true,
                ..Imported::default()
            };
            out = Self::default();
            out.children(
                &document.document,
                "",
                Look::default(),
                false,
                0,
                &mut imported,
            )?;
        }
        if let Some(grid) = imported.grid(&out.text, plain) {
            return Some(Self::of(&grid, Look::default()));
        }
        imported.complete(&mut out, plain);
        // Preserve marks outside a table when both clipboard representations agree.
        if mixed
            && units(plain) <= LIMIT
            && out.text.trim_end_matches('\n') == plain.trim_end_matches('\n')
        {
            let end = plain.trim_end_matches('\n').len();
            out.text.truncate(end);
            out.looks.truncate(end);
            return Some(out);
        }
        let emoji = imported.emoji;
        // Match the page for mixed grids. Dropping trailing spaces or a
        // final blank cell also changes which links fit in the message.
        let end = if imported.tables > 0 && out.text.contains('\t') {
            out.text.trim_end_matches('\n').len()
        } else {
            out.text.trim_end_matches(is_space).len()
        };
        out.text.truncate(end);
        out.looks.truncate(end);
        let length = units(&out.text);
        if end == 0 || length > LIMIT + imported.markers.min(LIMIT) {
            return None;
        }
        // A skipped control or SVG can contain visible words. Link addresses and
        // list markers may add text, so check the selection in order, not by size.
        let mut visible = out.text.chars();
        let matches = plain
            .chars()
            .filter(|c| !is_space(*c))
            .all(|letter| visible.any(|c| c == letter));
        let sent = if imported.links.is_empty() && imported.markers == 0 {
            length
        } else {
            units(&out.sent().text)
        };
        // A long list can exceed the limit just from the generated bullets.
        if !matches || length > LIMIT || (sent > LIMIT && imported.markers > 0 && !cells) {
            return if cells {
                None
            } else {
                out.recover_styles(plain)
            };
        }
        // Use named links for navigation. Keep explicit addresses beside
        // complex labels only when they will not crowd out the selection.
        static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)https?://").unwrap());
        let links = imported.links;
        let multiple = links.len() > 1;
        let extra: usize = links.iter().map(|(_, _, url)| units(url) + 1).sum();
        let mut available = LIMIT.saturating_sub(sent);
        for (at, label, url) in links.into_iter().rev() {
            let start = at - label.len();
            if out.text.get(start..at) != Some(&label) {
                continue;
            }
            // Link tokens cannot wrap. Keep prose editable, reserving one
            // line for short labels (40 full-width characters at 14px).
            let named = multiple
                && units(&label) <= 40
                && !label.contains(['\r', '\n', '[', ']'])
                && !ADDRESS.is_match(&label)
                && !url.contains(['(', ')', '"', '`'])
                && out.looks[start..at].iter().all(Look::is_plain);
            // An adjacent button must not become part of the preceding URL.
            let gap = if at == out.text.len() || out.text[at..].starts_with(is_space) {
                ""
            } else if plain.contains(&format!("{label}\n")) {
                "\n"
            } else {
                " "
            };
            let cost = units(&url) + if named { 4 } else { 1 } + gap.len();
            if cost > available || (!named && multiple && extra > length) {
                continue;
            }
            if named {
                out.replace(
                    start..at,
                    &format!("[{label}]({url}){gap}"),
                    Look::default(),
                );
            } else {
                out.replace(at..at, &format!(" {url}{gap}"), Look::default());
            }
            available -= cost;
        }
        // Count literal text too. A matching emoji in the text can hide an omitted image.
        let rich = plain.is_empty()
            || out.is_styled()
            || ADDRESS.is_match(&out.text)
            || (!emoji.is_empty()
                && units(plain) <= LIMIT
                && emoji.iter().any(|alt| {
                    out.text.matches(alt.as_str()).count() > plain.matches(alt.as_str()).count()
                }));
        if rich {
            Some(out)
        } else if cells && units(plain) <= LIMIT {
            Some(Self::of(plain, Look::default()))
        } else {
            None
        }
    }

    // Chrome can copy image descriptions and control text missing from the
    // fragment. Restore unambiguous inline runs on the complete selection.
    // Never transfer a destination or block across a gap.
    fn recover_styles(&self, plain: &str) -> Option<Self> {
        if plain.is_empty() || units(plain) > LIMIT {
            return None;
        }
        let mut recovered = Self::of(plain, Look::default());
        let mut ends = Vec::new();
        let mut start = 0;
        while start < self.text.len() {
            let look = self.looks[start];
            let mut end = start + 1;
            while end < self.text.len()
                && self.looks[end] == look
                && self.text.as_bytes()[end] != b'\n'
            {
                end += 1;
            }
            let words = self.text[start..end].trim_matches(is_space);
            start = end;
            if look.is_plain() || look.block || words.is_empty() {
                continue;
            }
            let Some(at) = plain.find(words) else {
                continue;
            };
            if at < ends.last().copied().unwrap_or_default()
                || Some(at) != plain.rfind(words)
                || self.text.find(words) != self.text.rfind(words)
            {
                continue;
            }
            let after = at + words.len();
            if plain[..at].ends_with(char::is_alphanumeric)
                || plain[after..].starts_with(char::is_alphanumeric)
            {
                continue;
            }
            recovered.looks[at..after].fill(look);
            ends.push(after);
        }
        // Drop whole runs in batches when delimiters alone would exceed the limit.
        while !ends.is_empty() {
            if units(&recovered.sent().text) <= LIMIT {
                return Some(recovered);
            }
            ends.truncate(ends.len() / 2);
            let end = ends.last().copied().unwrap_or_default();
            recovered.looks[end..].fill(Look::default());
        }
        None
    }

    fn words(&mut self, value: &str, look: Look, preserve: bool) {
        let text = value.replace('\u{a0}', " ");
        if preserve || look.block || !text.contains('\n') {
            self.append(&text, look);
        } else if !text.trim().is_empty() {
            let mut lines = text.split('\n').enumerate().peekable();
            while let Some((index, line)) = lines.next() {
                let line = if index > 0 { line.trim_start() } else { line };
                if lines.peek().is_none() {
                    self.append(line, look);
                } else {
                    self.append(line.trim_end(), look);
                    self.append(" ", look);
                }
            }
        }
    }

    fn newline(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.append("\n", Look::default());
        }
    }

    fn children(
        &mut self,
        node: &Handle,
        parent: &str,
        inherited: Look,
        preserve: bool,
        depth: usize,
        imported: &mut Imported,
    ) -> Option<()> {
        let mut number = 0;
        let mut first = true;
        let parent_start = self.text.len();
        for child in node.children.borrow().iter() {
            // At most three UTF-8 bytes per UTF-16 unit. Check the exact length after trimming the final break.
            if depth > 64 || self.text.len() > LIMIT * 3 {
                return None;
            }
            if let NodeData::Text { contents } = &child.data {
                let value = contents.borrow();
                if value.len() > LIMIT * 3 {
                    return None;
                }
                if !imported.include_labels {
                    imported.literal.push_str(&value);
                }
                self.words(&value, inherited, preserve);
                continue;
            }
            let NodeData::Element { name, attrs, .. } = &child.data else {
                continue;
            };
            let tag = name.local.as_ref();
            let attrs = attrs.borrow();
            let attr = |key| attribute(&attrs, key);
            if name.ns != ns!(html)
                || matches!(
                    tag,
                    "head"
                        | "title"
                        | "script"
                        | "style"
                        | "noscript"
                        | "iframe"
                        | "object"
                        | "template"
                        | "xml"
                )
                || attr("hidden").is_some()
            {
                continue;
            }
            let style = Style(attr("style").unwrap_or_default().to_ascii_lowercase());
            if style.get("display") == "none" || style.get("visibility") == "hidden" {
                continue;
            }
            let plain = Look::default();
            // Inline tags laid out as blocks can separate a label from its value.
            // As in the page, a replacement label is inline even when the
            // original picture or form control occupied its own box.
            let container = !matches!(
                tag,
                "img" | "br" | "input" | "textarea" | "select" | "option" | "optgroup" | "datalist"
            );
            let displayed_block = container && style.get("display") == "block";
            let block = heading(tag)
                || displayed_block
                || matches!(
                    tag,
                    "div" | "p" | "pre" | "blockquote" | "ul" | "ol" | "li" | "tr"
                );
            let first_item_block = parent == "li"
                && (tag == "p" || displayed_block)
                && self.text[parent_start..].trim_matches(is_space).is_empty();
            if block && !first_item_block {
                self.newline();
            }
            match tag {
                "table" => imported.tables += 1,
                "tr" => imported.rows.push(Vec::new()),
                "br" => self.append("\n", plain),
                // Only the plain selection can supply form values and selected options.
                "select" | "option" | "optgroup" | "datalist" => continue,
                "textarea" if !child.children.borrow().is_empty() => continue,
                // Chrome may include a visible hint. Never read a field's value.
                "input" | "textarea" => {
                    if attr("type").is_some_and(|kind| {
                        kind.eq_ignore_ascii_case("hidden") || kind.eq_ignore_ascii_case("password")
                    }) {
                        continue;
                    }
                    let hint = attr("placeholder").unwrap_or_default();
                    if imported.include_labels {
                        self.append(hint, plain);
                    } else if !hint.trim().is_empty() {
                        imported.literal.push_str(hint);
                        imported.has_labels = true;
                    }
                    continue;
                }
                "img" => {
                    let alt = attr("alt").unwrap_or_default();
                    if !imported.include_labels {
                        imported.literal.push_str(alt);
                    }
                    // Flags and keycaps are emoji sequences without a pictographic base.
                    static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
                        Regex::new(concat!(
                            r"^(?:\p{Regional_Indicator}{2}|[0-9#*]\u{fe0f}?\u{20e3}|",
                            r"\p{Extended_Pictographic}(?:\u{fe0f}|\p{Emoji_Modifier}|",
                            r"\u{200d}\p{Extended_Pictographic}|[\u{e0020}-\u{e007f}])*)\z"
                        ))
                        .unwrap()
                    });
                    if alt.len() <= LIMIT * 3
                        && (stickers::is_one(alt) || EMOJI.is_match(alt.trim()))
                    {
                        imported.emoji.insert(alt.to_owned());
                        self.append(alt, inherited);
                    } else if imported.include_labels {
                        self.append(alt, inherited);
                    } else if !alt.trim().is_empty() {
                        imported.has_labels = true;
                    }
                }
                "blockquote" if !first_is_paragraph(child) => self.append("> ", plain),
                "p" if parent == "blockquote" => self.append("> ", plain),
                "li" => {
                    let before = self.text.len();
                    if parent == "ol" {
                        number += 1;
                        self.append(&format!("{number}. "), plain);
                    } else {
                        self.append("- ", plain);
                    }
                    imported.markers += self.text.len() - before;
                }
                "td" | "th" if !first => self.append("\t", plain),
                _ => {}
            }
            first = false;
            let look = style.look(tag, &attrs, inherited);
            let space = style.get("white-space");
            let keep = preserve || space.starts_with("pre") || space == "break-spaces";
            let start = self.text.len();
            self.children(child, tag, look, keep, depth + 1, imported)?;
            if matches!(tag, "td" | "th")
                && let Some(row) = imported.rows.last_mut()
            {
                imported.merged_cells |= ["colspan", "rowspan"]
                    .iter()
                    .any(|key| attr(key).is_some_and(|size| size != "1"));
                row.push(
                    self.text[start..]
                        .split(is_space)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            if tag == "p" {
                let missing = attr("role") == Some("heading")
                    && attr("aria-level").is_some()
                    && child.children.borrow().is_empty();
                let normal = (self.text.len() > start || child.children.borrow().is_empty())
                    && attr("class")
                        .unwrap_or_default()
                        .split_whitespace()
                        .any(|class| class == "UniverNormal");
                let style = if missing {
                    Some(plain.with(Mark::Bold))
                } else {
                    normal.then_some(plain)
                };
                imported.paragraphs.push((start..self.text.len(), style));
            }
            if tag == "a"
                && let Some(url) = attr("href")
                && url.len() <= LIMIT * 3
                && web_address(url)
            {
                let label = self.text[start..].trim_matches(is_space);
                if !label.is_empty() && label != url {
                    let end = self.text.trim_end_matches(is_space).len();
                    imported.links.push((end, label.to_owned(), url.to_owned()));
                }
            }
            if block {
                self.newline();
            }
        }
        Some(())
    }
}

fn first_is_paragraph(node: &Handle) -> bool {
    node.children
        .borrow()
        .iter()
        .find_map(|child| match &child.data {
            NodeData::Element { name, .. } => Some(name.local.as_ref() == "p"),
            _ => None,
        })
        .unwrap_or(false)
}

fn web_address(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        && !rest.is_empty()
        && !rest.contains(is_space)
        && !rest.contains(['<', '>'])
        && Url::parse(url)
            .is_ok_and(|address| address.username().is_empty() && address.password().is_none())
}

fn heading(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn attribute<'a>(attrs: &'a [Attribute], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|a| a.name.local.as_ref() == key)
        .map(|a| a.value.as_ref())
}

/// Only inline declarations that have a Chat equivalent. Never apply the source's stylesheet.
struct Style(String);

impl Style {
    fn get(&self, key: &str) -> &str {
        self.0
            .split(';')
            .rev()
            .filter_map(|rule| rule.split_once(':'))
            .find(|(name, _)| name.trim() == key)
            .map_or("", |(_, value)| {
                value.trim().trim_end_matches("!important").trim_end()
            })
    }

    fn look(&self, tag: &str, attrs: &[Attribute], mut look: Look) -> Look {
        let classes = attribute(attrs, "class").unwrap_or_default();
        if tag == "pre" || tag == "code" && classes.split_whitespace().any(|c| c == "ch-code-block")
        {
            return Look::BLOCK;
        }
        if tag == "code" {
            return look.with(Mark::Code);
        }
        if look.is_code() {
            return look;
        }
        let weight = self.get("font-weight");
        let decoration = |name: &str| {
            self.get("text-decoration").contains(name)
                || self.get("text-decoration-line").contains(name)
        };
        let color = attribute(attrs, "data-chat-color");
        let color = COLORS.iter().find(|(name, _)| Some(*name) == color);
        let bold = heading(tag)
            || (tag == "p" && attribute(attrs, "role") == Some("heading"))
            || matches!(tag, "b" | "strong" | "th")
            || weight == "bold"
            || weight.parse::<u16>().is_ok_and(|n| n >= 600);
        let marks = [
            bold.then_some(Mark::Bold),
            color.map(|(_, color)| Mark::Color(*color)),
            (tag == "u" || decoration("underline")).then_some(Mark::Underline),
            (matches!(tag, "i" | "em") || self.get("font-style") == "italic")
                .then_some(Mark::Italic),
            (matches!(tag, "s" | "strike" | "del") || decoration("line-through"))
                .then_some(Mark::Strike),
        ];
        for mark in marks.into_iter().flatten() {
            if !look.has(mark) {
                look = look.with(mark);
            }
        }
        look
    }
}
