//! A project of a walk's own, made through the workspace's interface: its people, a room, tasks that wait for each
//! other, milestones and rules. The walk takes it away again when it ends.

use std::cell::RefCell;

use ows_client::Api;
use serde_json::{Value, json};

use crate::common::{of_now, workspace};

pub struct Own {
    api: Api,
    pub id: String,
    pub title: String,
    list: String,
    space: String,
    room: Option<String>,
    events: RefCell<Vec<String>>,
}
impl Own {
    pub fn new(words: &str) -> Self {
        let (api, title) = (workspace(), of_now(words));
        let made = api.call_value("projects.project.create", &json!({ "title": title }));
        let made = made.expect("a project");
        let text = |name: &str| made[name].as_str().unwrap_or_default().to_owned();
        Self {
            id: text("id"),
            list: text("scheduleId"),
            space: text("workspaceId"),
            title,
            room: None,
            events: RefCell::default(),
            api,
        }
    }
    pub fn call(&self, id: &str, input: &Value) -> Value {
        let answer = self.api.call_value(id, input);
        answer.unwrap_or_else(|error| panic!("{id}: {error:?}"))
    }
    pub fn read(&self) -> Value {
        self.call("projects.project.get", &json!({ "projectId": self.id }))
    }
    /// A room of the project that everybody in it can write in.
    pub fn room(&mut self, name: &str) -> String {
        let input = json!({ "kind": "space", "people": [], "name": name });
        let room = self.call("chat.conversation.create", &input);
        let id = room["id"].as_str().expect("a room").to_owned();
        let resource = json!({ "workspace": self.space, "type": "chat.conversation", "id": id });
        let input = json!({
            "projectId": self.id, "resource": resource, "bindingRole": "chat_space",
        });
        self.call("projects.project.bind", &input);
        self.room = Some(id.clone());
        id
    }
    /// A task, with what else is known of it.
    pub fn task(&self, title: &str, more: Value) -> String {
        let mut input = json!({ "title": title, "list": self.list, "busy": false });
        for (name, value) in more.as_object().into_iter().flatten() {
            input[name] = value.clone();
        }
        let made = self.call("todos.item.create", &input);
        made["id"].as_str().expect("a task").to_owned()
    }
    /// An event the project is linked to, from one time to another in Shanghai. `again` says how it repeats.
    pub fn event(&self, title: &str, (start, end): (&str, &str), again: Option<&str>) -> String {
        let mut input = json!({ "title": title, "time": {
            "kind": "zoned", "timeZone": "Asia/Shanghai", "start": start, "end": end,
        } });
        if let Some(again) = again {
            input["recurrence"] = again.into();
        }
        let made = self.call("calendar.event.create", &input);
        let id = made["id"].as_str().expect("an event").to_owned();
        self.events.borrow_mut().push(id.clone());
        let resource = json!({ "workspace": self.space, "type": "calendar.event", "id": id });
        let input = json!({
            "projectId": self.id, "resource": resource, "bindingRole": "supporting",
        });
        self.call("projects.project.bind", &input);
        id
    }
    /// Changes the plan as it is now.
    pub fn plan(&self, change: impl FnOnce(&mut Value)) {
        let now = self.read();
        let mut plan = now["plan"].clone();
        if plan.is_null() {
            plan = json!({ "milestones": [], "dependencies": [] });
        }
        change(&mut plan);
        let input = json!({
            "projectId": self.id, "expectedVersion": now["version"], "plan": plan,
        });
        self.call("projects.project.update", &input);
    }
}
/// It goes when the walk ends, also when that fails on the way.
impl Drop for Own {
    fn drop(&mut self) {
        let call = |id: &str, input: Value| self.api.call_value(id, &input).ok();
        let note = json!({ "projectId": self.id, "note": "The walk is over" });
        call("projects.project.archive", note);
        for event in self.events.borrow().iter() {
            call("calendar.event.delete", json!({ "event": event }));
        }
        if let Some(room) = &self.room {
            call("chat.conversation.delete", json!({ "conversation": room }));
        }
        let now = call("projects.project.get", json!({ "projectId": self.id }));
        if let Some(now) = now {
            let input = json!({ "projectId": self.id, "expectedVersion": now["version"] });
            call("projects.project.remove", input);
        }
    }
}
/// The stages and fields a project of a walk has.
pub fn work() -> Value {
    let stage =
        |id: &str, name: &str, color: &str| json!({ "id": id, "name": name, "color": color });
    json!({
        "stages": [
            stage("planned", "Planned", "slate"), stage("active", "In progress", "blue"),
            stage("ready", "Ready", "teal"),
        ],
        "fields": [
            { "id": "points", "name": "Points", "kind": "number", "options": [] },
            { "id": "area", "name": "Area", "kind": "single",
              "options": [stage("web", "Web", "blue"), stage("print", "Print", "pink")] },
        ],
        "rows": [], "views": [],
    })
}
/// A text of the app, as it stands on a button or in a menu.
pub fn text(language: ows_ui::Language, id: &str) -> String {
    let all = match language {
        ows_ui::Language::Chinese => include_str!("../../texts/zh-CN.json"),
        _ => include_str!("../../texts/en.json"),
    };
    let all: Value = serde_json::from_str(all).expect("the texts");
    all[id].as_str().expect("a text").to_owned()
}
