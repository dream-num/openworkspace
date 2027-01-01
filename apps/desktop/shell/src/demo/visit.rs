//! The demo answers the normal workspace requests in memory. IDs, amounts and relationships
//! are shared by all languages. Mutations invalidate the same readers as a live reconnect.
use super::{Words, files::File};

mod desk;
mod follow;
mod launch;
use jiff::Timestamp;
use ows_client::{
    CallError,
    api::{Answer, Offline, Refused},
    live::Live,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub(super) struct Visit(Arc<Mutex<State>>);

struct State {
    words: Words,
    desk: Value,
    files: Vec<File>,
    unread: bool,
    drafts: Vec<Value>,
    next_draft: u64,
    started: i64,
    people: Vec<Value>,
    messages: Vec<Value>,
    request_post: usize,
    tasks: Vec<Value>,
    status: String,
    tell: Option<Box<dyn FnMut(Live) -> bool + Send>>,
}

fn unavailable() -> CallError {
    CallError::Refused(Box::new(Refused {
        status: 403,
        code: "demo.unavailable".into(),
        ..Default::default()
    }))
}

impl Visit {
    pub fn start(words: Words, cover: super::Header) -> Self {
        let now = Timestamp::now();
        let people = vec![
            json!({"id":"me","name":words.priya,"kind":"person"}),
            json!({"id":"elena","name":words.elena,"kind":"person"}),
            json!({"id":"marcus","name":words.marcus,"kind":"person"}),
        ];
        let mut state = State {
            desk: desk::default_desk(),
            unread: false,
            files: File::launch(&words, cover),
            drafts: vec![],
            next_draft: 1,
            words,
            people,
            started: now.as_millisecond() - 600_000,
            messages: vec![],
            request_post: 0,
            tasks: vec![],
            status: "typing".into(),
            tell: None,
        };
        let s = &state.words;
        for (id, title, done) in [
            ("review", &s.review, false),
            ("slides", &s.confirm, true),
            ("publish", &s.publish, false),
        ] {
            state
                .tasks
                .push(task(id, title, done, &state.people[0], now));
        }
        for (room, person, text, attachment) in [
            ("brief", 1, s.brief_body.clone(), Some("art")),
            ("quote", 2, s.reply.clone(), Some("budget")),
            ("launch", 1, s.ask.clone(), Some("poster")),
            ("launch", 2, s.reply.clone(), None),
            ("launch", 1, s.typing.clone(), None),
        ] {
            let at = state.started + state.messages.len() as i64 * 90_000;
            state.post(room, person, &text, at);
            if let Some(id) = attachment
                && let Some(file) = state.files.iter().find_map(|file| file.attachment(id))
            {
                state.messages.last_mut().unwrap()["files"] = json!([file]);
            }
        }
        state.request_post = state.messages.len() - 1;
        Self(Arc::new(Mutex::new(state)))
    }

    pub(super) fn deliver(&self) {
        let mut state = self.0.lock().unwrap();
        if state.status != "typing" {
            return;
        }
        state.status = "pending".into();
        let at = state.request_post;
        state.messages[at]["text"] = json!(state.words.summary);
        state.messages[at]["sentAt"] = json!(Timestamp::now().as_millisecond());
        state.update_card();
        // A reset only fetches newer messages. Refresh this particular bubble too.
        let message = state.messages[at]["id"].clone();
        if let Some(tell) = state.tell.as_mut() {
            tell(Live::Event(Box::new(ows_client::live::Event {
                id: "arrival".into(),
                kind: "chat.message.edited".into(),
                subject: None,
                actor: "elena".into(),
                time: Timestamp::now().to_string(),
                data: json!({"conversation":"launch","message":message}),
            })));
        }
        state.changed();
    }
}

fn task(id: &str, title: &str, done: bool, owner: &Value, now: Timestamp) -> Value {
    json!({"id":id,"title":title,"list":"work","owner":owner,"createdBy":owner,
        "createdAt":now.to_string(),"updatedAt":now.to_string(),"state":if done {"done"}else{"open"},
        "version":1,"access":"owner","steps":{"total":0,"done":0}})
}

impl State {
    fn post(&mut self, room: &str, sender: usize, text: &str, at: i64) -> Value {
        let position = self.messages.len() + 1;
        let message = json!({"id":format!("post-{position}"),"conversation":room,"position":position,
            "sender":self.people[sender],"sentAt":at,"text":text,"files":[],"mentions":[],"reactions":[]});
        self.messages.push(message.clone());
        message
    }

    fn rooms(&self) -> Vec<Value> {
        let s = &self.words;
        [("launch","group",&s.launch),("quote","direct",&s.marcus),("brief","group",&s.brief)]
            .into_iter().map(|(id,kind,name)| {
                let last = self.messages.iter().rev().find(|m| m["conversation"]==id).unwrap();
                let people = if kind == "direct" {
                    vec![&self.people[0],&self.people[2]]
                } else {
                    self.people.iter().collect()
                };
                json!({"id":id,"kind":kind,"name":name,"people":people,"memberCount":people.len(),
                    "role":"member","pinned":id=="launch","createdAt":self.started,"lastActivityAt":last["sentAt"],
                    "unread":if self.unread && id=="launch" {1} else {0},
                    "readPosition":if self.unread && id=="launch" {json!(last["position"].as_u64().unwrap()-1)} else {last["position"].clone()},"last":{"id":last["id"],"sender":last["sender"],
                    "sentAt":last["sentAt"],"snippet":last["text"]}})
            }).collect()
    }

    fn update_card(&mut self) {
        let s = &self.words;
        let card = json!({"requestId":"budget","title":s.budget,"requesterName":s.elena,
            "summary":format!("{} · USD 4,200",s.launch),"status":self.status,
            "canDecide":self.status=="pending","link":"#/approvals/budget"});
        self.messages[self.request_post]["approvalCard"] = card;
    }

    fn request(&self) -> Value {
        let s = &self.words;
        let pending = self.status == "pending";
        json!({"id":"budget","kind":"template","templateId":"event","templateName":s.launch,
            "subjectRefId":"budget","link":"#/approvals/budget","title":s.budget,"requesterId":"elena","requesterName":s.elena,
            "requester":self.people[1],"status":self.status,"summary":s.summary,"canDecide":pending,
            "actionableStepId":"review","amount":4200,"currency":"USD","createdAt":self.started,
            "updatedAt":self.started,"currentStepLabel":s.review,
            "steps":[{"id":"review","label":s.review,"mode":"any","status":self.status,
                "assignedUsers":[{"userId":"me","name":s.priya}]}],
            "formSchema":{"fields":[{"id":"venue","label":s.venue,"type":"money","currency":"USD"},
                {"id":"stream","label":s.stream,"type":"money","currency":"USD"},
                {"id":"budget","label":s.budget,"type":"money","currency":"USD"}],
                "amountFieldId":"budget","defaultCurrency":"USD"},
            "formValues":{"venue":3200,"stream":1000,"budget":4200}})
    }

    fn changed(&mut self) {
        if let Some(tell) = self.tell.as_mut() {
            tell(Live::Reset);
        }
    }

    fn answer(&mut self, name: &str, input: &Value) -> Answer<Value> {
        let s = &self.words;
        let room = input["conversation"].as_str().unwrap_or_default();
        let now = Timestamp::now();
        let response = match name {
            "/workspace-api/session" => json!({"principal":{"user":self.people[0],"workspace":{
                "id":"team","name":s.company,"role":"member"}},"defaultAvatarStyle":"initials"}),
            "workspace.module.list" => {
                let modules = [
                    "workbench",
                    "minutes",
                    "transcription",
                    "notifications",
                    "chat",
                    "todos",
                    "approvals",
                    "meet",
                    "files",
                    "drive",
                    "calendar",
                    "mail",
                    "projects",
                    "copilot",
                ];
                Value::Array(
                    modules
                        .map(|id| json!({"id": id, "state": "running"}))
                        .into(),
                )
            }
            "localization.preferences.get" => {
                json!({"preferences":{"uiLocale":{"source":"default"},
                "formatLocale":{"source":"default"},"followDevice":{"value":true}}})
            }
            "chat.status.get" => json!({"configured":true,"ready":true,"hasTasks":true}),
            "chat.conversation.list" => Value::Array(self.rooms()),
            "chat.conversation.get" => self
                .rooms()
                .into_iter()
                .find(|r| r["id"] == room)
                .ok_or_else(unavailable)?,
            "chat.message.list" => {
                let messages: Vec<_> = self
                    .messages
                    .iter()
                    .filter(|m| {
                        m["conversation"] == room
                            && input["thread"].is_null()
                            && input["after"]
                                .as_u64()
                                .is_none_or(|after| m["position"].as_u64().unwrap_or(0) > after)
                    })
                    .collect();
                json!({"messages":messages,"older":false,"newer":false,"firstPosition":1})
            }
            "chat.message.get" => self
                .messages
                .iter()
                .find(|m| m["id"] == input["message"])
                .cloned()
                .ok_or_else(unavailable)?,
            "chat.message.send"
                if matches!(room, "launch" | "brief" | "quote") && input["thread"].is_null() =>
            {
                let text = input["text"]
                    .as_str()
                    .filter(|t| !t.trim().is_empty())
                    .ok_or_else(unavailable)?;
                let post = self.post(room, 0, text, now.as_millisecond());
                self.changed();
                post
            }
            "approvals.hub.list" | "approvals.request.list" => {
                let show = match input["view"].as_str() {
                    Some("all") => self.status != "typing",
                    Some("decided_by_me") => {
                        matches!(self.status.as_str(), "approved" | "declined")
                    }
                    Some("awaiting_me") | None => self.status == "pending",
                    _ => false,
                };
                let items: Vec<_> = show.then(|| self.request()).into_iter().collect();
                json!({"items":items,"hasMore":false})
            }
            "approvals.request.get" if input["id"] == "budget" => self.request(),
            "chat.approval.card.decide" | "approvals.request.decide"
                if self.status == "pending" =>
            {
                let matches = if name == "chat.approval.card.decide" {
                    room == "launch" && input["message"] == self.messages[self.request_post]["id"]
                } else {
                    input["id"] == "budget"
                };
                if !matches {
                    return Err(unavailable());
                }
                let decision = input["decision"]
                    .as_str()
                    .filter(|d| matches!(*d, "approved" | "declined"))
                    .ok_or_else(unavailable)?;
                let before = self.percent();
                self.status = decision.into();
                self.tasks[0]["state"] = json!("done");
                self.update_card();
                self.confirm(before, now);
                self.changed();
                self.request()
            }
            "todos.list.list" => {
                json!([{"id":"work","title":s.launch,"owner":self.people[0],"primary":true,"access":"owner","version":1}])
            }
            "todos.item.list" => {
                let items: Vec<_> = self
                    .tasks
                    .iter()
                    .filter(|task| match input["view"].as_str() {
                        Some("done") => task["state"] == "done",
                        Some("open") => task["state"] == "open",
                        _ => true,
                    })
                    .collect();
                json!({"items":items,"timeZone":"UTC"})
            }
            "todos.rules.settings" => json!({"enabled":false,"allowed":false,"version":1}),
            "todos.item.get" => self
                .tasks
                .iter()
                .find(|item| item["id"] == input["item"])
                .cloned()
                .ok_or_else(unavailable)?,
            "todos.item.update" => {
                let item = self
                    .tasks
                    .iter_mut()
                    .find(|item| item["id"] == input["item"])
                    .ok_or_else(unavailable)?;
                for field in ["starred", "title", "notes", "due"] {
                    if let Some(value) = input.get(field) {
                        item[field] = value.clone();
                    }
                }
                let result = item.clone();
                self.changed();
                result
            }
            "todos.item.create" => {
                let title = input["title"].as_str().ok_or_else(unavailable)?;
                let mut item = task(
                    &format!("item-{}", self.tasks.len()),
                    title,
                    false,
                    &self.people[0],
                    now,
                );
                for field in ["starred", "notes", "due"] {
                    if let Some(value) = input.get(field) {
                        item[field] = value.clone();
                    }
                }
                self.tasks.push(item.clone());
                self.changed();
                item
            }
            "todos.item.complete" | "todos.item.reopen" => {
                let item = self
                    .tasks
                    .iter_mut()
                    .find(|item| item["id"] == input["item"])
                    .ok_or_else(unavailable)?;
                let done = name == "todos.item.complete";
                item["state"] = json!(if done { "done" } else { "open" });
                let result = if done {
                    json!({"item":item})
                } else {
                    item.clone()
                };
                self.changed();
                result
            }
            "notifications.notification.count" => json!({"unread":0}),
            "notifications.notification.list" => json!({"notifications":[],"unread":0}),
            "notifications.mention.pending" => {
                json!({"mentions":[],"delaySeconds":60,"at":now.as_millisecond()})
            }
            "rtc.call.ringing" => json!({"invitations":[]}),
            "approvals.template.starters" => json!({"starters":[]}),
            "chat.preference.update" => json!({"pausedUntil":null}),
            "chat.read.mark" => {
                let moved = room == "launch" && self.unread;
                if moved {
                    self.unread = false;
                    self.changed();
                }
                let last = self
                    .messages
                    .iter()
                    .rev()
                    .find(|p| p["conversation"] == room);
                json!({"conversation":room,"position":last.map(|p|&p["position"]),"moved":moved})
            }
            "chat.section.list"
            | "chat.invitation.list"
            | "chat.emoji.list"
            | "organization.department.list" => json!([]),
            "chat.agent.home"
            | "chat.settings.get"
            | "chat.conversation.markRead"
            | "chat.message.read"
            | "chat.policy.get"
            | "chat.style.get"
            | "approvals.template.list"
            | "approvals.category.list"
            | "approvals.delegate.get"
            | "workspace.startpage.get" => json!({}),
            "workbench.desk.get" => self.desk.clone(),
            "workbench.desk.update" | "workbench.desk.restore" => return self.arrange(name, input),
            "workbench.activity.list" => self.activity(input),
            "minutes.summary.propose" => return self.propose(input, now),
            _ => return self.launch(name, input),
        };
        Ok(response)
    }
}

impl Offline for Visit {
    fn file(&self, path: &str) -> Answer<(String, Vec<u8>)> {
        self.0
            .lock()
            .unwrap()
            .files
            .iter()
            .find_map(|file| file.content(path))
            .ok_or_else(unavailable)
    }

    fn answer(&self, name: &str, input: &Value) -> Answer<Value> {
        let mut state = self.0.lock().unwrap();
        let mut answer = state.answer(name, input);
        if let Err(CallError::Refused(reason)) = &mut answer
            && reason.code == "demo.unavailable"
        {
            reason.message = state.words.guidance.title.to_string();
        }
        answer
    }

    fn listen(&self, tell: Box<dyn FnMut(Live) -> bool + Send>) {
        self.0.lock().unwrap().tell = Some(tell);
    }
}
