//! What a page of the workspace leaves with the client over a line of its own: the changes a person made and the
//! workspace does not have yet, and those it has said since. Nothing that hangs on its way to the workspace can hold this
//! line up. The other side is `modules/office/client/client-store.ts`, and what they say to each other is in
//! `platform/core/src/client-line.ts`.
//!
//! A record of unsent changes is one page's alone, for as long as that page is there. Two windows with the same document
//! would otherwise send the same changes twice.

use super::{Gate, documents, http::Question, lock};
use crate::store::UNSENT;
use serde::{Deserialize, Serialize, de::IgnoredAny};
use serde_json::value::RawValue;
use std::{
    collections::HashMap,
    io::{self, Write},
    net::TcpStream,
    sync::Mutex,
};
use tungstenite::{
    Message, WebSocket,
    handshake::derive_accept_key,
    protocol::{Role, WebSocketConfig},
};

#[derive(Default)]
pub(super) struct Pages {
    /// The lines of the pages that are there. One that loads itself again has two for a moment.
    lines: Mutex<HashMap<String, usize>>,
    /// Which of them has which record.
    owners: Mutex<HashMap<String, String>>,
}
impl Pages {
    fn begins(&self, page: &str) {
        *lock(&self.lines).entry(page.to_owned()).or_default() += 1;
    }
    fn ends(&self, page: &str) {
        let mut lines = lock(&self.lines);
        match lines.get_mut(page) {
            Some(more @ 2..) => *more -= 1,
            Some(_) => {
                lines.remove(page);
                drop(lines);
                self.gone(page);
            }
            None => {}
        }
    }
    /// What it leaves waiting is the next one's at once.
    pub fn gone(&self, page: &str) {
        lock(&self.lines).remove(page);
        self.lets_go(page);
    }
    /// Its records are free, and its line stays.
    pub fn lets_go(&self, page: &str) {
        lock(&self.owners).retain(|_, owner| owner != page);
    }
    fn is_open(&self, page: &str) -> bool {
        lock(&self.lines).contains_key(page)
    }
    /// Whether a page may have this place: it has it, or nobody who is still there does.
    fn is_free(&self, owners: &HashMap<String, String>, slot: &str, page: &str) -> bool {
        let owner = owners.get(slot);
        owner.is_none_or(|owner| owner == page || !self.is_open(owner))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    n: u64,
    take: Option<String>,
    more: Option<String>,
    changes: Vec<Change>,
    unsent: Vec<Record>,
}
/// One change the workspace said, as it said it.
#[derive(Deserialize)]
struct Change {
    unit: String,
    revision: i64,
    change: Box<RawValue>,
}
/// What waits in one place. None takes it away.
#[derive(Deserialize)]
struct Record {
    slot: String,
    record: Option<Box<RawValue>>,
}
#[derive(Default, Serialize)]
struct Answer {
    n: u64,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    slot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    record: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    more: Option<bool>,
}

impl Gate {
    /// A page's own line.
    pub(super) fn line(&self, stream: &TcpStream, asked: &Question) -> io::Result<()> {
        let accept = derive_accept_key(
            asked
                .header("Sec-WebSocket-Key")
                .unwrap_or_default()
                .as_bytes(),
        );
        let head = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        { stream }.write_all(head.as_bytes())?;
        let page = asked.value("client").unwrap_or_default();
        // A large paste is one message, larger than what a server allows a stranger.
        let any = WebSocketConfig::default()
            .max_frame_size(None)
            .max_message_size(None);
        let mut line = WebSocket::from_raw_socket(stream.try_clone()?, Role::Server, Some(any));
        self.0.pages.begins(&page);
        while let Ok(message) = line.read() {
            let Message::Text(text) = message else {
                continue;
            };
            let answer = match serde_json::from_str(&text) {
                Ok(said) => self.heed(&page, said),
                Err(_) => break,
            };
            let answer = serde_json::to_string(&answer).expect("an answer is plain data");
            if line.send(Message::text(answer)).is_err() {
                break;
            }
        }
        self.0.pages.ends(&page);
        Ok(())
    }

    fn heed(&self, page: &str, said: Said) -> Answer {
        let mut answer = Answer {
            n: said.n,
            ..Answer::default()
        };
        if let Some(unit) = &said.take {
            let (slot, record) = self.take(page, unit);
            (answer.ok, answer.slot, answer.record) = (true, Some(slot), record);
            return answer;
        }
        if let Some(unit) = &said.more {
            (answer.ok, answer.more) = (true, Some(self.is_more(unit)));
            return answer;
        }
        // What the workspace has first: what waited until then is taken away only after it.
        for Change {
            unit,
            revision,
            change,
        } in &said.changes
        {
            self.heard_change(unit, *revision, change.get());
        }
        answer.ok = true;
        for one in &said.unsent {
            answer.ok &= self.keep_record(page, one);
        }
        answer
    }

