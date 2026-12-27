//! How a change that waits for the person is said: what it would do, counted by the workspace and not by a model.
//! The rules are `attentionFacts` of platform/client-core/src/attention.ts.

use crate::drawn::capability_title;
use gpui::{App, SharedString};
use ows_api::copilot::pendingchange_get::{ComputedFacts, Item as Change};
use ows_ui::Words;

/// What the workspace writes of a document in English, and the text for it.
const WRITTEN: [(&str, &str); 5] = [
    (
        "Formatting or metadata updated",
        "copilot.attention.document.format",
    ),
    (
        "Document formatting updated",
        "copilot.attention.document.docFormat",
    ),
    (
        "Presentation updated",
        "copilot.attention.document.presentation",
    ),
    ("Smart table updated", "copilot.attention.document.base"),
    (
        "No content changes detected",
        "copilot.attention.document.none",
    ),
];
const SAID: [(&str, &str); 12] = [
    (
        "Action: drive.file.update",
        "copilot.attention.defaultText.updateFile",
    ),
    (
        "Action: approvals.request.decide",
        "copilot.attention.defaultText.decideApproval",
    ),
    (
        "Can be undone in one step after confirmation.",
        "copilot.attention.defaultText.undoConfirmed",
    ),
    (
        "This action cannot be undone.",
        "copilot.attention.defaultText.noUndo",
    ),
    (
        "Cannot be undone once approved.",
        "copilot.attention.defaultText.noUndoApproved",
    ),
    (
        "Cannot be undone once confirmed.",
        "copilot.attention.defaultText.noUndoConfirmed",
    ),
    (
        "Cannot be undone once confirmed",
        "copilot.attention.defaultText.noUndoConfirmed",
    ),
    (
        "Approve or decline this pending request.",
        "copilot.attention.defaultText.requestEffect",
    ),
    (
        "Use Undo if this confirmed change should be reverted.",
        "copilot.attention.defaultText.undoChange",
    ),
    (
        "Confirmed document changes can be undone in one step.",
        "copilot.attention.defaultText.undoDocument",
    ),
    (
        "Decided decisions can be reopened if conditions change.",
        "copilot.attention.defaultText.reopenDecision",
    ),
    (
        "Expired drafts cannot be restored; ask the agent to generate a fresh draft if needed.",
        "copilot.attention.defaultText.expiredDraft",
    ),
];

fn counts(facts: &ComputedFacts) -> [(&'static str, &'static str, Option<i64>); 16] {
    [
        ("sheetsDeleted", "sheet removed", facts.sheets_deleted),
        ("sheetsAdded", "sheet added", facts.sheets_added),
        ("cellsChanged", "cell changed", facts.cells_changed),
        ("cellsAdded", "cell added", facts.cells_added),
        ("cellsRemoved", "cell removed", facts.cells_removed),
        ("formulasChanged", "formula changed", facts.formulas_changed),
        ("tablesDeleted", "table removed", facts.tables_deleted),
        (
            "paragraphsRemoved",
            "paragraph removed",
            facts.paragraphs_removed,
        ),
        ("paragraphsAdded", "paragraph added", facts.paragraphs_added),
        (
            "paragraphsChanged",
            "paragraph changed",
            facts.paragraphs_changed,
        ),
        ("slidesRemoved", "slide removed", facts.slides_removed),
        ("slidesAdded", "slide added", facts.slides_added),
        ("slidesChanged", "slide changed", facts.slides_changed),
        ("rowsRemoved", "row removed", facts.rows_removed),
        ("rowsAdded", "row added", facts.rows_added),
        ("rowsChanged", "row changed", facts.rows_changed),
    ]
}

/// How many recipients and amounts a line names.
const LISTED: usize = 5;

