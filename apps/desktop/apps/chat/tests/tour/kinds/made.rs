//! What the messages of a walk lead to: files, events, meetings, tasks and the rest, called like the room they are for.

use crate::{Sample, ask};
use ows_client::{Api, transfer};
use ows_ui::tour::Tour;
use serde_json::{Value, json};
use std::{cell::RefCell, path::Path};

/// Makes things as one of the two, and takes away at the end what does not go with the room.
pub struct Maker<'a> {
    pub sample: &'a Sample,
    left: RefCell<Vec<(&'a Api, &'static str, Value)>>,
}
impl<'a> Maker<'a> {
    pub fn new(sample: &'a Sample) -> Self {
        let left = RefCell::default();
        Self { sample, left }
    }
    /// Has something taken away at the end.
    pub fn goes(&self, who: &'a Api, capability: &'static str, input: Value) {
        self.left.borrow_mut().push((who, capability, input));
    }
    pub fn named(&self, what: &str) -> String {
        format!("{what} \u{b7} {}", self.sample.name)
    }
    pub fn address(&self, route: &str) -> String {
        format!("{}/#/{route}", Tour::at().unwrap().0)
    }
    pub fn document(&self, who: &Api, what: &str, kind: &str, more: Value) -> String {
        let mut input = json!({ "kind": kind, "name": self.named(what) });
        for (key, value) in more.as_object().into_iter().flatten() {
            input[key] = value.clone();
        }
        id_of(&ask(who, "office.document.create", input))
    }
    /// Puts a file of the computer into the Drive of one of the two.
    pub fn uploaded(&self, who: &Api, path: &Path) -> String {
        let name = path.file_name().unwrap().to_string_lossy();
        let (stem, end) = name.rsplit_once('.').unwrap();
        let to = transfer::Destination {
            name: Some(format!("{}.{end}", self.named(stem))),
            media_type: transfer::media_type(&name).map(str::to_owned),
            ..Default::default()
        };
        let sent = transfer::upload(who, path, &to, |_, _| true);
        sent.unwrap().expect("the whole file was sent")
    }
    pub fn share(&self, who: &Api, id: &str, with: &str, role: &str) {
        let subject = json!({ "kind": "user", "id": with });
        let input = json!({ "id": id, "subject": subject, "role": role, "notify": false });
        ask(who, "drive.access.grant", input);
    }
    /// Sends files, by their ids.
    pub fn send(&self, who: &Api, text: &str, files: &[&str]) -> Value {
        let input = json!({ "conversation": self.sample.room, "text": text, "files": files });
        ask(who, "chat.message.send", input)
    }
    /// Says something and what it leads to, as a client does: it asks the workspace first what stands behind the links.
    pub fn lead(&self, who: &Api, words: &str, links: &[String]) -> Value {
        let asked = json!({ "urls": links, "conversation": self.sample.room });
        let found = ask(who, "chat.link.resolve", asked);
        let found = found["cards"].as_array().cloned().unwrap_or_default();
        let kept = found.iter().map(|card| {
            let mut link = json!({ "url": card["url"], "ref": card["ref"] });
            if !card["target"].is_null() {
                link["target"] = card["target"].clone();
            }
            link
        });
        let kept: Vec<_> = kept.filter(|link| !link["url"].is_null()).collect();
        let text = format!("{words}\n{}", links.join("\n"));
        let input = json!({ "conversation": self.sample.room, "text": text, "links": kept });
        ask(who, "chat.message.send", input)
    }
}
impl Drop for Maker<'_> {
    fn drop(&mut self) {
        if std::env::var_os("OWS_TOUR_KEEP").is_some() {
            return;
        }
        for (who, capability, input) in self.left.take() {
            let _ = who.call_value(capability, &input);
        }
    }
}
pub fn id_of(made: &Value) -> String {
    made["id"].as_str().expect("what is made has an id").into()
}
