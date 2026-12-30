//! What the secretary brings and what it did, reckoned from the workspace's answers. The rules are those of
//! `modules/copilot/client/secretary-data.ts`.

use ows_api::copilot::{
    pendingchange_get::Item as Change, pendingchange_list::DirectEdit, session_read::Turn,
};
use ows_ui::{Route, money::number};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashSet;

const RUN: &str = "copilot.run:";
const MINUTE: f64 = 60_000.;

/// What the record of a task says, as far as it is shown. The workspace sends the name of what a step touched without
/// describing it, so the generated types do not have it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub id: String,
    pub title: Option<String>,
    pub started_at: f64,
    pub ended_at: f64,
    pub steps: Vec<Step>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Step {
    pub operation: String,
    pub at: f64,
    pub capability: Option<String>,
    pub title: String,
    pub acts: Vec<Act>,
    pub outcome: String,
    pub resource: Option<Touched>,
    pub undo: Undo,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Act {
    pub act: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Touched {
    pub r#type: String,
    pub id: String,
    pub name: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Undo {
    pub available: bool,
    pub undone_at: Option<f64>,
}

/// What it was given, and what it did in conversations and on its own.
#[derive(Clone, Debug, Default)]
pub struct Work {
    pub turns: Vec<Turn>,
    pub tasks: Vec<Record>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub enum Kind {
    /// It finished something, for its person to accept.
    Draft,
    /// It asks before it goes on.
    Wish,
}
/// One way back from something the secretary did.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Operation(String),
    /// A change of a file, and whether it was a draft or written at once.
    Change(String, &'static str),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub id: String,
    pub at: f64,
    /// What it says it did, in one line.
    pub text: String,
    /// What it had been asked.
    pub asked: Option<String>,
    pub failed: bool,
    pub route: Option<Route>,
    pub ways: Vec<Way>,
    pub undone: bool,
    /// It ended in something that still waits for the person.
    pub waits: Option<Kind>,
}

/// Where what it touched is opened.
fn place(touched: &Touched) -> Option<Route> {
    match touched.r#type.as_str() {
        "drive.file" => Some(Route::of(["file", &touched.id])),
        "calendar.event" => Some(Route::of(["calendar"])),
        "todos.todo" => Some(Route::of(["tasks", "item", &touched.id])),
        "automation.flow" => Some(Route::of(["flows", "f", &touched.id])),
        _ => None,
    }
}

/// Whether the person's own agent proposed it, and not another program or a colleague who asks for an approval.
pub fn is_own(change: &Change, agent: &str) -> bool {
    let from = &change.provenance;
    let source = from.source_id.as_deref();
    let of_task = matches!(from.source_kind.as_deref(), None | Some("workspace.task"));
    source.and_then(|source| source.strip_prefix("agent:")) == Some(agent)
        || (change.worktree_id.is_some() && from.source_label.is_some() && of_task)
}

/// The first line of an answer as plain words.
pub fn first_line(answer: &str) -> String {
    let mut lines = answer.lines().map(|line| unmarked(line).trim());
    let line = lines.find(|line| !line.is_empty()).unwrap_or_default();
    let mut plain = unmarked_words(&unlinked(line));
    // A line that stands as a title carries no full stop.
    let mut letters = plain.chars().rev();
    if let (Some(last @ ('.' | '\u{3002}')), Some(before)) = (letters.next(), letters.next())
        && !matches!(before, '.' | '\u{3002}')
    {
        plain.truncate(plain.len() - last.len_utf8());
    }
    plain
}
/// Without the sign of a heading, of a list or of a quotation.
fn unmarked(line: &str) -> &str {
    let line = line.trim_start();
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let sign = match line.as_bytes().first() {
        Some(b'#') if hashes <= 6 => hashes,
        Some(b'-' | b'*' | b'+' | b'>') => 1,
        Some(b'0'..=b'9') if line[digits..].starts_with(['.', ')']) => digits + 1,
        _ => return line,
    };
    let rest = &line[sign..];
    if rest.starts_with(char::is_whitespace) {
        rest.trim_start()
    } else {
        line
    }
}
/// The words of links and pictures without where they lead.
fn unlinked(line: &str) -> String {
    let (mut plain, mut rest) = (String::new(), line);
    while let Some(open) = rest.find('[') {
        let words = &rest[open + 1..];
        let found = words.find(']').and_then(|end| {
            let address = words[end + 1..].strip_prefix('(')?;
            let close = address.find(')')?;
            Some((&words[..end], &address[close + 1..]))
        });
        let Some((said, after)) = found else {
            plain.push_str(&rest[..=open]);
            rest = words;
            continue;
        };
        let before = &rest[..open];
        plain.push_str(before.strip_suffix('!').unwrap_or(before));
        plain.push_str(said);
        rest = after;
    }
    plain + rest
}
/// Without the signs that make words strong, slanted or code.
fn unmarked_words(line: &str) -> String {
    let (mut plain, mut rest) = (String::new(), line);
    'next: while let Some(first) = rest.chars().next() {
        for sign in ["**", "__", "`", "*"] {
            let Some(words) = rest.strip_prefix(sign) else {
                continue;
            };
            let from = words.chars().next().map_or(0, char::len_utf8);
            if let Some(end) = words[from..].find(sign).filter(|_| from > 0) {
                plain.push_str(&words[..from + end]);
                rest = &words[from + end + sign.len()..];
                continue 'next;
            }
        }
        plain.push(first);
        rest = &rest[first.len_utf8()..];
    }
    plain
}

struct Back<'a> {
    did: Vec<&'a Step>,
    ways: Vec<Way>,
    route: Option<Route>,
    undone: bool,
}
/// The ways back from what the steps of a task did. An edit that belongs to it is taken out of `spare`.
fn back<'a>(steps: &'a [Step], items: &[Change], spare: &mut Vec<&DirectEdit>) -> Back<'a> {
    let did = steps
        .iter()
        .filter(|step| step.outcome == "done" && step.acts.iter().any(|act| act.act != "read"));
    let did: Vec<_> = did.collect();
    let touched = |step: &Step, id: &str| step.resource.as_ref().is_some_and(|one| one.id == id);
    let ways = did.iter().rev();
    let ways = ways.filter(|step| step.undo.available && step.undo.undone_at.is_none());
    let mut ways: Vec<_> = ways
        .map(|step| Way::Operation(step.operation.clone()))
        .collect();
    spare.retain(|edit| {
        let near = |step: &&&Step| {
            touched(step, &edit.file_id) && (step.at - edit.created_at).abs() < MINUTE
        };
        let of_task = did.iter().any(|step| near(&step));
        if of_task && edit.undone_at.is_none() {
            ways.push(Way::Change(edit.id.clone(), "direct_edit"));
        }
        !of_task
    });
    let accepted = items.iter().find(|item| {
        let while_open = item.created_at - 10_000. ..=item.updated_at;
        let made = |step: &&Step| touched(step, &item.target_id) && while_open.contains(&step.at);
        item.status == "confirmed" && item.worktree_id.is_some() && did.iter().any(made)
    });
    if let Some(item) = accepted.filter(|item| item.can_undo && item.undone_at.is_none()) {
        ways.push(Way::Change(item.id.clone(), "pending_change"));
    }
    let undone = did.iter().any(|step| step.undo.undone_at.is_some())
        || accepted.is_some_and(|item| item.undone_at.is_some());
    Back {
        route: (did.iter().rev()).find_map(|step| place(step.resource.as_ref()?)),
        undone: ways.is_empty() && undone,
        did,
        ways,
    }
}

