//! What this computer and the workspace tell each other over a turn: `modules/copilot/contracts/devices.ts`, whose
//! comments are the rules. Only what the client uses is read.

use crate::{Act, Kind, Model, Tool};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

pub const SEEN_ROUTE: &str = "/api/copilot/devices/seen";
pub const WORK_ROUTE: &str = "/api/copilot/devices/work";
/// How often a computer says that it is there, after how long the workspace counts it as gone, and how long the
/// workspace holds a question that has no answer yet.
pub const SEEN: Duration = Duration::from_secs(60);
pub const LOST: Duration = Duration::from_secs(150);
pub const WAIT: u64 = 25;

/// How many messages one exchange holds, and how long a piece, a message, a title, a detail and an error are at most.
/// The workspace counts as JavaScript does.
pub(crate) const MESSAGES: usize = 100;
pub(crate) const PIECE: usize = 16_000;
pub(crate) const WHOLE: usize = 100_000;
pub(crate) const TITLE: usize = 300;
pub(crate) const DETAIL: usize = 4_000;
pub(crate) const ERROR: usize = 1_000;
/// Models of one program that are told, and efforts and speeds of one of them.
const MODELS: usize = 60;
const EFFORTS: usize = 12;
const SPEEDS: usize = 6;

/// Why the workspace did not answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheard {
    /// It was not reached. The same call may work later.
    Offline,
    /// The person's session is over.
    SignedOut,
    /// The key is no longer that of the connection.
    Refused,
    /// There is no such connection any more.
    Gone,
    /// It does not take what it was told.
    Wrong,
}

/// The two routes.
pub trait Desk: Send + Sync {
    fn seen(&self, seen: &Seen) -> Result<SeenAnswer, Unheard>;
    fn work(&self, ask: &WorkAsk) -> Result<WorkAnswer, Unheard>;
}

/// What proves that a call comes from the computer of a connection. It is written into those calls and nowhere else.
#[derive(Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Key(String);

