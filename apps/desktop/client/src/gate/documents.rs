//! The content of the editors' documents. The client keeps what it was last given with every change since. When one is
//! opened, it asks the workspace which version it has and takes no more than is missing.

use super::{
    Gate, PATIENCE,
    http::{Question, Reply},
    waited,
};
use crate::Store;
use serde::Deserialize;
use serde_json::{json, value::RawValue};
use std::{collections::BTreeMap, time::Duration};

/// A document that is more changes than this behind is taken anew: that is less to fetch and faster to open.
const FAR: i64 = 1000;
/// So many changes that lie one by one are put into the content they belong to.
const LOOSE: usize = 200;
/// How long the workspace has for a whole document, where an older one is here.
const LONG: Duration = Duration::from_secs(30);
/// A document that went back to an earlier version is another one from there on, and no change leads to it.
const BACK: &str = "univer.mutation.revert-version";
const VERSION: &str = "/workspace-api/capabilities/office.version.current";

/// Everything that is kept of a file for its editor is under names that begin so.
pub(crate) fn names_of(file: &str) -> String {
    format!("document {file} ")
}
/// Linux follows when its view was tried with it.
pub const OFFERED: bool = cfg!(any(target_os = "macos", windows));
const CHOICE: &str = "documents.keep";

/// Whether the documents that a person opens stay on this computer, as they chose for it.
pub fn keeps_documents(store: &Store) -> bool {
    store.choice(CHOICE).unwrap_or(true)
}
/// Turns that on or off. What was kept goes at once, and what was not sent yet stays until it is.
pub fn keep_documents(on: bool, store: &Store, account: &str) {
    store.choose(CHOICE, &on);
    if !on {
        store.drop_answers(account, "document ");
    }
}
pub(super) fn content(unit: &str) -> String {
    names_of(unit) + "content"
}
/// An uploaded file as it is.
pub(super) fn whole(file: &str) -> String {
    names_of(file) + "whole"
}
pub(super) fn change(unit: &str, revision: i64) -> String {
    format!("{}{revision:012}", changes(unit))
}
fn changes(unit: &str) -> String {
    names_of(unit) + "change "
}

/// A change by its number. What it does stays as the workspace wrote it.
#[derive(Deserialize)]
struct Numbered {
    #[serde(default)]
    revision: i64,
    #[serde(default)]
    mutations: Vec<Mutation>,
}
#[derive(Deserialize)]
struct Mutation {
    #[serde(default)]
    id: String,
}
impl Numbered {
    fn of(change: &RawValue) -> Option<Self> {
        serde_json::from_str(change.get()).ok()
    }
}

/// A document as the workspace answers it: a snapshot, and the changes since.
struct Document {
    rest: BTreeMap<String, Box<RawValue>>,
    /// The version of the snapshot.
    base: i64,
    changes: Vec<Box<RawValue>>,
    /// How many of them lie one by one.
    loose: usize,
}
impl Document {
    fn read(text: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        struct Snapshot {
            rev: i64,
        }
        let mut rest: BTreeMap<String, Box<RawValue>> = serde_json::from_slice(text).ok()?;
        let snapshot: Snapshot = serde_json::from_str(rest.get("snapshot")?.get()).ok()?;
        let changes = rest.remove("changesets");
        let changes = changes.and_then(|all| serde_json::from_str(all.get()).ok());
        Some(Self {
            rest,
            base: snapshot.rev,
            changes: changes.unwrap_or_default(),
            loose: 0,
        })
    }
    fn head(&self) -> i64 {
        self.base + self.changes.len() as i64
    }
    /// Whether that version can be made of what is here.
    fn reaches(&self, want: i64) -> bool {
        want == 0 || (self.base..=self.head()).contains(&want)
    }
    /// Adds what follows without a gap, and says how many that were.
    fn add(&mut self, changes: impl IntoIterator<Item = Box<RawValue>>) -> usize {
        let before = self.changes.len();
        for change in changes {
            if Numbered::of(&change).is_some_and(|one| one.revision == self.head() + 1) {
                self.changes.push(change);
            }
        }
        self.changes.len() - before
    }
    /// As it was at a version, or as it is now.
    fn text(mut self, at: i64) -> Vec<u8> {
        if at != 0 {
            self.changes.truncate((at - self.base).max(0) as usize);
        }
        let changes = serde_json::value::to_raw_value(&self.changes).expect("they were JSON");
        self.rest.insert("changesets".into(), changes);
        serde_json::to_vec(&self.rest).expect("it was JSON")
    }
}