/// What a line of a request says, where the workspace wrote just that of what it knows (`requestFact` of
/// platform/core/src/pending-changes.ts).
fn requested(facts: &ComputedFacts, line: &str, cx: &App) -> Option<SharedString> {
    let say = |key: &str, given: &[(&str, ows_ui::texts::Given)]| {
        Some(cx.text_with(&format!("copilot.attention.request.{key}"), given))
    };
    let outside = facts.reaches_external == Some(true);
    let recipients = facts.recipients.as_deref().unwrap_or_default();
    let names = recipients.iter().take(LISTED).cloned();
    let names = names.collect::<Vec<_>>().join(", ");
    let more = recipients.len().saturating_sub(LISTED);
    let rest = match more {
        0 => String::new(),
        more => format!(" (+{more} more)"),
    };
    if !recipients.is_empty() && line == format!("Recipients: {names}{rest}") {
        return say(
            "recipients",
            &[("names", (&names).into()), ("more", more.into())],
        );
    }
    let strangers = facts.outside_recipients.as_deref().unwrap_or_default();
    let strangers = strangers.join(", ");
    if outside
        && !strangers.is_empty()
        && line == format!("Reaches outside organization ({strangers})")
    {
        return say("externalNames", &[("names", (&strangers).into())]);
    }
    if outside && strangers.is_empty() && line == "Reaches outside organization" {
        return say("external", &[]);
    }
    let amounts = facts.amounts.as_deref().unwrap_or_default();
    let amounts = &amounts[..amounts.len().min(LISTED)];
    if !amounts.is_empty() && line == format!("Amounts: {}", amounts.join(", ")) {
        let read = amounts.iter().map(|text| amount(text, cx));
        let read = read.collect::<Vec<_>>().join(", ");
        return say("amounts", &[("amounts", (&read).into())]);
    }
    let people = facts.affected_people_count.unwrap_or_default();
    let who = if people == 1 { "person" } else { "people" };
    if people > 0 && line == format!("Affects {people} {who}") {
        return say("people", &[("count", people.into())]);
    }
    (facts.irreversible == Some(true) && line == "Cannot be undone once confirmed")
        .then(|| cx.text("copilot.attention.request.irreversible"))
}
/// An amount as the person writes it. Anything that is not a code and digits with one reading stays as it was written.
fn amount(text: &str, cx: &App) -> String {
    let read = || {
        let code = text.get(..3)?;
        let digits = text[3..].strip_prefix(char::is_whitespace);
        let digits = digits.unwrap_or(&text[3..]);
        let known = code.bytes().all(|byte| byte.is_ascii_alphabetic());
        let sum = sum(digits).filter(|_| known)?;
        let code = code.to_uppercase();
        let code = if code == "RMB" { "CNY" } else { &code };
        Some(ows_ui::money::money(sum, Some(code), cx).to_string())
    };
    read().unwrap_or_else(|| text.to_owned())
}
/// The number that digits with separators stand for, in whichever country they were written. None where two readings
/// are possible.
fn sum(written: &str) -> Option<f64> {
    let begins = written.starts_with(|sign: char| sign.is_ascii_digit());
    let sign = |sign: char| sign.is_ascii_digit() || ".,'\u{2019}\u{a0}\u{202f} ".contains(sign);
    let digits = written.chars().filter(char::is_ascii_digit).count();
    if !begins || !written.chars().all(sign) || digits > 15 {
        return None;
    }
    let marks: Vec<_> = written
        .chars()
        .filter(|sign| !sign.is_ascii_digit())
        .collect();
    let mut groups: Vec<_> = written.split(|sign: char| !sign.is_ascii_digit()).collect();
    let Some(&last) = marks.last() else {
        return written.parse().ok();
    };
    // The last point or comma begins the decimals when no other mark is like it, and alone when three digits do not
    // follow.
    let first = marks.iter().position(|mark| *mark == last);
    let decimal = matches!(last, '.' | ',')
        && match marks.len() {
            1 => groups[1].len() != 3 || groups[0] == "0",
            many => first == Some(many - 1),
        };
    // "1.500" is fifteen hundred in one country, and one and a half in another.
    if !decimal && marks.len() == 1 && matches!(last, '.' | ' ') {
        return None;
    }
    let cents = if decimal { groups.pop() } else { None };
    let thousands = &marks[..marks.len() - usize::from(decimal)];
    let even = thousands.iter().all(|mark| *mark == thousands[0]);
    let whole = groups.len() == 1
        || groups[0].len() <= 3 && groups[1..].iter().all(|group| group.len() == 3);
    let text = format!("{}.{}", groups.concat(), cents.unwrap_or("0"));
    text.parse().ok().filter(|_| even && whole)
}

