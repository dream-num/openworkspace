//! What survives an HTML paste, as in modules/chat/client/rich-clipboard.ts. No browser, resources or mention ids.

use super::{Look, Looks};
use crate::{
    format::COLORS,
    stickers,
    text::{LIMIT, Mark, is_space, units},
};
use html5ever::{Attribute, namespace_url, ns, parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

/// The page's clipboard limit, before building a tree.
pub(crate) const MAX_HTML: usize = 2_000_000;

#[derive(Default)]
struct Imported {
    emoji: HashSet<String>,
    links: Vec<(usize, String)>,
    paragraphs: Vec<(std::ops::Range<usize>, Option<Look>)>,
}

impl Imported {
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
            for (end, _) in &mut self.links {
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
        let mixed = cells
            && plain.contains('\t')
            && plain
                .lines()
                .any(|line| !line.is_empty() && !line.contains('\t'))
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
        imported.complete(&mut out, plain);
        // Preserve marks outside a table when both clipboard representations agree.
        if mixed && units(plain) <= LIMIT {
            if out.text.trim_end_matches('\n') != plain.trim_end_matches('\n') {
                return Some(Self::of(plain, Look::default()));
            }
            let end = plain.trim_end_matches('\n').len();
            out.text.truncate(end);
            out.looks.truncate(end);
            return Some(out);
        }
        let emoji = imported.emoji;
        let end = out.text.trim_end_matches(is_space).len();
        out.text.truncate(end);
        out.looks.truncate(end);
        if end == 0 || units(&out.text) > LIMIT {
            return None;
        }
        // A skipped control or SVG can contain visible words. Link addresses and
        // list markers may add text, so check the selection in order, not by size.
        let mut visible = out.text.chars();
        for letter in plain.chars().filter(|c| !is_space(*c)) {
            visible.find(|c| *c == letter)?;
        }
        // Match the page. An explicit link is useful, but a list of destinations
        // longer than all the visible text makes a site selection hard to read.
        let links = imported.links;
        let extra: usize = links.iter().map(|(_, url)| units(url) + 1).sum();
        let length = units(&out.text);
        if length + extra <= LIMIT && (links.len() == 1 || extra <= length) {
            for (at, url) in links.into_iter().rev() {
                let end = at.min(out.text.len());
                out.replace(end..end, &format!(" {url}"), Look::default());
            }
        }
        static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)https?://").unwrap());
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
            let block = heading(tag)
                || matches!(
                    tag,
                    "div" | "p" | "pre" | "blockquote" | "ul" | "ol" | "li" | "tr"
                );
            if block && !(parent == "li" && tag == "p" && first) {
                self.newline();
            }
            match tag {
                "br" => self.append("\n", plain),
                "img" => {
                    let alt = attr("alt").unwrap_or_default();
                    // Flags and keycaps are emoji sequences without a pictographic base.
                    static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
                        Regex::new(r"\p{Extended_Pictographic}|\p{Regional_Indicator}{2}|[0-9#*]\u{fe0f}?\u{20e3}").unwrap()
                    });
                    if alt.len() <= LIMIT * 3 && (stickers::is_one(alt) || EMOJI.is_match(alt)) {
                        imported.emoji.insert(alt.to_owned());
                        self.append(alt, inherited);
                    }
                }
                "blockquote" if !first_is_paragraph(child) => self.append("> ", plain),
                "p" if parent == "blockquote" => self.append("> ", plain),
                "li" if parent == "ol" => {
                    number += 1;
                    self.append(&format!("{number}. "), plain);
                }
                "li" => self.append("- ", plain),
                "td" | "th" if !first => self.append("\t", plain),
                _ => {}
            }
            first = false;
            let look = style.look(tag, &attrs, inherited);
            let space = style.get("white-space");
            let keep = preserve || space.starts_with("pre") || space == "break-spaces";
            let start = self.text.len();
            self.children(child, tag, look, keep, depth + 1, imported)?;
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
                && !self.text[start..].trim().is_empty()
                && self.text[start..].trim() != url
            {
                imported.links.push((self.text.len(), url.to_owned()));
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