/// What to do about a document that is here from `base` to `head` when a page asks for the version `want`, where 0 is
/// the newest. `there` is the workspace's version, where it said one.
#[derive(Debug, PartialEq)]
enum Plan {
    Give,
    FetchMissing,
    TakeAnew,
}
fn plan(base: i64, head: i64, there: Option<i64>, want: i64) -> Plan {
    let is_here = want != 0 && (base..=head).contains(&want);
    match there {
        _ if want != 0 && want < base => Plan::TakeAnew,
        // It went back, as after a backup was put in place: what is here is of another history.
        Some(there) if there < head => Plan::TakeAnew,
        _ if is_here => Plan::Give,
        Some(there) if there == head => Plan::Give,
        Some(there) if there - base > FAR => Plan::TakeAnew,
        _ => Plan::FetchMissing,
    }
}

impl Gate {
    pub(super) fn document(&self, asked: &Question, kind: &str, unit: &str, want: i64) -> Reply {
        let Some(mut kept) = self.kept_document(unit) else {
            return self.take_anew(asked, unit, want, None);
        };
        if !self.0.reach.answers() {
            return match kept.reaches(want) {
                true => Reply::json(kept.text(want)),
                false => Reply::only(503),
            };
        }
        let there = match self.version(unit) {
            Ok(there) => there,
            // The workspace says why, in the words the editor knows. Nothing of the document stays.
            Err(()) => return self.forget_and_fetch(asked, unit, want),
        };
        match plan(kept.base, kept.head(), there, want) {
            Plan::Give => {}
            Plan::TakeAnew => return self.take_anew(asked, unit, want, Some(kept)),
            Plan::FetchMissing => match self.missing(kind, unit, kept.head()) {
                Missing::Changes(changes) => {
                    let begins = kept.changes.len();
                    kept.loose += kept.add(changes);
                    let (store, account) = (self.0.kept.store(), self.0.kept.account());
                    for (at, one) in kept.changes[begins..].iter().enumerate() {
                        let name = change(unit, kept.base + (begins + at) as i64 + 1);
                        store.keep_bytes(account, &name, one.get().as_bytes());
                    }
                }
                Missing::Forget => return self.forget_and_fetch(asked, unit, want),
                Missing::Lost => {}
                Missing::Anew => return self.take_anew(asked, unit, want, Some(kept)),
            },
        }
        if !kept.reaches(want) {
            return self.take_anew(asked, unit, want, None);
        }
        let loose = kept.loose;
        let text = kept.text(want);
        if want == 0 && loose >= LOOSE {
            self.keep_document(unit, &text);
        }
        Reply::json(text)
    }

    /// Losing connectivity on the next request must never bring a refused copy back.
    fn forget_and_fetch(&self, asked: &Question, unit: &str, want: i64) -> Reply {
        self.0.kept.drop_content(unit);
        self.take_anew(asked, unit, want, None)
    }

    /// The document as the workspace has it, and what is here where nothing answers.
    fn take_anew(&self, asked: &Question, unit: &str, want: i64, kept: Option<Document>) -> Reply {
        let patience = kept.is_some().then_some(LONG);
        let Ok(reply) = self.ask(asked, patience, true) else {
            return match kept {
                Some(kept) if want == 0 => Reply::json(kept.text(0)),
                _ => Reply::only(503),
            };
        };
        if !reply.is_good() {
            // Another moment may do. What was refused is gone for this person.
            if (400..500).contains(&reply.status) && !waited(reply.status) {
                self.0.kept.drop_content(unit);
            }
        } else if !super::may_keep(&reply) {
            self.0.kept.drop_content(unit);
        } else if want == 0
            && keeps_documents(self.0.kept.store())
            && let Some(bytes) = reply.decoded()
        {
            self.keep_document(unit, &bytes);
        }
        reply
    }

