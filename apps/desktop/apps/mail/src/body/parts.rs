//! Cuts a layout into the parts a reader of blocks takes over, and those that stay the HTML they are.

use super::{Body, Text, name, whole};
use crate::body::Block;
use html5ever::{
    parse_document,
    serialize::{SerializeOpts, TraversalScope, serialize},
    tendril::TendrilSink,
};
use markup5ever_rcdom::{Handle, NodeData, RcDom, SerializableHandle};

/// How far it looks for parts within parts. What lies deeper stays whole.
const DEEPEST: usize = 24;

#[derive(Debug, PartialEq)]
pub enum Part {
    Taken(Body),
    Kept(String),
}

/// The parts of a document in their order, and its sheets of styles, which each of them was read with.
pub fn parts(html: &str, takes: impl Fn(&Body) -> bool) -> (String, Vec<Part>) {
    let page = parse_document(RcDom::default(), Default::default()).one(html);
    let mut styles = vec![];
    let mut waiting = vec![page.document.clone()];
    while let Some(node) = waiting.pop() {
        if name(&node) == Some("style") {
            let sheet = written(&node);
            if !styles.contains(&sheet) {
                styles.push(sheet);
            }
        }
        waiting.extend(node.children.borrow().iter().rev().cloned());
    }
    let mut cutter = Cutter {
        styles: styles.concat(),
        takes: &takes,
        parts: vec![],
    };
    let units = units(&page.document);
    cutter.cut(&units, &Around::default(), 0);
    (cutter.styles, cutter.parts)
}

/// Elements that stand in one line with what is beside them: together they are one unit. All others are one each.
const IN_LINE: [&str; 30] = [
    "a", "abbr", "b", "bdi", "bdo", "big", "br", "cite", "code", "del", "dfn", "em", "font", "i",
    "img", "ins", "kbd", "mark", "q", "s", "samp", "small", "span", "strike", "strong", "sub",
    "sup", "tt", "u", "wbr",
];
/// Elements that only hold others, where their styles do no more than text can.
const HOLDS: [&str; 7] = [
    "div", "section", "article", "main", "center", "header", "footer",
];

struct Unit {
    nodes: Vec<Handle>,
    html: String,
}

fn units(node: &Handle) -> Vec<Unit> {
    let mut out: Vec<Unit> = vec![];
    let mut in_line = false;
    for child in node.children.borrow().iter() {
        let tag = match &child.data {
            NodeData::Text { .. } => "",
            NodeData::Element { .. } => name(child).unwrap_or_default(),
            _ => continue,
        };
        match tag {
            // They hold nothing of their own.
            "html" | "body" => {
                out.extend(units(child));
                in_line = false;
                continue;
            }
            "head" | "style" => continue,
            _ => {}
        }
        let joins = tag.is_empty() || IN_LINE.contains(&tag);
        let html = written(child);
        match out.last_mut().filter(|_| joins && in_line) {
            Some(unit) => {
                unit.nodes.push(child.clone());
                unit.html.push_str(&html);
            }
            None => out.push(Unit {
                nodes: vec![child.clone()],
                html,
            }),
        }
        in_line = joins;
    }
    out
}

/// The elements a part stands in, as far as they say how it looks.
#[derive(Clone, Default)]
struct Around {
    opens: String,
    closes: String,
}
impl Around {
    fn holds(&self, html: &str) -> String {
        format!("{}{html}{}", self.opens, self.closes)
    }
    fn within(&self, node: &Handle) -> Self {
        let NodeData::Element { name, attrs, .. } = &node.data else {
            return self.clone();
        };
        let (name, attrs) = (&*name.local, attrs.borrow());
        // One that says nothing would only be one more each time the mail is kept.
        if attrs.is_empty() && name != "center" {
            return self.clone();
        }
        let said = attrs.iter().map(|one| {
            let value = one.value.replace('&', "&amp;").replace('"', "&quot;");
            format!(" {}=\"{value}\"", one.name.local)
        });
        Self {
            opens: format!("{}<{name}{}>", self.opens, said.collect::<String>()),
            closes: format!("</{name}>{}", self.closes),
        }
    }
}