/// What was counted in a document, where the workspace wrote just that.
fn counted(facts: &ComputedFacts, line: &str, cx: &App) -> Option<SharedString> {
    let counts = counts(facts).into_iter();
    let mut counts = counts.filter_map(|(key, written, count)| {
        let count = count.filter(|count| *count > 0)?;
        let (noun, verb) = written.split_once(' ').unwrap_or((written, ""));
        let plural = if count == 1 { "" } else { "s" };
        let is = line == format!("{count} {noun}{plural} {verb}");
        is.then(|| {
            let id = format!("copilot.attention.document.{key}");
            cx.text_with(&id, &[("count", count.into())])
        })
    });
    counts.next()
}

/// Why a change has to be looked at before it can be confirmed. The rules are `review-reasons.ts` of the page.
pub fn reason(facts: &ComputedFacts, reason: &str, cx: &App) -> SharedString {
    match reason {
        "Reaches outside the organization" => return cx.text("copilot.attention.factExternal"),
        "Suggested by content from outside the organization" => {
            return cx.text("copilot.pending.externalSuggestion");
        }
        "Sensitivity label status could not be verified; review details before confirming" => {
            return cx.text("copilot.pending.unknownSensitivity");
        }
        _ => {}
    }
    let labels = reason.strip_prefix("Document carries a sensitivity label (");
    if let Some(labels) = labels.and_then(|rest| rest.strip_suffix(')')) {
        return cx.text_with("copilot.pending.sensitive", &[("labels", labels.into())]);
    }
    if let Some(what) = reason.strip_prefix("Deletes ")
        && let Some(counted) = counted(facts, &format!("{what} removed"), cx)
    {
        return counted;
    }
    removes(facts, reason, cx).unwrap_or_else(|| reason.to_owned().into())
}
/// `Removes 120 cells (threshold: 100)`.
fn removes(facts: &ComputedFacts, reason: &str, cx: &App) -> Option<SharedString> {
    let (count, rest) = reason.strip_prefix("Removes ")?.split_once(' ')?;
    let (what, limit) = rest.strip_suffix(')')?.split_once(" (threshold: ")?;
    let (count, limit) = (count.parse::<i64>().ok()?, limit.parse::<i64>().ok()?);
    let (key, known) = match what {
        "cells" => ("cellsRemoved", facts.cells_removed),
        "paragraphs" => ("paragraphsRemoved", facts.paragraphs_removed),
        _ => return None,
    };
    if known != Some(count) || count == 0 {
        return None;
    }
    let id = format!("copilot.attention.document.{key}");
    let change = cx.text_with(&id, &[("count", count.into())]).to_string();
    let given = [("change", (&change).into()), ("limit", limit.into())];
    Some(cx.text_with("copilot.pending.threshold", &given))
}

/// A name of a capability in words, and any other text as it is.
pub fn named(text: &str, cx: &App) -> SharedString {
    let id = text.strip_prefix("Action: ").unwrap_or(text);
    let parts = id.split('.');
    let word = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
    };
    if id.contains('.') && parts.into_iter().all(word) {
        capability_title(id, "", "", cx)
    } else {
        text.to_owned().into()
    }
}