impl Key {
    pub fn new(key: String) -> Self {
        Self(key)
    }
    /// For the call of a capability that takes it.
    pub fn say(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Debug for Key {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("Key(…)")
    }
}

/// Why a program cannot take a turn, as every client of the person shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    SignedOut,
    Missing,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Seen {
    pub id: String,
    pub key: Key,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Whether this client was not tried with that version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub untested: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Value>,
    /// Nothing inside says that all is well again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Option<Trouble>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub leaving: bool,
}
#[derive(Clone, Debug, Default, Deserialize)]
pub struct SeenAnswer {
    #[serde(default)]
    pub tasks: Vec<String>,
    /// What an administrator says of versions now, or nothing at all.
    #[serde(default)]
    pub versions: Vec<Ruling>,
    /// Whether the program runs as in the person's own terminal, so that nothing is to be tried of what holds it.
    #[serde(default)]
    pub terminal: bool,
    /// The administrator does not let the program be used now. Nothing else is said of it then.
    #[serde(default)]
    pub refused: bool,
}

/// An administrator's word on versions of a program: `DeviceVersionRule`. It names one version, or the beginning of
/// several.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ruling {
    pub agent: String,
    pub version: String,
    /// It may do what a tried version may, or it is not used at all.
    pub allow: bool,
}
impl Ruling {
    /// What was said of a version, if anything: the longest that fits decides, and a stop where two are as long.
    pub fn on(rulings: &[Self], kind: Kind, version: &str) -> Option<bool> {
        let fits = rulings.iter().filter(|ruling| {
            let rest = version.strip_prefix(ruling.version.as_str());
            let whole = |rest: &str| rest.is_empty() || rest.starts_with(['.', '+', '-']);
            ruling.agent == kind.id() && rest.is_some_and(whole)
        });
        let longest = fits.max_by_key(|ruling| (ruling.version.len(), !ruling.allow));
        longest.map(|ruling| ruling.allow)
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WorkAsk {
    pub id: String,
    pub key: Key,
    pub task: String,
    /// Left out to claim the turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Numbered<Said>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait: Option<u64>,
}
#[derive(Clone, Debug, Default, Deserialize)]
pub struct WorkAnswer {
    pub work: Option<Work>,
    #[serde(default)]
    pub told: Vec<Numbered<Told>>,
    /// The turn is no longer this computer's. The program is stopped.
    #[serde(default)]
    pub over: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Numbered<T> {
    pub seq: u64,
    pub message: T,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Work {
    pub attempt: String,
    pub purpose: String,
    pub run: Option<String>,
    pub session: Option<String>,
    pub previous: Option<String>,
    pub instructions: String,
    pub history: Vec<Before>,
    pub prompt: String,
    pub material: Option<String>,
    pub images: Vec<Picture>,
    pub tools: Vec<Offered>,
    pub choice: Chosen,
    pub changes: bool,
    pub outside: bool,
    /// It runs as in the person's own terminal, and the two above say nothing.
    pub terminal: bool,
}
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Before {
    pub prompt: String,
    pub answer: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    pub data: String,
    pub mime_type: String,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offered {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub input: Value,
    #[serde(default)]
    pub read_only: bool,
}
impl From<Offered> for Tool {
    fn from(tool: Offered) -> Self {
        Self {
            name: tool.name,
            description: tool.description,
            input: tool.input,
            read_only: tool.read_only,
        }
    }
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Chosen {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub speed: Option<String>,
}

/// From this computer to the workspace, in the order in which it happened.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Said {
    Text {
        message: String,
        delta: String,
    },
    Said {
        message: String,
        text: String,
    },
    Call {
        id: String,
        tool: String,
        input: Value,
    },
    Step {
        id: String,
        kind: Act,
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ended: Option<&'static str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    Ask {
        id: String,
        kind: Act,
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        outside: bool,
    },
    Done {
        state: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
}

/// From the workspace to this computer.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Told {
    Result {
        id: String,
        #[serde(default)]
        text: String,
        #[serde(default, rename = "isError")]
        is_error: bool,
    },
    Answer {
        id: String,
        allow: bool,
    },
    Steer {
        text: String,
    },
    /// Something that a later workspace says.
    #[serde(other)]
    Other,
}

/// The models of a program as the workspace takes them.
pub fn told(models: &[Model]) -> Value {
    let word = |text: &str| cut(text, 200);
    let fits = |model: &&Model| !model.id.is_empty() && model.id.chars().count() <= 200;
    // The one it takes by itself comes first: some have hundreds, and that one is never left out.
    let mut models: Vec<_> = models.iter().filter(fits).collect();
    models.sort_by_key(|model| !model.preset);
    let models = models.into_iter().take(MODELS).map(|model| {
        let mut told = json!({ "id": model.id, "name": match model.name.trim() {
            "" => word(&model.id),
            name => word(name),
        } });
        if !model.efforts.is_empty() {
            told["efforts"] = model.efforts.iter().take(EFFORTS).cloned().collect();
        }
        if let Some(effort) = &model.effort {
            told["effort"] = effort.as_str().into();
        }
        if !model.speeds.is_empty() {
            let speeds = model.speeds.iter().take(SPEEDS);
            let speeds = speeds.map(|(id, name)| json!({ "id": id, "name": word(name) }));
            told["speeds"] = speeds.collect();
        }
        if model.preset {
            told["preset"] = true.into();
        }
        told
    });
    models.collect()
}

/// As much of a text as the workspace takes.
pub(crate) fn cut(text: &str, most: usize) -> String {
    match pieces(text, most) {
        [_, ""] => text.to_owned(),
        _ => pieces(text, most - 1)[0].to_owned() + "\u{2026}",
    }
}

/// A text up to a length, and its rest.
pub(crate) fn pieces(text: &str, most: usize) -> [&str; 2] {
    let mut length = 0;
    let end = text.char_indices().find(|(_, letter)| {
        length += letter.len_utf16();
        length > most
    });
    let (first, rest) = text.split_at(end.map_or(text.len(), |(at, _)| at));
    [first, rest]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_written_as_the_contract_has_it() {
        let ask = WorkAsk {
            id: "c".into(),
            key: Key::new("k".into()),
            task: "t".into(),
            attempt: Some("a".into()),
            said: vec![Numbered {
                seq: 1,
                message: Said::Step {
                    id: "1".into(),
                    kind: Act::Edit,
                    title: "Edit a.txt".into(),
                    ended: Some("done"),
                    detail: None,
                },
            }],
            ..Default::default()
        };
        let said = json!({ "type": "step", "id": "1", "kind": "edit", "title": "Edit a.txt", "ended": "done" });
        assert_eq!(
            serde_json::to_value(&ask).unwrap(),
            json!({ "id": "c", "key": "k", "task": "t", "attempt": "a", "said": [{ "seq": 1, "message": said }] })
        );
        let well = Seen {
            id: "c".into(),
            key: Key::new("k".into()),
            problem: Some(None),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(&well).unwrap(),
            json!({ "id": "c", "key": "k", "problem": null })
        );
    }

    #[test]
    fn what_a_later_workspace_says_is_passed_over() {
        let answer: WorkAnswer = serde_json::from_value(json!({
            "told": [
                { "seq": 1, "message": { "type": "result", "id": "1", "text": "ok", "isError": true } },
                { "seq": 2, "message": { "type": "sing", "song": "x" } },
            ],
            "later": 1,
        }))
        .unwrap();
        assert!(!answer.over);
        assert_eq!(answer.told[1].message, Told::Other);
        assert!(matches!(
            &answer.told[0].message,
            Told::Result { is_error: true, .. }
        ));
    }

    #[test]
    fn models_are_told_within_what_the_workspace_takes() {
        let model = |id: &str| Model {
            id: id.into(),
            name: String::new(),
            efforts: vec!["low".into()],
            effort: Some("low".into()),
            speeds: vec![("fast".into(), "Fast".into())],
            preset: id == "m66",
        };
        let many: Vec<_> = (0..70).map(|at| model(&format!("m{at}"))).collect();
        let said = told(&many);
        assert_eq!(said.as_array().unwrap().len(), 60);
        assert_eq!(
            said[0],
            json!({ "id": "m66", "name": "m66", "efforts": ["low"], "effort": "low", "speeds": [{ "id": "fast", "name": "Fast" }], "preset": true })
        );
        assert_eq!(said[1]["id"], "m0");
        assert!(told(&[model("")]).as_array().unwrap().is_empty());
        assert_eq!(cut("abcd", 3), "ab\u{2026}");
        assert_eq!(cut("abc", 3), "abc");
        // Two for the workspace, though one letter.
        assert_eq!(pieces("a\u{1f600}b", 2), ["a", "\u{1f600}b"]);
    }

    #[test]
    fn a_key_is_in_nothing_that_is_written_for_a_person() {
        let key = Key::new("quince".into());
        let seen = Seen {
            key: key.clone(),
            ..Default::default()
        };
        let ask = WorkAsk {
            key: key.clone(),
            ..Default::default()
        };
        for written in [format!("{key:?}"), format!("{seen:#?}"), format!("{ask:?}")] {
            assert!(!written.contains("quince"), "{written}");
        }
        assert!(serde_json::to_string(&ask).unwrap().contains("quince"));
    }
}
