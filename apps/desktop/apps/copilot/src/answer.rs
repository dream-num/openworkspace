//! What an answer is made of. Most of it is Markdown. A fenced block whose name begins with `workspace-` is something
//! to use: a draft to edit, replies to choose from, a chart, a form. The blocks and what they may hold are
//! modules/copilot/contracts/answer.ts; one that breaks its rules stays the text it is.

use crate::visual::Visual;

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    /// A text to change and take along.
    Draft(String),
    /// Two or three replies the person may choose from.
    Choices(Vec<String>),
    View(Visual),
    /// Things to tick off, and whether each is.
    Checklist(Vec<(bool, String)>),
    /// Code of some language, and whether it is whole.
    Code {
        name: String,
        source: String,
        whole: bool,
    },
    /// A page the assistant wrote. Only a browser can show it.
    Page(String),
    /// A block that is still being written, or one that cannot be shown as what it says it is.
    Source(String),
}

const FENCE: &str = "```";

pub fn pieces(answer: &str, complete: bool) -> Vec<Piece> {
    let (mut pieces, mut text) = (vec![], String::new());
    let mut lines = body(answer).lines();
    // Inside another block of code nothing is ours.
    let mut within: Option<String> = None;
    while let Some(line) = lines.next() {
        let start = line.trim_end();
        let fence: String = (start.trim_start().chars())
            .take_while(|letter| matches!(letter, '`' | '~'))
            .collect();
        let ours = start.strip_prefix(FENCE).filter(|name| {
            within.is_none()
                && name.starts_with("workspace-")
                && !name.contains(char::is_whitespace)
        });
        let Some(name) = ours else {
            match &within {
                Some(open) if start.trim() == *open => within = None,
                None if fence.len() >= 3 => within = Some(fence),
                _ => {}
            }
            text.push_str(line);
            text.push('\n');
            continue;
        };
        let (mut held, mut closed) = (vec![], false);
        for line in lines.by_ref() {
            if line.trim() == FENCE {
                closed = true;
                break;
            }
            held.push(line);
        }
        let held = held.join("\n");
        if !text.trim().is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut text)));
        }
        text.clear();
        let whole = (complete && closed).then(|| block(name, &held)).flatten();
        pieces.push(whole.unwrap_or(Piece::Source(held)));
    }
    if !text.trim().is_empty() {
        pieces.push(Piece::Text(text));
    }
    let parts = pieces.into_iter().flat_map(|piece| match piece {
        Piece::Text(text) => apart(&text, complete),
        piece => vec![piece],
    });
    parts.collect()
}

/// A line that is something to tick off.
fn tick(line: &str) -> Option<(bool, String)> {
    let rest = line.strip_prefix(['-', '*', '+'])?.trim_start();
    let (is_done, rest) = match rest.strip_prefix("[ ]") {
        Some(rest) => (false, rest),
        None => (true, rest.strip_prefix("[x]").or(rest.strip_prefix("[X]"))?),
    };
    let text = rest.strip_prefix(char::is_whitespace)?.trim();
    (!text.is_empty()).then(|| (is_done, text.to_owned()))
}
/// A text with its code and its lists of things to do apart. A list that holds something else as well stays text, and
/// so does what is still written of one.
fn apart(text: &str, complete: bool) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut rest = String::new();
    let mut put = |rest: &mut String, piece: Option<Piece>| {
        let before = std::mem::take(rest);
        if !before.trim().is_empty() {
            pieces.push(Piece::Text(before));
        }
        pieces.extend(piece);
    };
    let lines: Vec<_> = text.lines().collect();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let fence: String = (line.chars())
            .take_while(|letter| matches!(letter, '`' | '~'))
            .collect();
        if fence.len() >= 3 && !line[fence.len()..].contains('`') {
            let held = &lines[at + 1..];
            let closes = |line: &&str| {
                let line = line.trim();
                let same = line.chars().all(|letter| fence.starts_with(letter));
                line.len() >= fence.len() && same
            };
            let end = held.iter().position(closes);
            let name = line[fence.len()..].split_whitespace().next();
            let code = Piece::Code {
                name: name.unwrap_or_default().to_owned(),
                source: held[..end.unwrap_or(held.len())].join("\n"),
                whole: complete && end.is_some(),
            };
            put(&mut rest, Some(code));
            at = end.map_or(lines.len(), |end| at + end + 2);
            continue;
        }
        // Empty lines may stand between the items, and one has to stand before what is none.
        let mut end = at;
        let mut held = vec![];
        while complete && end < lines.len() {
            match tick(lines[end]) {
                Some(one) => held.push(one),
                None if !held.is_empty() && lines[end].trim().is_empty() => {}
                None => break,
            }
            end += 1;
        }
        let alone = end == lines.len() || (end > at && lines[end - 1].trim().is_empty());
        if !held.is_empty() && alone {
            put(&mut rest, Some(Piece::Checklist(held)));
            at = end;
            continue;
        }
        let to = end.max(at + 1);
        for line in &lines[at..to] {
            rest.push_str(line);
            rest.push('\n');
        }
        at = to;
    }
    put(&mut rest, None);
    pieces
}