/// How an action is said: by its name and what it came with, and what it was done to.
pub struct Said<'a> {
    pub action: &'a dyn Fn(&str, &str) -> String,
    pub about: &'a dyn Fn(String, &str) -> String,
}
/// What the secretary did since `since`, the oldest first, each with the ways back the workspace has for it.
pub fn deeds_of(
    work: &Work,
    items: &[Change],
    edits: &[DirectEdit],
    since: f64,
    said: &Said,
) -> Vec<Deed> {
    let mut spare: Vec<_> = (edits.iter())
        .filter(|edit| edit.can_undo && edit.created_at >= since)
        .collect();
    let mut deeds = vec![];
    for turn in &work.turns {
        if turn.started_at < since || !matches!(turn.state.as_str(), "done" | "failed") {
            continue;
        }
        let record = work.tasks.iter();
        let mut record = record.filter(|task| task.id.strip_prefix(RUN) == Some(&turn.id));
        let steps = record.next().map_or(&[][..], |task| &task.steps);
        let back = back(steps, items, &mut spare);
        let ended = turn.ended_at.unwrap_or(turn.started_at);
        let during = turn.started_at..=ended + 5000.;
        let left = items.iter().find(|item| {
            item.status == "pending"
                && [item.created_at, item.updated_at]
                    .iter()
                    .any(|at| during.contains(at))
        });
        let asked = first_line(&turn.prompt);
        let text = Some(first_line(&turn.answer)).filter(|text| !text.is_empty());
        deeds.push(Deed {
            id: turn.id.clone(),
            at: ended,
            text: text.unwrap_or_else(|| asked.clone()),
            asked: Some(asked),
            failed: turn.state == "failed",
            route: back.route,
            ways: back.ways,
            undone: back.undone,
            waits: left.map(|item| match item.worktree_id {
                Some(_) => Kind::Draft,
                None => Kind::Wish,
            }),
        });
    }
    // What it did for its person in a conversation is in the record only, as actions.
    for task in &work.tasks {
        let turn = |turn: &Turn| task.id.strip_prefix(RUN) == Some(&turn.id);
        if task.started_at < since || work.turns.iter().any(turn) {
            continue;
        }
        let back = back(&task.steps, items, &mut spare);
        let name = |step: &Step| {
            let name = step.resource.as_ref()?.name.clone()?;
            Some(name).filter(|name| !name.is_empty())
        };
        let main = (back.did.iter().find(|step| name(step).is_some())).or(back.did.first());
        let Some((step, capability)) =
            main.and_then(|step| Some((step, step.capability.as_ref()?)))
        else {
            continue;
        };
        let action = (said.action)(capability, &step.title);
        deeds.push(Deed {
            id: task.id.clone(),
            at: task.ended_at,
            text: match name(step) {
                Some(name) => (said.about)(action, &name),
                None => action,
            },
            asked: task.title.as_deref().map(first_line),
            failed: false,
            route: back.route,
            ways: back.ways,
            undone: back.undone,
            waits: None,
        });
    }
    deeds.extend(spare.into_iter().map(|edit| {
        let action = (said.action)(&edit.capability, "");
        let way = (edit.undone_at.is_none()).then(|| Way::Change(edit.id.clone(), "direct_edit"));
        Deed {
            id: edit.id.clone(),
            at: edit.created_at,
            text: (said.about)(action, edit.file_name.as_deref().unwrap_or_default()),
            asked: None,
            failed: false,
            route: Some(Route::of(["file", &edit.file_id])),
            ways: way.into_iter().collect(),
            undone: edit.undone_at.is_some(),
            waits: None,
        }
    }));
    deeds.sort_by(|one, two| one.at.total_cmp(&two.at));
    deeds
}

