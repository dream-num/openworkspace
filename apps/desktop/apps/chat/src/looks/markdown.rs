//! Import Markdown into Chat's existing styles. Keep the source between marks (in particular list prefixes,
//! whitespace and named links). A single star is Chat's bold, as on the page.

use super::{Look, Looks, Sent};
use crate::text::Mark;
use markdown::{ParseOptions, mdast::Node, to_mdast};
use std::ops::Range;

impl Looks {
    /// Chat closes a single mark immediately. With a double opener, wait for the second closing
    /// character so that e.g. __word_ does not become italic before Markdown sees __word__.
    pub fn typed(mut self, chosen: Range<usize>) -> (Self, Range<usize>, Sent) {
        if chosen.is_empty()
            && let Some((place, complete)) = self.double_marker(chosen.start)
        {
            if !complete {
                let sent = self.sent();
                return (self, chosen, sent);
            }
            let part = Self::markdown(&self.text[place.clone()]);
            let end = place.start + part.text.len();
            self.put(place, &part);
            return self.settled(&(end..end));
        }
        self.settled(&chosen)
    }

    fn double_marker(&self, end: usize) -> Option<(Range<usize>, bool)> {
        let before = self.text.get(..end)?;
        let (sign, pair) = match before.as_bytes().last()? {
            b'*' => ('*', "**"),
            b'_' => ('_', "__"),
            b'~' => ('~', "~~"),
            _ => return None,
        };
        let complete = before.ends_with(pair);
        let rest = &before[..end - if complete { 2 } else { 1 }];
        let (prefix, body) = rest.rsplit_once(pair)?;
        let start = prefix.len();
        if body.is_empty()
            || body.contains([sign, '\n'])
            || body.trim() != body
            || prefix.ends_with(sign)
            || sign == '_' && prefix.ends_with(char::is_alphanumeric)
            || !self.looks[start..end].iter().all(Look::is_plain)
            || self
                .picks
                .iter()
                .any(|pick| pick.start < end && pick.start + pick.length > start)
        {
            return None;
        }
        Some((start..end, complete))
    }

    pub fn markdown(text: &str) -> Self {
        let plain = || Self::of(text, Look::default());
        // The composer already reads ordinary Chat text, lists, quotes, links and code.
        if !text.contains("**")
            && !text.contains("__")
            && !text.contains("~~")
            && !text
                .lines()
                .any(|line| line.starts_with('#') || line.starts_with("```"))
        {
            return plain();
        }
        let Ok(root) = to_mdast(text, &ParseOptions::gfm()) else {
            return plain();
        };
        let mut out = Self::default();
        let Some(()) = out.markdown_children(&root, text, 0..text.len(), Look::default()) else {
            return plain();
        };
        out
    }

    fn markdown_children(
        &mut self,
        parent: &Node,
        text: &str,
        range: Range<usize>,
        look: Look,
    ) -> Option<()> {
        let mut at = range.start;
        for child in parent.children()? {
            let position = child.position()?;
            let start = position.start.offset;
            let end = position.end.offset;
            self.append(text.get(at..start)?, look);
            let source = text.get(start..end)?;
            match child {
                Node::Heading(_) if !source.starts_with('#') => self.append(source, look),
                Node::Strong(_) | Node::Delete(_) | Node::Heading(_) => {
                    let mark = if matches!(child, Node::Delete(_)) {
                        Mark::Strike
                    } else {
                        Mark::Bold
                    };
                    let children = child.children()?;
                    let from = children.first()?.position()?.start.offset;
                    let to = children.last()?.position()?.end.offset;
                    self.markdown_children(child, text, from..to, look.with(mark))?;
                }
                Node::Code(code)
                    if source.starts_with("```")
                        && source.trim_end().ends_with("\n```")
                        && !code.value.is_empty() =>
                {
                    self.append(&code.value, Look::BLOCK);
                }
                Node::InlineCode(code) => self.append(&code.value, look.with(Mark::Code)),
                Node::List(_) | Node::ListItem(_) | Node::Blockquote(_) | Node::Paragraph(_) => {
                    self.markdown_children(child, text, start..end, look)?;
                }
                // Never execute HTML or turn an image into a fetch. Keep unsupported syntax intact.
                _ => self.append(source, look),
            }
            at = end;
        }
        self.append(text.get(at..range.end)?, look);
        Some(())
    }
}