struct Cutter<'a> {
    styles: String,
    takes: &'a dyn Fn(&Body) -> bool,
    parts: Vec<Part>,
}

impl Cutter<'_> {
    fn read(&self, html: &str) -> Option<Body> {
        let body = whole(&format!("{}{html}", self.styles)).ok()?;
        (self.takes)(&body).then_some(body)
    }

    /// Takes as much at once as it can, and else each half for itself.
    fn cut(&mut self, units: &[Unit], around: &Around, depth: usize) {
        let html: String = units.iter().map(|unit| unit.html.as_str()).collect();
        if html.trim().is_empty() {
            return;
        }
        let html = around.holds(&html);
        if let Some(body) = self.read(&html) {
            return match self.parts.last_mut() {
                _ if body.blocks.is_empty() => {}
                Some(Part::Taken(before)) => before.blocks.extend(body.blocks),
                _ => self.parts.push(Part::Taken(body)),
            };
        }
        if units.len() > 1 {
            let (first, second) = units.split_at(units.len() / 2);
            self.cut(first, around, depth);
            return self.cut(second, around, depth);
        }
        if let [node] = &units[0].nodes[..]
            && depth < DEEPEST
            && name(node).is_some_and(|name| HOLDS.contains(&name))
        {
            let around = around.within(node);
            // Its own look has to be one that each of its parts can have for itself.
            let alone = self.read(&around.holds("x"));
            if alone.is_some_and(|body| matches!(&body.blocks[..], [Block::Text(Text { .. })])) {
                return self.cut(&self::units(node), &around, depth + 1);
            }
        }
        self.parts.push(Part::Kept(html));
    }
}

fn written(node: &Handle) -> String {
    let mut out = vec![];
    let whole = SerializeOpts {
        traversal_scope: TraversalScope::IncludeNode,
        ..Default::default()
    };
    // Written into memory, which takes everything.
    let _ = serialize(&mut out, &SerializableHandle::from(node.clone()), whole);
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(html: &str) -> Vec<String> {
        let takes = |body: &Body| {
            let mut blocks = body.blocks.iter();
            !blocks.any(|block| matches!(block, Block::Table(_)))
        };
        let (styles, parts) = parts(html, takes);
        let parts = parts.into_iter().map(|part| match part {
            Part::Kept(html) => html,
            Part::Taken(body) => {
                let words = body.blocks.iter().map(|block| match block {
                    Block::Text(text) => text.words(),
                    other => format!("{other:?}"),
                });
                words.collect::<Vec<_>>().join("|")
            }
        });
        std::iter::once(styles).chain(parts).collect()
    }

    const TABLE: &str = "<table><tbody><tr><td>1</td><td>2</td></tr></tbody></table>";

    #[test]
    fn a_table_is_cut_out_of_its_text() {
        let html = format!("<p>a</p><p>b</p>{TABLE}c <b>d</b>{TABLE}");
        assert_eq!(cut(&html), ["", "a|b", TABLE, "c d", TABLE]);
        // A line is not broken where only its neighbor stays.
        let html = format!("<b>a</b> b <i>c</i> d{TABLE}");
        assert_eq!(cut(&html), ["", "a b c d", TABLE]);
        assert_eq!(cut("<p>all of it</p>"), ["", "all of it"]);
    }

    #[test]
    fn a_part_keeps_the_look_it_stands_in() {
        let html = format!(
            "<style>p{{color:red}}</style><div><div style=\"color:blue\">a{TABLE}<div>b</div></div></div>"
        );
        let blue = format!("<div style=\"color:blue\">{TABLE}</div>");
        assert_eq!(cut(&html), ["<style>p{color:red}</style>", "a", &blue, "b"]);
        // Once more, it is the same.
        assert_eq!(cut(&blue), ["", &blue]);
        // What gives a ground to all that it holds stays whole.
        let boxed = format!("<div style=\"border:1px solid red;background:blue\">a{TABLE}</div>");
        assert_eq!(cut(&boxed), ["", &boxed]);
    }
}