/// The part of a draft that is worth seeing beside its buttons: the first lines that changed, or the rows. Each says
/// whether it is new.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Excerpt {
    pub lines: Vec<(String, bool)>,
    pub rows: Vec<(Vec<String>, bool)>,
}
impl Excerpt {
    pub fn of(before: Option<&Value>, after: Option<&Value>) -> Self {
        let old: HashSet<_> = paragraphs(before).into_iter().collect();
        let lines = paragraphs(after).into_iter();
        let lines = lines.map(|line| (!old.contains(&line), line));
        let old: HashSet<_> = table(before).into_iter().collect();
        let now = table(after);
        let used = |at: usize| now.iter().any(|row| !row[at].is_empty());
        let used = [0, 1, 2, 3].map(used);
        let rows = now.iter().map(|row| {
            let cells = row.iter().zip(used).filter(|(_, used)| *used);
            let cells: Vec<_> = cells.map(|(cell, _)| cell.clone()).collect();
            (!old.contains(row), cells)
        });
        Self {
            lines: marked(lines.collect(), 8),
            rows: marked(rows.collect(), 7),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.rows.is_empty()
    }
}
/// Marked where a few things changed; a page that is new throughout reads better plain.
fn marked<T>(all: Vec<(bool, T)>, count: usize) -> Vec<(T, bool)> {
    let few = all.iter().filter(|(fresh, _)| *fresh).count() * 2 <= all.len();
    let first = all.iter().position(|(fresh, _)| *fresh).unwrap_or(0);
    let from = if first > count - 2 { first - 1 } else { 0 };
    let shown = all.into_iter().skip(from).take(count);
    shown.map(|(fresh, one)| (one, few && fresh)).collect()
}
fn paragraphs(snapshot: Option<&Value>) -> Vec<String> {
    let stream = snapshot.and_then(|all| all["body"]["dataStream"].as_str());
    let lines = stream.unwrap_or_default().split('\r');
    let lines = lines.map(|line| line.replace(|letter: char| letter < ' ', ""));
    let lines = lines.map(|line| line.trim().to_owned());
    lines.filter(|line| !line.is_empty()).collect()
}
/// The first four columns of the first sheet.
fn table(snapshot: Option<&Value>) -> Vec<[String; 4]> {
    let Some(sheets) = snapshot.and_then(|all| all["sheets"].as_object()) else {
        return vec![];
    };
    let first = snapshot.and_then(|all| all["sheetOrder"][0].as_str());
    let sheet = first.map_or_else(|| sheets.values().next(), |first| sheets.get(first));
    let cells = sheet.and_then(|sheet| sheet["cellData"].as_object());
    let Some(cells) = cells else {
        return vec![];
    };
    let mut rows: Vec<(u64, &Map<_, _>)> = (cells.iter())
        .filter_map(|(at, row)| Some((at.parse().ok()?, row.as_object()?)))
        .collect();
    rows.sort_by_key(|(at, _)| *at);
    let rows = rows.into_iter().map(|(_, row)| {
        ["0", "1", "2", "3"].map(|column| match row.get(column).map(|cell| &cell["v"]) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(value)) => number(value.as_f64().unwrap_or_default(), 3),
            Some(Value::Bool(value)) => value.to_string(),
            _ => String::new(),
        })
    });
    rows.filter(|row| row.iter().any(|cell| !cell.is_empty()))
        .collect()
}

