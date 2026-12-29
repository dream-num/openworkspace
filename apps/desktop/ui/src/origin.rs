//! Which answer of the assistant a draft began as, and what became of it: whether it went out as it was, or how it was
//! changed first. Both texts are compared here and stay here; the workspace learns the kind of change alone
//! (`classifyDelivery` in `platform/core/src/learning.ts`).
//!
//! Whoever puts an answer into an empty draft notes it by the draft's name, as [`crate::drafts`] has it. The field takes
//! it: to forget it once the draft is empty or is something else, or to say what was sent.

use crate::Calls;
use gpui::{App, Context, Global};
use ows_api::models::{LearningCaptureRecord, LearningCaptureRecordInput};
use std::{collections::HashMap, ops::Range};

/// The answer a draft began as.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    /// The run of the assistant that gave it.
    run: String,
    text: String,
}

/// It is not kept beyond this run of the client: a draft of yesterday says nothing about an answer.
#[derive(Default)]
struct Noted(HashMap<String, Origin>);
impl Global for Noted {}

/// Says that a draft is what a run of the assistant answered, and nothing else.
pub fn note(draft: String, run: &str, text: &str, cx: &mut App) {
    let origin = Origin {
        run: run.to_owned(),
        text: text.to_owned(),
    };
    cx.default_global::<Noted>().0.insert(draft, origin);
}
/// What a draft began as, which is forgotten with this.
pub fn take(draft: &str, cx: &mut App) -> Option<Origin> {
    cx.default_global::<Noted>().0.remove(draft)
}

impl Origin {
    /// Tells the workspace what became of the answer, once the message was delivered. `sender` is the name the person
    /// signs with: only that is known to be a signature.
    pub fn sent<V: 'static>(self, text: &str, sender: Option<&str>, cx: &mut Context<V>) {
        if text.trim().is_empty() {
            return;
        }
        let change = Change::between(&self.text, text, sender);
        let what = match change.name() {
            Some(name) => format!("draft_sent:{name}"),
            None => "draft_sent".to_owned(),
        };
        let outcome = match change {
            Change::None => "accepted",
            _ => "edited",
        };
        let input = LearningCaptureRecordInput {
            kind: "ai_outcome".into(),
            audience: Some("private".into()),
            app: "chat".into(),
            source_resource_type: Some("copilot.run".into()),
            source_resource_id: Some(self.run),
            object_types: Some(vec![what]),
            outcome: outcome.into(),
            ..Default::default()
        };
        cx.usable("models.learning.capture.record", |_, usable, cx| {
            if usable {
                cx.call::<LearningCaptureRecord>(input, |_, _, _| {});
            }
        });
    }
}

/// How a message differs from the answer it began as. A rewrite nobody can tell the kind of is `Other`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    None,
    Format,
    Signature,
    Business,
    Other,
}

impl Change {
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Format => Some("format"),
            Self::Signature => Some("signature"),
            Self::Business => Some("business"),
            Self::None | Self::Other => None,
        }
    }

    fn between(before: &str, sent: &str, sender: Option<&str>) -> Self {
        if before == sent {
            return Self::None;
        }
        let was = laid_out(before);
        if was == laid_out(sent) {
            return Self::Format;
        }
        // A signature may stand beside a correction: what is compared is the message without it.
        let now = laid_out(unsigned(sent, sender));
        if was.is_empty() {
            return Self::Other;
        }
        if was == now {
            return Self::Signature;
        }
        let (old, new) = (numbers(&was), numbers(&now));
        let same_around = !old.is_empty() && around(&was, &old) == around(&now, &new);
        // 1,500 and 1.500 may be one amount in two countries.
        let digits = |text: &str, at: &Range<usize>| text[at.clone()].replace(['.', ','], "");
        let mut pairs = old.iter().zip(&new);
        match same_around && pairs.any(|(a, b)| digits(&was, a) != digits(&now, b)) {
            true => Self::Business,
            false => Self::Other,
        }
    }
}