    /// The page's place for a document and what waits there: its own where something does, or one that no living page has
    /// any more, or an empty one beside what another page has.
    fn take(&self, page: &str, unit: &str) -> (String, Option<Box<RawValue>>) {
        let pages = &self.0.pages;
        let mut owners = lock(&pages.owners);
        let own = owners.iter();
        let own = own.filter(|(slot, owner)| *owner == page && is_of(slot, unit));
        let own = own.map(|(slot, _)| slot.clone()).next();
        if let Some(slot) = &own
            && let Some(record) = self.record(slot)
        {
            return (slot.clone(), Some(record));
        }
        let left = self.slots(unit).into_iter();
        let left = { left }.find(|slot| pages.is_free(&owners, slot, page));
        let slot = left.or(own).unwrap_or_else(|| {
            if pages.is_free(&owners, unit, page) {
                unit.to_owned()
            } else {
                format!("{unit}#{page}")
            }
        });
        owners.retain(|slot, owner| owner != page || !is_of(slot, unit));
        owners.insert(slot.clone(), page.to_owned());
        let record = self.record(&slot);
        (slot, record)
    }
    /// Whether something else waits for this document that no living page has, as one of two windows that had it open
    /// when the computer went down left it.
    fn is_more(&self, unit: &str) -> bool {
        let pages = &self.0.pages;
        let owners = lock(&pages.owners);
        let mut slots = self.slots(unit).into_iter();
        slots.any(|slot| pages.is_free(&owners, &slot, ""))
    }
    /// Answers whether it is on the computer now.
    fn keep_record(&self, page: &str, one: &Record) -> bool {
        let mut slot = one.slot.clone();
        {
            let mut owners = lock(&self.0.pages.owners);
            // Its line broke, and another page took the place meanwhile.
            if !self.0.pages.is_free(&owners, &slot, page) {
                slot = format!("{}#{page}", unit_of(&slot));
            }
            owners.insert(slot.clone(), page.to_owned());
        }
        let (store, account) = (self.0.kept.store(), self.0.kept.account());
        let name = name_of(&slot);
        match &one.record {
            // A record in which nothing waits is none: whoever takes it would pass over the one that has something.
            Some(record) if waits(record.get()) => {
                store.keep_own_text(account, &name, record.get())
            }
            _ => {
                store.drop_own(account, &name);
                true
            }
        }
    }

    /// The documents for which something waits that no living page has: they were closed before it was sent.
    pub fn left_waiting(&self) -> Vec<String> {
        let names = self.0.kept.store().owned(self.0.kept.account(), OFFICE);
        let pages = &self.0.pages;
        let owners = lock(&pages.owners);
        let slots = names.iter().filter_map(|name| name.strip_prefix(OFFICE));
        let left = slots.filter(|slot| pages.is_free(&owners, slot, ""));
        let mut units: Vec<_> = left.map(|slot| unit_of(slot).to_owned()).collect();
        units.dedup();
        units
    }
    /// Whether anything waits for a document, whoever has it.
    pub fn waits_for(&self, unit: &str) -> bool {
        !self.slots(unit).is_empty()
    }

    /// Where something waits for a document.
    fn slots(&self, unit: &str) -> Vec<String> {
        let own = name_of(unit);
        let names = self.0.kept.store().owned(self.0.kept.account(), &own);
        let slots = names.iter().filter_map(|name| name.strip_prefix(OFFICE));
        let of_it = slots.filter(|slot| is_of(slot, unit));
        of_it.map(str::to_owned).collect()
    }
    fn record(&self, slot: &str) -> Option<Box<RawValue>> {
        let (store, account) = (self.0.kept.store(), self.0.kept.account());
        RawValue::from_string(store.own_text(account, &name_of(slot))?).ok()
    }
    /// A change as the workspace said it, for a document whose content is here.
    fn heard_change(&self, unit: &str, revision: i64, change: &str) {
        let (store, account) = (self.0.kept.store(), self.0.kept.account());
        if store.has(account, &documents::content(unit)) {
            let name = documents::change(unit, revision);
            store.keep_bytes(account, &name, change.as_bytes());
        }
    }
}

const OFFICE: &str = "unsent/office/";
fn name_of(slot: &str) -> String {
    debug_assert!(OFFICE.starts_with(UNSENT));
    format!("{OFFICE}{slot}")
}
fn unit_of(slot: &str) -> &str {
    slot.split_once('#').map_or(slot, |(unit, _)| unit)
}
/// Whether a place is one of this document's.
fn is_of(slot: &str, unit: &str) -> bool {
    let rest = slot.strip_prefix(unit);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('#'))
}
/// Whether something of a document waits to be sent, for whoever would no longer look here.
pub fn is_waiting(store: &crate::Store, account: &str) -> bool {
    !store.owned(account, OFFICE).is_empty()
}

/// Whether anything in a record still waits: its shape is the editor's (`IUnitCacheData`).
fn waits(record: &str) -> bool {
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Waiting {
        mutations: Vec<IgnoredAny>,
        awaiting_changeset: Option<IgnoredAny>,
    }
    let record: Waiting = serde_json::from_str(record).unwrap_or_default();
    !record.mutations.is_empty() || record.awaiting_changeset.is_some()
}

#[cfg(test)]
mod tests {
    use super::waits;

    #[test]
    fn a_record_in_which_nothing_waits_is_none() {
        assert!(!waits(
            r#"{"unitID":"a","rev":4,"mutations":[],"awaitingChangeset":null}"#
        ));
        assert!(waits(r#"{"mutations":[{"id":"x"}]}"#));
        assert!(waits(
            r#"{"mutations":[],"awaitingChangeset":{"revision":3}}"#
        ));
    }
}