/// Where a draft is read: its file, with what it changes in it.
pub fn compared(draft: &Change) -> Route {
    Route::of(["file", &draft.target_id]).with("compareChange", draft.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_first_line_is_plain_words() {
        for (answer, line) in [
            ("\n\n## The report is *ready*.\nMore", "The report is ready"),
            (
                "1. See [the draft](https://a.example/b) now",
                "See the draft now",
            ),
            (
                "- ![Chart](x.png) of **March** and `B2`",
                "Chart of March and B2",
            ),
            ("2 * 3 = 6", "2 * 3 = 6"),
            ("Wait...", "Wait..."),
            ("#tag stays", "#tag stays"),
            (
                "\u{5df2}\u{5199}\u{597d}\u{3002}",
                "\u{5df2}\u{5199}\u{597d}",
            ),
            ("[ ] open", "[ ] open"),
            ("", ""),
        ] {
            assert_eq!(first_line(answer), line, "{answer}");
        }
    }

    fn change(id: &str, status: &str, target: &str, at: (f64, f64)) -> Change {
        Change {
            id: id.into(),
            status: status.into(),
            target_id: target.into(),
            worktree_id: Some("w".into()),
            can_undo: true,
            created_at: at.0,
            updated_at: at.1,
            ..Default::default()
        }
    }
    fn turn(id: &str, state: &str, answer: &str, at: (f64, f64)) -> Turn {
        Turn {
            id: id.into(),
            state: state.into(),
            prompt: "Do it.".into(),
            answer: answer.into(),
            started_at: at.0,
            ended_at: Some(at.1),
            ..Default::default()
        }
    }
    fn record(id: &str, at: f64, step: &Value) -> Record {
        let all = json!({ "id": id, "startedAt": at, "endedAt": at + 1., "steps": [step] });
        serde_json::from_value(all).unwrap()
    }
    fn deeds(work: &Work, items: &[Change], edits: &[DirectEdit]) -> Vec<Deed> {
        let said = Said {
            action: &|id, _| id.to_owned(),
            about: &|action, name| format!("{action}: {name}"),
        };
        deeds_of(work, items, edits, 100., &said)
    }

    #[test]
    fn a_task_is_told_with_its_ways_back() {
        let step = json!({
            "operation": "o1", "at": 210., "capability": "todos.item.create", "outcome": "done",
            "acts": [{ "act": "create" }], "undo": { "available": true },
            "resource": { "type": "todos.todo", "id": "t1", "name": "Call them" },
        });
        let mut work = Work {
            turns: vec![
                turn("old", "done", "Before", (50., 60.)),
                turn("r1", "done", "Added it.", (200., 220.)),
                turn("r2", "failed", "", (300., 310.)),
                turn("r3", "running", "", (400., 410.)),
            ],
            tasks: vec![
                record("copilot.run:r1", 200., &step),
                record("talk", 250., &step),
            ],
        };
        let found = deeds(&work, &[], &[]);
        let told: Vec<_> = found.iter().map(|deed| (&*deed.id, &*deed.text)).collect();
        let talked = "todos.item.create: Call them";
        assert_eq!(
            told,
            [("r1", "Added it"), ("talk", talked), ("r2", "Do it")]
        );
        assert_eq!(found[0].ways, [Way::Operation("o1".into())]);
        assert_eq!(found[0].route, Some(Route::of(["tasks", "item", "t1"])));
        assert!(found[2].failed && found[2].ways.is_empty());

        // Taken back, it offers no way back and says so.
        work.tasks[0].steps[0].undo = Undo {
            available: false,
            undone_at: Some(230.),
        };
        let found = deeds(&work, &[], &[]);
        assert!(found[0].undone && found[0].ways.is_empty());
    }

    #[test]
    fn a_draft_belongs_to_the_task_that_brought_it() {
        let work = Work {
            turns: vec![turn("r1", "done", "Drafted", (200., 220.))],
            tasks: vec![],
        };
        let mut left = change("c1", "pending", "f1", (210., 215.));
        assert_eq!(
            deeds(&work, &[left.clone()], &[])[0].waits,
            Some(Kind::Draft)
        );
        left.worktree_id = None;
        assert_eq!(
            deeds(&work, &[left.clone()], &[])[0].waits,
            Some(Kind::Wish)
        );
        (left.created_at, left.updated_at) = (9000., 9000.);
        assert_eq!(deeds(&work, &[left], &[])[0].waits, None);
    }

    #[test]
    fn an_edit_is_told_once() {
        let edit = DirectEdit {
            id: "e1".into(),
            file_id: "f1".into(),
            file_name: Some("Plan".into()),
            capability: "office.doc.edit".into(),
            can_undo: true,
            created_at: 205.,
            ..Default::default()
        };
        let step = json!({
            "operation": "o1", "at": 210., "capability": "office.doc.edit", "outcome": "done",
            "acts": [{ "act": "update" }], "resource": { "type": "drive.file", "id": "f1" },
        });
        let mut work = Work {
            turns: vec![turn("r1", "done", "Edited", (200., 220.))],
            tasks: vec![record("copilot.run:r1", 200., &step)],
        };
        let way = [Way::Change("e1".into(), "direct_edit")];
        let found = deeds(&work, &[], std::slice::from_ref(&edit));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].ways, way);
        work.tasks.clear();
        let found = deeds(&work, &[], &[edit]);
        assert_eq!(found[0].text, "office.doc.edit: Plan");
        assert_eq!(found[0].ways, way);
    }

    #[test]
    fn an_accepted_draft_can_be_taken_back() {
        let step = json!({
            "operation": "o1", "at": 210., "outcome": "done", "acts": [{ "act": "update" }],
            "resource": { "type": "drive.file", "id": "f1" },
        });
        let work = Work {
            turns: vec![turn("r1", "done", "Drafted", (200., 220.))],
            tasks: vec![record("copilot.run:r1", 200., &step)],
        };
        let mut taken = change("c1", "confirmed", "f1", (205., 400.));
        let found = deeds(&work, &[taken.clone()], &[]);
        assert_eq!(found[0].ways, [Way::Change("c1".into(), "pending_change")]);
        taken.undone_at = Some(500.);
        let found = deeds(&work, &[taken], &[]);
        assert!(found[0].undone && found[0].ways.is_empty());
    }

    #[test]
    fn only_what_the_own_agent_brings_is_shown() {
        let mut one = change("c1", "pending", "f1", (0., 0.));
        assert!(!is_own(&one, "a1"), "nobody says who wrote it");
        one.provenance.source_label = Some("Orbit".into());
        assert!(is_own(&one, "a1"));
        one.provenance.source_kind = Some("chat.message".into());
        assert!(!is_own(&one, "a1"));
        one.provenance.source_id = Some("agent:a1".into());
        assert!(is_own(&one, "a1") && !is_own(&one, "a2"));
    }

    #[test]
    fn what_is_new_in_a_text_is_marked() {
        let text = |text: &str| json!({ "body": { "dataStream": text } });
        let (old, new) = (text("One\rTwo\r\n"), text("One\rNew\u{b}\rTwo\r\r\n"));
        let line = |text: &str, fresh| (text.to_owned(), fresh);
        let found = Excerpt::of(Some(&old), Some(&new));
        let lines = [line("One", false), line("New", true), line("Two", false)];
        assert_eq!(found.lines, lines);
        let found = Excerpt::of(None, Some(&new));
        assert!(found.lines.iter().all(|(_, fresh)| !fresh), "all is new");
        assert!(Excerpt::of(None, None).is_empty());

        // What changed far below comes with the line before it.
        let long: Vec<_> = (0..20).map(|at| format!("Line {at}")).collect();
        let changed = long.join("\r").replace("Line 12", "Better");
        let found = Excerpt::of(Some(&text(&long.join("\r"))), Some(&text(&changed)));
        assert_eq!(found.lines.len(), 8);
        assert_eq!(found.lines[0], line("Line 11", false));
        assert_eq!(found.lines[1], line("Better", true));
    }

    #[test]
    fn rows_keep_the_columns_that_say_something() {
        let sheet = |sum: f64| {
            json!({ "sheetOrder": ["s"], "sheets": { "s": { "cellData": {
                "10": { "0": { "v": "Total" }, "2": { "v": sum } },
                "2": { "0": { "v": "Item" }, "2": { "v": "Sum" } },
                "3": { "5": { "v": "far" } },
            } } } })
        };
        let found = Excerpt::of(Some(&sheet(10.)), Some(&sheet(1234.5)));
        let row = |one: &str, two: &str| vec![one.to_owned(), two.to_owned()];
        let rows = [(row("Item", "Sum"), false), (row("Total", "1,234.5"), true)];
        assert_eq!(found.rows, rows);
    }

    #[test]
    fn a_draft_opens_in_its_file() {
        let draft = change("c1", "pending", "f1", (1., 1.));
        assert_eq!(compared(&draft).to_string(), "#/file/f1?compareChange=c1");
    }
}
