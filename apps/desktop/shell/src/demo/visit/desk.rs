//! A regular Workbench layout. The widgets are owned by the applications and
//! read the same data as their full pages. A rearrangement lasts one visit.
use super::{State, unavailable};
use ows_client::api::Answer;
use serde_json::{Value, json};

pub(super) fn default_desk() -> Value {
    let sizes = ["icon", "small", "medium", "large", "xlarge"];
    let tiles: [(&str, &str, &[&str]); 7] = [
        ("calendar.agenda", "medium", &sizes),
        (
            "projects.progress",
            "small",
            &["icon", "small", "medium", "xlarge"],
        ),
        ("todos.tasks", "small", &sizes[..4]),
        ("drive.recent", "medium", &sizes[1..4]),
        ("chat.messages", "medium", &sizes),
        ("workbench.rhythm", "small", &sizes[1..3]),
        ("mail.inbox", "small", &sizes[..4]),
    ];
    let widgets: Vec<_> = tiles
        .iter()
        .filter(|(id, _, _)| *id != "mail.inbox")
        .map(|(widget, size, _)| json!({"widget":widget,"size":size}))
        .collect();
    let available: Vec<_> = tiles
        .iter()
        .map(|(id, first, sizes)| {
            json!({"id":id,"sizes":sizes,"first":first,"general":*id=="workbench.rhythm",
            "label":id,"description":""})
        })
        .collect();
    json!({"widgets":widgets,"available":available,"backdrop":"dusk","glass":true,
        "templates":[],"version":1,"isDefault":true})
}

impl State {
    pub(super) fn arrange(&mut self, name: &str, input: &Value) -> Answer<Value> {
        let version = self.desk["version"].as_i64().unwrap();
        if input["expectedVersion"] != version {
            return Err(unavailable());
        }
        if name == "workbench.desk.restore" {
            self.desk = default_desk();
        } else {
            let widgets = input["widgets"].as_array().ok_or_else(unavailable)?;
            let mut seen = std::collections::HashSet::new();
            for tile in widgets {
                let id = tile["widget"].as_str().ok_or_else(unavailable)?;
                let valid = self.desk["available"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|entry| {
                        entry["id"] == id
                            && entry["sizes"].as_array().unwrap().contains(&tile["size"])
                    });
                if !valid || !seen.insert(id) {
                    return Err(unavailable());
                }
            }
            if !input["picture"].is_null() {
                return Err(unavailable());
            }
            for field in ["widgets", "backdrop", "glass"] {
                if !input[field].is_null() {
                    self.desk[field] = input[field].clone();
                }
            }
            self.desk["isDefault"] = json!(false);
        }
        self.desk["version"] = json!(version + 1);
        Ok(self.desk.clone())
    }

    pub(super) fn activity(&self, input: &Value) -> Value {
        let mut facts = vec![];
        // Past weeks give the heatmap a history without shipping a history file.
        for day in 1..84 {
            let at = self.started - day * 86_400_000;
            if at < input["from"].as_i64().unwrap_or(0)
                || at >= input["to"].as_i64().unwrap_or(i64::MAX)
            {
                continue;
            }
            // Vary the workload across weeks and leave quiet days between bursts.
            let count = (day * 13 + day * day * 3 + day / 7) % 11;
            for n in 0..(count - 2).max(0) {
                facts.push(json!({"source":"chat","action":"sent","id":format!("day-{day}-{n}"),"at":at+n}));
            }
        }
        for item in &self.tasks {
            if item["state"] == "done" {
                facts.push(json!({"source":"tasks","action":"completed","id":item["id"],"at":self.started}));
            }
        }
        for id in ["brief", "minutes", "budget"] {
            facts.push(json!({"source":"drive","action":"opened","id":id,"at":self.started}));
        }
        if matches!(self.status.as_str(), "approved" | "declined") {
            facts.push(
                json!({"source":"approvals","action":self.status,"id":"budget","at":self.started}),
            );
        }
        json!({"retentionDays":90,"partial":[],"facts":facts})
    }
}