fn block(name: &str, held: &str) -> Option<Piece> {
    if held.trim().is_empty() {
        return None;
    }
    match name {
        "workspace-view" => Visual::parse(held, false).map(Piece::View),
        "workspace-form" => Visual::parse(held, true).map(Piece::View),
        "workspace-html" if held.len() <= 48_000 => Some(Piece::Page(held.to_owned())),
        "workspace-draft" => {
            // Some models make a subject that stands alone bold, even when asked for plain text.
            let plain = held.strip_prefix("**").and_then(|rest| {
                let (subject, rest) = rest.split_once("**\n\n")?;
                (!subject.contains(['*', '\n'])).then(|| format!("{subject}\n\n{rest}"))
            });
            Some(Piece::Draft(plain.unwrap_or_else(|| held.to_owned())))
        }
        "workspace-choices" => {
            let lines = held.lines().map(str::trim).filter(|line| !line.is_empty());
            let choices: Vec<_> = lines.map(str::to_owned).collect();
            let short = choices.iter().all(|choice| choice.chars().count() <= 80);
            let once = choices.iter().enumerate();
            let once = once.clone().all(|(at, one)| !choices[..at].contains(one));
            (short && once && (2..=3).contains(&choices.len())).then_some(Piece::Choices(choices))
        }
        _ => None,
    }
}

/// The answer without the reasoning some models put before it.
pub fn body(answer: &str) -> &str {
    let start = answer.trim_start();
    if let Some(rest) = start.strip_prefix("<think>") {
        return match rest.find("</think>") {
            Some(end) => rest[end + "</think>".len()..].trim_start(),
            None => "",
        };
    }
    let mut at = 0;
    for line in answer.split_inclusive('\n') {
        if line.trim_start().starts_with(FENCE) {
            break;
        }
        at += line.len();
        if line.trim() == "</think>" {
            return answer[at..].trim_start();
        }
    }
    answer
}

/// The answer as a person takes it along: without the names of the blocks.
pub fn plain(answer: &str) -> String {
    let texts = pieces(answer, true).into_iter().map(|piece| match piece {
        Piece::Text(text) => text.trim_matches('\n').trim_end().to_owned(),
        Piece::Draft(text) | Piece::Page(text) | Piece::Source(text) => text,
        Piece::Choices(choices) => choices.join("\n"),
        Piece::Code { name, source, .. } => {
            let fence = if source.contains("```") {
                "````"
            } else {
                "```"
            };
            format!("{fence}{name}\n{source}\n{fence}")
        }
        Piece::Checklist(items) => {
            let items = items.iter().map(|(is_done, text)| {
                let sign = if *is_done { "x" } else { " " };
                format!("- [{sign}] {text}")
            });
            items.collect::<Vec<_>>().join("\n")
        }
        Piece::View(view) => view.text(),
    });
    texts.collect::<Vec<_>>().join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_to_use_are_told_from_text() {
        let answer = "Here:\n\n```workspace-draft\n**Hello**\n\nDear all\n```\n\nPick:\n```workspace-choices\nYes\nNo\n```\n";
        let pieces = pieces(answer, true);
        assert_eq!(
            pieces,
            [
                Piece::Text("Here:\n\n".into()),
                Piece::Draft("Hello\n\nDear all".into()),
                Piece::Text("\nPick:\n".into()),
                Piece::Choices(vec!["Yes".into(), "No".into()]),
            ]
        );
        assert_eq!(
            plain(answer),
            "Here:\n\nHello\n\nDear all\n\nPick:\n\nYes\nNo"
        );
    }

    #[test]
    fn what_is_not_whole_or_breaks_the_rules_stays_text() {
        let open = "```workspace-draft\nDear";
        assert_eq!(pieces(open, false), [Piece::Source("Dear".into())]);
        assert_eq!(pieces(open, true), [Piece::Source("Dear".into())]);
        let one = "```workspace-choices\nOnly\n```";
        assert_eq!(pieces(one, true), [Piece::Source("Only".into())]);
        let code = |name: &str, source: &str, whole| Piece::Code {
            name: name.into(),
            source: source.into(),
            whole,
        };
        let example = "````\n```workspace-draft\nHi\n```\n````\n";
        let held = "```workspace-draft\nHi\n```";
        assert_eq!(pieces(example, true), [code("", held, true)]);
        let rust = "```rust\nlet a = 1;\n```\nAnd\n";
        let and = Piece::Text("And\n".into());
        assert_eq!(pieces(rust, true), [code("rust", "let a = 1;", true), and]);
        assert_eq!(plain(rust), "```rust\nlet a = 1;\n```\n\nAnd");
        assert_eq!(plain(example), example.trim_end());
        let open = "```rust\nlet a";
        assert_eq!(pieces(open, false), [code("rust", "let a", false)]);
    }

    #[test]
    fn things_to_tick_off_stand_apart() {
        let answer = "Before we go:\n\n- [x] Order the mould\n- [ ] Fit it\n\nThen we are done.\n";
        let items = vec![
            (true, "Order the mould".to_owned()),
            (false, "Fit it".to_owned()),
        ];
        assert_eq!(
            pieces(answer, true),
            [
                Piece::Text("Before we go:\n\n".into()),
                Piece::Checklist(items),
                Piece::Text("Then we are done.\n".into()),
            ]
        );
        assert_eq!(plain(answer), answer.trim_end());
        // Not while it is written, not in code, and not where the list holds more.
        assert_eq!(pieces(answer, false), [Piece::Text(answer.into())]);
        let code = "```\n- [ ] Fit it\n```\n";
        assert!(matches!(&pieces(code, true)[..], [Piece::Code { .. }]));
        let mixed = "- [ ] Fit it\n- Look at it\n";
        assert_eq!(pieces(mixed, true), [Piece::Text(mixed.into())]);
    }

    #[test]
    fn reasoning_before_the_answer_is_left_out() {
        assert_eq!(body("<think>hm</think>\n\nYes"), "Yes");
        assert_eq!(body("<think>hm"), "");
        assert_eq!(body("hm\n</think>\nYes"), "Yes");
        assert_eq!(body("```\n</think>\n```"), "```\n</think>\n```");
    }
}
