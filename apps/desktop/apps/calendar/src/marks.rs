//! A description as the server keeps it: lines of runs, each with its marks, beside the same as plain text.

use ows_api::calendar::event_create::{DescriptionLine as Line, Run};
use serde::{Serialize, de::DeserializeOwned};

/// One kind of line or run as another: the server describes each capability's own, and they say the same.
pub fn alike<A: Serialize, B: DeserializeOwned + Default>(one: &A) -> B {
    serde_json::to_value(one)
        .and_then(serde_json::from_value)
        .unwrap_or_default()
}

/// The addresses a link may lead to.
pub fn is_link(address: &str) -> bool {
    ["https://", "http://", "mailto:", "tel:"]
        .iter()
        .any(|scheme| address.len() > scheme.len() && address.starts_with(scheme))
}

/// A text cut where a web address that was only typed begins and ends: each piece, and whether it is one.
pub fn addresses(text: &str) -> Vec<(&str, bool)> {
    let mut pieces = vec![];
    let mut rest = text;
    loop {
        let begins = ["https://", "http://"];
        let at = begins.iter().filter_map(|begin| rest.find(begin)).min();
        let Some(at) = at else { break };
        let (before, from) = rest.split_at(at);
        let ends = from
            .find(|sign: char| sign.is_whitespace() || "<>\"".contains(sign) || !sign.is_ascii());
        // What closes a sentence is no part of the address.
        let address = from[..ends.unwrap_or(from.len())]
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'']);
        pieces.extend((!before.is_empty()).then_some((before, false)));
        pieces.push((address, is_link(address)));
        rest = &from[address.len()..];
    }
    pieces.extend((!rest.is_empty()).then_some((rest, false)));
    pieces
}

/// Plain text as lines without a mark.
pub fn lines(text: &str) -> Vec<Line> {
    let line = |text: &str| Line {
        list: None,
        runs: vec![Run {
            text: text.to_owned(),
            ..Default::default()
        }],
    };
    text.lines().map(line).collect()
}
/// Without any mark, for who reads plain text.
pub fn plain(lines: &[Line]) -> String {
    let lines: Vec<String> = lines
        .iter()
        .map(|line| line.runs.iter().map(|run| run.text.as_str()).collect())
        .collect();
    lines.join("\n").trim().to_owned()
}
/// Whether there is anything plain text cannot say.
pub fn has_marks(lines: &[Line]) -> bool {
    lines.iter().any(|line| {
        line.list.is_some()
            || line.runs.iter().any(|run| {
                Run {
                    text: String::new(),
                    ..run.clone()
                } != Run::default()
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_need_no_lines_of_their_own() {
        let run = |text: &str| Run {
            text: text.into(),
            ..Default::default()
        };
        let mut lines = vec![
            Line {
                list: None,
                runs: vec![run("Bring "), run("the plan")],
            },
            Line {
                list: None,
                runs: vec![run("and paper")],
            },
        ];
        assert_eq!(plain(&lines), "Bring the plan\nand paper");
        assert!(!has_marks(&lines));
        lines[0].runs[1].bold = Some(true);
        assert!(has_marks(&lines));
    }

    #[test]
    fn a_link_leads_to_the_web_alone() {
        assert!(is_link("https://example.com"));
        assert!(!is_link("javascript:alert(1)"));
    }

    #[test]
    fn a_typed_address_leads_somewhere_too() {
        let cut = |text| super::addresses(text);
        assert_eq!(cut("Bring paper."), [("Bring paper.", false)]);
        assert_eq!(
            cut("See https://example.com/plan. Then http://example.org"),
            [
                ("See ", false),
                ("https://example.com/plan", true),
                (". Then ", false),
                ("http://example.org", true),
            ]
        );
        assert_eq!(
            cut("(https://)"),
            [("(", false), ("https://", false), (")", false)]
        );
        assert!(cut("").is_empty());
    }
}