    /// The workspace's version of a document: none where it does not say, and an error where it refuses.
    fn version(&self, unit: &str) -> Result<Option<i64>, ()> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Current {
            native_revision: Option<i64>,
        }
        let asked = Question {
            method: "POST".into(),
            path: VERSION.into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: json!({ "id": unit }).to_string().into_bytes(),
        };
        let Ok(reply) = self.ask(&asked, Some(PATIENCE), true) else {
            return Ok(None);
        };
        if [401, 403, 404, 410].contains(&reply.status) {
            return Err(());
        }
        let current: Option<Current> = reply
            .decoded()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Ok(current.and_then(|current| current.native_revision))
    }

    fn missing(&self, kind: &str, unit: &str, from: i64) -> Missing {
        #[derive(Deserialize)]
        struct News {
            #[serde(default)]
            changesets: Vec<Box<RawValue>>,
        }
        let asked = Question {
            method: "GET".into(),
            path: format!(
                "/universer-api/snapshot/{kind}/unit/{unit}/fetchmissing?from={from}&to=0"
            ),
            headers: vec![],
            body: vec![],
        };
        let Ok(reply) = self.ask(&asked, Some(PATIENCE), true) else {
            return Missing::Lost;
        };
        if [401, 403, 404, 410].contains(&reply.status)
            || (reply.is_good() && !super::may_keep(&reply))
        {
            return Missing::Forget;
        }
        let news: Option<News> = reply
            .decoded()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        match news.filter(|_| reply.is_good()) {
            Some(news) if !news.changesets.iter().any(|one| goes_back(one)) => {
                Missing::Changes(news.changesets)
            }
            _ => Missing::Anew,
        }
    }

    fn kept_document(&self, unit: &str) -> Option<Document> {
        let (store, account) = (self.0.kept.store(), self.0.kept.account());
        let mut document = Document::read(&store.bytes(account, &content(unit))?)?;
        let loose = store.every(account, &changes(unit)).into_iter();
        let loose = loose.filter_map(|text| {
            let text = String::from_utf8(text).ok()?;
            RawValue::from_string(text).ok()
        });
        document.loose = document.add(loose);
        Some(document)
    }
    fn keep_document(&self, unit: &str, text: &[u8]) {
        if !keeps_documents(self.0.kept.store()) {
            return;
        }
        let (store, account) = (self.0.kept.store(), self.0.kept.account());
        store.keep_bytes(account, &content(unit), text);
        store.drop_answers(account, &changes(unit));
    }
    /// Whether what a file holds is here, to be opened without the workspace.
    pub fn has(&self, file: &str) -> bool {
        let (store, account) = (self.0.kept.store(), self.0.kept.account());
        [content(file), whole(file)]
            .iter()
            .any(|name| store.has(account, name))
    }
}

enum Missing {
    /// Access or permission to keep a copy has been revoked.
    Forget,
    Changes(Vec<Box<RawValue>>),
    /// Nothing answered.
    Lost,
    /// It is better taken as a whole.
    Anew,
}

fn goes_back(change: &RawValue) -> bool {
    let of = Numbered::of(change);
    of.is_none_or(|one| one.mutations.iter().any(|mutation| mutation.id == BACK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_says_what_is_fetched() {
        // Here from 100 to 120.
        let now = |there| plan(100, 120, there, 0);
        assert_eq!(now(Some(120)), Plan::Give);
        assert_eq!(now(Some(123)), Plan::FetchMissing);
        assert_eq!(now(Some(100 + FAR)), Plan::FetchMissing);
        assert_eq!(now(Some(101 + FAR)), Plan::TakeAnew);
        // After a backup was put in place.
        assert_eq!(now(Some(119)), Plan::TakeAnew);
        // An older workspace does not say its version.
        assert_eq!(now(None), Plan::FetchMissing);

        // What waits to be sent was made at a version of its own.
        let at = |want, there| plan(100, 120, Some(there), want);
        assert_eq!(at(110, 120), Plan::Give);
        assert_eq!(at(110, 100_000), Plan::Give);
        assert_eq!(at(90, 120), Plan::TakeAnew);
        assert_eq!(at(125, 130), Plan::FetchMissing);
        assert_eq!(at(110, 105), Plan::TakeAnew);
    }

    fn raw(text: &str) -> Box<RawValue> {
        RawValue::from_string(text.to_owned()).unwrap()
    }

    #[test]
    fn a_document_grows_by_what_follows() {
        let text =
            br#"{"error":{"code":1},"snapshot":{"rev":4,"x":[1]},"changesets":[{"revision":5}]}"#;
        let mut document = Document::read(text).unwrap();
        assert_eq!((document.base, document.head()), (4, 5));
        let added = document.add([
            raw(r#"{"revision":5}"#),
            raw(r#"{"revision":6,"mutations":[{"id":"a"}]}"#),
            raw(r#"{"revision":8}"#),
        ]);
        assert_eq!((added, document.head()), (1, 6));
        let at = Document::read(&document.text(5)).unwrap();
        assert_eq!((at.base, at.head()), (4, 5));
        assert!(at.rest.contains_key("error"));
    }

    #[test]
    fn a_document_that_went_back_is_taken_anew() {
        let back = format!(r#"{{"revision":7,"mutations":[{{"id":"{BACK}"}}]}}"#);
        assert!(goes_back(&raw(&back)));
        assert!(!goes_back(&raw(
            r#"{"revision":7,"mutations":[{"id":"a"}]}"#
        )));
    }
}