/// What a change does, a line for each thing.
pub fn facts(facts: &ComputedFacts, cx: &App) -> Vec<SharedString> {
    let language = cx.language();
    let line = |line: &String| -> SharedString {
        let find = |list: &[(&str, &str)]| {
            let found = list.iter().find(|(written, _)| written == line);
            found.and_then(|(_, id)| language.text_if(id))
        };
        if facts.kind != "document" {
            return requested(facts, line, cx)
                .or_else(|| find(&SAID))
                .unwrap_or_else(|| named(line, cx));
        }
        if let Some(counted) = counted(facts, line, cx) {
            return counted;
        }
        let touched = [
            ("Sheets touched: ", "copilot.attention.document.sheets"),
            ("Tables touched: ", "copilot.attention.document.tables"),
        ];
        for (written, id) in touched {
            if let Some(names) = line.strip_prefix(written) {
                return cx.text_with(id, &[("names", names.into())]);
            }
        }
        if line.ends_with(" content updated") {
            return cx.text("copilot.attention.document.content");
        }
        find(&WRITTEN).unwrap_or_else(|| line.clone().into())
    };
    facts.summary_lines.iter().map(line).collect()
}

/// What a change is about: the action, or the name of the document where the summary says no more than who wrote it.
pub fn title(change: &Change, cx: &App) -> SharedString {
    if let Some(action) = &change.computed_facts.capability {
        return capability_title(action, "", &change.summary, cx);
    }
    summary(change, cx)
}
pub fn summary(change: &Change, cx: &App) -> SharedString {
    if let (Some(name), Some(author)) = (&change.target_label, &change.provenance.source_label)
        && change.worktree_id.is_some()
        && change.summary == format!("{author} updated {name}")
    {
        return name.clone().into();
    }
    named(&change.summary, cx)
}

/// Who proposed it, where the workspace wrote "Orbit · Ada's agent".
pub fn author(change: &Change, cx: &App) -> Option<SharedString> {
    let label = change.provenance.source_label.as_ref()?;
    let agent = label
        .strip_suffix("'s agent")
        .and_then(|label| label.split_once(" \u{b7} "));
    Some(match agent {
        Some((name, owner)) => {
            let given = [("name", name.into()), ("owner", owner.into())];
            cx.text_with("copilot.attention.agentAttribution", &given)
        }
        None => label.clone().into(),
    })
}

#[cfg(test)]
mod tests {
    use super::{SAID, sum};

    /// The page keeps the same list, and says the names of its buttons in it as well.
    #[test]
    fn every_line_the_workspace_writes_has_a_text() {
        let page = include_str!("../../../../../platform/client-core/src/attention.ts");
        let (_, list) = page.split_once("const attentionDefaults").unwrap();
        let (list, _) = list.split_once("};").unwrap();
        let lines = list.lines().filter_map(|line| {
            let (line, key) = line.trim().strip_prefix('"')?.split_once("\": \"")?;
            Some((line, key.split_once('"')?.0))
        });
        let said = |(line, _): &(&str, &str)| line.ends_with('.') || line.starts_with("Action: ");
        let lines: Vec<_> = lines.filter(said).collect();
        assert!(lines.len() > 8, "the page's list is found");
        for (line, key) in lines {
            let id = SAID.iter().find(|(known, _)| *known == line);
            let id = id.map(|(_, id)| id.trim_start_matches("copilot.attention.defaultText."));
            assert_eq!(id, Some(key), "{line}");
        }
    }

    #[test]
    fn sums_of_every_country_that_have_one_reading() {
        for (written, read) in [
            ("100", Some(100.)),
            ("1,500", Some(1500.)),
            ("1,234,567.89", Some(1_234_567.89)),
            ("1.234.567,89", Some(1_234_567.89)),
            ("12.5", Some(12.5)),
            ("0.125", Some(0.125)),
            ("1.500", None),
            ("1 500", None),
            ("1,50,000", None),
            ("1234567890123456", None),
            (".5", None),
        ] {
            assert_eq!(sum(written), read, "{written}");
        }
    }
}
