//! Links, minutes and guided questions refer to the same live tasks.
//! Only the wording comes from the language file. No model is contacted.
use super::{State, task, unavailable};
use jiff::Timestamp;
use ows_client::api::Answer;
use serde_json::{Value, json};

fn link(resource: &str, id: &str, kind: &str, name: &str, url: &str) -> Value {
    json!({"ref":{"workspace":"team","type":resource,"id":id},
        "state":"ok","name":name,"kind":kind,"url":url})
}

impl State {
    pub(super) fn percent(&self) -> usize {
        let done = self.tasks.iter().filter(|t| t["state"] == "done").count();
        (100 * done + self.tasks.len() / 2) / self.tasks.len()
    }

    pub(super) fn update(&self) -> &str {
        match self.status.as_str() {
            "approved" => &self.words.posted,
            "declined" => &self.words.declined,
            _ => &self.words.summary,
        }
    }

    pub(super) fn confirm(&mut self, before: usize, now: Timestamp) {
        let s = &self.words;
        let progress = format!("{} · {before}% → {}%", s.launch, self.percent());
        let rehearsal = format!("{} · 14:00", s.rehearsal);
        let links = json!([
            link(
                "projects.project",
                "atlas",
                "project",
                &progress,
                "#/projects/p/atlas"
            ),
            link(
                "meet.meeting",
                "rehearsal",
                "meeting",
                &rehearsal,
                "#/meet/join/rehearsal"
            )
        ]);
        let text = format!("{}\n✓ {}", self.update(), s.review);
        self.post("launch", 1, &text, now.as_millisecond());
        self.messages.last_mut().unwrap()["links"] = links;
    }

    pub(super) fn follow_up(&self) -> Option<&Value> {
        self.tasks.iter().find(|t| t["id"] == "sound")
    }

    pub(super) fn propose(&mut self, input: &Value, now: Timestamp) -> Answer<Value> {
        if input["summary"] != "notes"
            || input["expectedRevision"] != 1
            || self.follow_up().is_some()
        {
            return Err(unavailable());
        }
        let s = &self.words;
        let mut item = task("sound", &s.test_sound, false, &self.people[0], now);
        item["notes"] = json!(s.invitation);
        let links = json!([link(
            "todos.item",
            "sound",
            "task",
            &s.test_sound,
            "#/tasks/item/sound"
        )]);
        let text = s.assigned.clone();
        self.tasks.push(item);
        self.post("launch", 1, &text, now.as_millisecond());
        self.messages.last_mut().unwrap()["links"] = links;
        self.unread = true;
        self.changed();
        Ok(json!({"summary":"notes","revision":2,"actions":1}))
    }

    pub(super) fn summary(&self) -> Value {
        let s = &self.words;
        let added = self.follow_up();
        let point = |id: &str, kind: &str, text: &str, ms: i64| {
            json!({
                "kind":kind,"text":text,"evidence":[{"segmentId":id,"transcriptRevision":1,"startMs":ms,"endMs":ms+9000}]
            })
        };
        let mut action = point("sound", "action", &s.test_sound, 10000);
        action["assigneeId"] = json!("me");
        action["todo"] = json!(added.map(|task| &task["id"]));
        json!({"id":"notes","transcriptRef":{"workspace":"team","type":"transcription.transcript","id":"planning"},
            "sourceRevision":1,"state":"ready","revision":if added.is_some(){2}else{1},
            "you":{"edit":false,"export":false,"proposeTodos":added.is_none()},
            "structuredResult":[point("budget","decision",&s.reply,0),action]})
    }

    pub(super) fn transcript(&self) -> Value {
        let s = &self.words;
        let segment = |id: &str, name: &str, text: &str, ms: i64| {
            json!({
                "segmentId":id,"sourceTrack":"audio","startMs":ms,"endMs":ms+9000,
                  "speaker":{"confirmedUserId":name},"language":"und","text":text
            })
        };
        json!({"id":"planning","revision":1,"sourceRevision":1,"state":"ready","language":"und",
            "segments":[segment("budget","marcus",&s.reply,0),segment("sound","elena",&s.invitation,10000)]})
    }

    pub(super) fn sessions(&self) -> Vec<Value> {
        let s = &self.words;
        [("progress",&s.progress),("today",&s.today),("actions",&s.actions),("plan",&s.question)]
            .into_iter().enumerate().map(|(n,(id,title))|json!({
                "id":id,"title":title,"createdAt":self.started,"updatedAt":self.started-n as i64,"runs":1
            })).collect()
    }

    pub(super) fn conversation(&self, input: &Value) -> Answer<Value> {
        let s = &self.words;
        let mut session = self
            .sessions()
            .into_iter()
            .find(|it| it["id"] == input["id"])
            .ok_or_else(unavailable)?;
        let id = session["id"].as_str().unwrap();
        let mut lines = vec![format!(
            "**{}** · [{}](#/projects/p/atlas) · {}%",
            s.sample,
            s.launch,
            self.percent()
        )];
        match id {
            "progress" => lines.push(self.update().to_owned()),
            "actions" => {
                lines.push(format!(
                    "[{}](#/meet/minutes/notes/1) · {}",
                    s.minutes, s.reply
                ));
                if self.follow_up().is_none() {
                    lines.push(format!("**{}** · {}", s.priya, s.test_sound));
                }
            }
            "today" => lines.push(format!(
                "14:00 · [{}](#/meet/join/rehearsal)\n\n{}",
                s.rehearsal, s.invitation
            )),
            _ => lines.push(s.answer.clone()),
        }
        for task in &self.tasks {
            let done = task["state"] == "done";
            if id == "actions"
                && !matches!(
                    task["id"].as_str(),
                    Some("review" | "slides" | "publish" | "sound")
                )
            {
                continue;
            }
            if id == "today" && done {
                continue;
            }
            // A user-edited task is literal text, never a Markdown instruction.
            let title = task["title"]
                .as_str()
                .unwrap_or_default()
                .replace('\\', "\\\\")
                .replace('[', "\\[")
                .replace(']', "\\]")
                .replace(['\r', '\n'], " ");
            let mark = if done { "✓" } else { "○" };
            let key = task["id"].as_str().unwrap();
            lines.push(format!("{mark}  [{title}](#/tasks/item/{key})"));
        }
        lines.push(format!(
            "[{}](#/file/brief)  ·  [{}](#/file/budget)  ·  [{}](#/meet/minutes/notes/1)",
            s.brief, s.budget, s.minutes
        ));
        let turn = if id == "plan" { "answer" } else { id };
        session["turns"] = json!([{"id":turn,"session":id,"state":"done","prompt":session["title"],
            "answer":lines.join("\n\n"),"profileVersion":"1","provider":"demo","use":"chat",
            "startedAt":self.started,"endedAt":self.started,"steps":[]}]);
        Ok(session)
    }
}