fn laid_out(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A message without the last line where that is the sender's own name.
fn unsigned<'a>(text: &'a str, sender: Option<&str>) -> &'a str {
    let name = sender.unwrap_or_default().trim();
    if name.contains(['\r', '\n']) || !name.contains(char::is_alphabetic) {
        return text;
    }
    let message = text.trim_end();
    let Some(line) = message.rfind('\n').filter(|at| *at > 0) else {
        return text;
    };
    let last = message[line + 1..].trim();
    let dashes = ["--", "-", "\u{2013}", "\u{2014}"];
    let dash = dashes.iter().find_map(|dash| last.strip_prefix(dash));
    if last != name && dash.is_none_or(|last| last.trim_start() != name) {
        return text;
    }
    let body = &message[..line];
    // The line that sets a signature apart in mail.
    let apart = body.rsplit_once('\n');
    let apart = apart.filter(|(_, line)| line.trim_end() == "--");
    apart.map_or(body, |(body, _)| body).trim_end()
}

/// Where the numbers of a text stand, each with its sign and its separators.
fn numbers(text: &str) -> Vec<Range<usize>> {
    let is_digit = |at: usize| text[at..].starts_with(|sign: char| sign.is_ascii_digit());
    let digits = |from: usize| {
        let end = text[from..].find(|sign: char| !sign.is_ascii_digit());
        end.map_or(text.len(), |end| from + end)
    };
    let (mut found, mut at) = (vec![], 0);
    while let Some(sign) = text[at..].chars().next() {
        let next = at + sign.len_utf8();
        let first = match sign {
            '-' | '+' | '\u{2212}' => next,
            _ => at,
        };
        if !is_digit(first) {
            at = next;
            continue;
        }
        let mut end = digits(first);
        while text[end..].starts_with(['.', ',']) && is_digit(end + 1) {
            end = digits(end + 1);
        }
        found.push(at..end);
        at = end;
    }
    found
}
/// What stands before, between and after them.
fn around<'a>(text: &'a str, numbers: &[Range<usize>]) -> Vec<&'a str> {
    let mut parts = Vec::with_capacity(numbers.len() + 1);
    let mut from = 0;
    for number in numbers {
        parts.push(&text[from..number.start]);
        from = number.end;
    }
    parts.push(&text[from..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::Change::{self, Business, Format, None, Other, Signature};

    /// The cases of the server's own test (`modules/copilot/server/asset-value.test.ts`).
    #[test]
    fn layout_signature_and_amounts_are_told_apart() {
        let draft = "Return 6 units at 14:30.";
        let of = |sent: &str, sender| Change::between(draft, sent, sender);
        let with = |tail: &str| format!("{draft}{tail}");
        let ada = Some("Ada");
        assert_eq!(of(draft, Option::None), None);
        assert_eq!(of("Return 6 units\n at 14:30.", Option::None), Format);
        assert_eq!(of(&with("\nDuty lead"), Option::None), Other);
        assert_eq!(of(&with("\nDuty lead"), Some("Duty lead")), Signature);
        assert_eq!(of(&with("\nAwait approval"), ada), Other);
        assert_eq!(of(&with("\nChanged terms\nAda"), ada), Other);
        assert_eq!(of(&with("\n-- \nAda"), ada), Signature);
        assert_eq!(of(&with("\n\u{2014} Ada"), ada), Signature);
        assert_eq!(of(&with("\nAda"), Some("Bob")), Other);
        assert_eq!(of("Return 7 units at 14:30.\nAda", ada), Business);
        assert_eq!(of("Return 6 units at 14:35.", Option::None), Business);
        let pair = |before, sent| Change::between(before, sent, Option::None);
        assert_eq!(pair("Amount -5", "Amount 5"), Business);
        assert_eq!(pair("Amount 1,500", "Amount 1.500"), Other);
        let terms = pair("Amend the terms", "Do not change the terms");
        assert_eq!(terms, Other);
        assert_eq!(pair("A B", "AB"), Other);
    }
}
