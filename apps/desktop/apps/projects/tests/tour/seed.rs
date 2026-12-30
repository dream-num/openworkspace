//! The projects the longer walks look at: "Atlas opening" has some of everything, "Quay opening" and "Spring fair" have
//! what few projects do, and "Long road" waits for itself in sixty ways. Whoever walks first makes them. They stay, so
//! the next walk finds them, and nothing is made twice.

use std::collections::HashMap;

use jiff::{ToSpan, civil::Date};
use ows_client::transfer::{Destination, upload};
use serde_json::{Value, json};

use crate::{
    common::{call, workspace},
    own::Own,
};

const PERMIT: &str = "The harbor office asks how heavy the crane is before it signs the permit.";

pub fn day(by: i64) -> Date {
    let zone = jiff::tz::TimeZone::get("Asia/Shanghai").expect("a zone");
    let today = jiff::Timestamp::now().to_zoned_datetime(zone).date();
    today.saturating_add(by.days())
}
fn due(by: i64) -> Value {
    json!({ "due": day(by).to_string() })
}
fn at(by: i64, from: u8, to: u8) -> (String, String) {
    (
        format!("{}T{from:02}:00", day(by)),
        format!("{}T{to:02}:00", day(by)),
    )
}
pub fn person(name: &str) -> Value {
    let all = call("organization.member.list", &json!({}));
    let mut all = all.as_array().expect("people").iter();
    let found = all.find(|one| one["name"] == name);
    found.unwrap_or_else(|| panic!("{name} is in the workspace"))["userId"].clone()
}
/// The id of a project that is there already.
pub fn known(title: &str) -> Option<String> {
    among("active", title)
}
fn among(state: &str, title: &str) -> Option<String> {
    let input = json!({ "limit": 100, "state": state });
    let all = call("projects.project.list", &input);
    let all = all["goals"].as_array().expect("the projects").iter();
    let mut same = all.filter(|one| one["title"] == title && one["state"] == state);
    Some(same.next()?["id"].as_str()?.to_owned())
}
/// A project with Grace in it, unless there is one of that name.
pub fn begin(title: &str) -> Option<Own> {
    if known(title).is_some() {
        return None;
    }
    let own = Own::kept(title);
    let people = json!([{ "userId": person("Grace Hopper"), "role": "contributor" }]);
    let input = json!({ "projectId": own.id, "participants": people });
    call("projects.project.participants.set", &input);
    Some(own)
}
fn mark(id: &str, title: &str, by: i64, tasks: &[&String]) -> Value {
    json!({ "id": id, "title": title, "date": day(by).to_string(), "done": false, "taskIds": tasks })
}
fn waits(before: &String, after: &String) -> Value {
    json!({ "before": before, "after": after })
}
/// A request that Grace has to answer, of a template of the walks' own.
fn request(own: &Own, title: &str) {
    let all = call("approvals.template.list", &json!({}));
    let mut all = all["templates"].as_array().expect("templates").iter();
    let there = all.find(|one| one["slug"] == "project-spending" && one["status"] == "published");
    let template = there.map_or_else(
        || {
            let input = json!({
                "slug": "project-spending", "name": "Project spending", "publish": true,
                "formSchema": { "fields": [
                    { "id": "reason", "label": "What for", "type": "paragraph", "required": true },
                ] },
                "chainSpec": { "nodes": [{
                    "id": "lead", "kind": "step", "label": "Lead", "mode": "any_one",
                    "target": { "kind": "users", "userIds": [person("Grace Hopper")] },
                }] },
            });
            call("approvals.template.create", &input)["id"].clone()
        },
        |one| one["id"].clone(),
    );
    let input = json!({
        "projectId": own.id, "templateId": template, "title": title,
        "formValues": { "reason": "It is part of the plan." },
    });
    call("projects.project.approval.start", &input);
}
/// Puts a file into Drive, or a new version of it, and says which it is.
fn sent(name: &str, bytes: &[u8], over: Option<&str>) -> Value {
    let path = std::env::temp_dir().join(format!("walk {name}"));
    std::fs::write(&path, bytes).expect("a file to send");
    let to = Destination {
        name: over.is_none().then(|| name.to_owned()),
        file: over.map(str::to_owned),
        ..Default::default()
    };
    let sent = upload(&workspace(), &path, &to, |_, _| true);
    std::fs::remove_file(path).expect("it goes again");
    json!(sent.expect("Drive takes it").expect("it was not stopped"))
}
/// A file of the project, as it is now.
fn file(own: &Own, name: &str, bytes: &[u8]) {
    let (id, role) = (sent(name, bytes, None), "primary_artifact");
    own.link("drive.file", &id, role, json!({}));
}
/// A file that was linked as it was, and went on since. The project keeps what was linked.
fn kept(own: &Own, name: &str, bytes: &[u8], since: &[u8]) {
    let id = sent(name, bytes, None);
    let versions = call("drive.file.versions", &json!({ "id": id }));
    let linked = &versions["versions"][0]["contentRevision"];
    let pin = json!({ "pinnedRevision": linked.to_string() });
    own.link("drive.file", &id, "primary_artifact", pin);
    sent(name, since, id.as_str());
}
fn flow(name: &str, title: &str) -> Value {
    let document = json!({
        "dsl": "1.0.0", "namespace": "default", "name": name, "title": title, "version": "1.0.0",
    });
    let definition = json!({
        "document": document, "schedule": { "every": { "days": 7 } },
        "do": [{ "note": { "set": { "ok": true } } }],
    });
    let made = call(
        "automation.flow.create",
        &json!({ "definition": definition }),
    );
    made["id"].clone()
}

/// Work, requests, a file, an event and a neighbor with a person in common.
pub fn atlas() {
    if let Some(site) = begin("Atlas site") {
        site.task("Choose a name for the address", due(12));
    }
    let Some(own) = begin("Atlas opening") else {
        return;
    };
    let site = json!(known("Atlas site").expect("the project beside it"));
    own.link("projects.project", &site, "supporting", json!({}));
    let grace = json!({ "due": day(6).to_string(), "projectAssignee": person("Grace Hopper") });
    let page = own.task("Write the launch page", due(4));
    let shop = own.task("Test the checkout", grace);
    let hall = own.task("Book the hall for the evening", due(-2));
    let photos = own.task("Pick the photos", due(-5));
    call("todos.item.complete", &json!({ "item": photos }));
    let list = own.task("Invite the first customers", json!({}));
    let (from, to) = at(3, 10, 11);
    own.event("Rehearsal of the launch", (&from, &to), None);
    own.plan(|plan| {
        plan["objective"] = "People can order on the first evening.".into();
        plan["milestones"] = json!([
            mark("live", "Page is live", 8, &[&page, &shop]),
            mark("evening", "Launch evening", 14, &[&hall, &list]),
        ]);
        plan["dependencies"] = json!([waits(&page, &shop), waits(&photos, &page)]);
        plan["baselines"] = json!([
            { "taskId": page, "start": day(1).to_string(), "end": day(3).to_string() },
        ]);
    });
    file(
        &own,
        "Launch notes.txt",
        b"Doors open at seven. The page goes live at eight.\n",
    );
    request(&own, "Atlas: visit the first customer");
    request(&own, "Atlas: supplier deposit");
}

/// An earlier project with a flow, a task that is talked about in three meetings, a day with more than a month shows,
/// a chat whose message is quoted, and files with a preview and without one.
pub fn quay() {
    // Only what was put away can be learned from.
    if among("archived", "Pier opening").is_none()
        && let Some(pier) = begin("Pier opening")
    {
        pier.task("Ask for the permits of the pier", due(-40));
        let flow = flow("remind-of-the-permits", "Remind of the permits");
        pier.link("automation.flow", &flow, "supporting", json!({}));
        call("projects.project.archive", &json!({ "projectId": pier.id }));
    }
    let Some(mut own) = begin("Quay opening") else {
        return;
    };
    let pier = among("archived", "Pier opening").expect("the earlier project");
    own.link("projects.project", &json!(pier), "policy", json!({}));
    let permits = own.task("Ask for the permits", due(3));
    for title in [
        "Order the ribbon",
        "Test the lights",
        "Hang the flags",
        "Set up the stage",
        "Print the map",
    ] {
        own.task(title, due(5));
    }
    let rounds = [
        "Permits, first round",
        "Permits, second round",
        "Permits, third round",
    ];
    let rounds = (2..).zip(rounds).map(|(by, title)| {
        let (from, to) = at(by, 9, 10);
        own.event(title, (&from, &to), None)
    });
    let rounds = rounds.collect::<Vec<_>>();
    own.plan(|plan| {
        let talks = rounds.iter();
        let talks =
            talks.map(|id| json!({ "taskId": permits, "type": "calendar.event", "id": id }));
        plan["discussions"] = talks.collect();
    });
    let room = own.room("Quay opening");
    let said = call(
        "chat.message.send",
        &json!({ "conversation": room, "text": PERMIT }),
    );
    let quote = json!({ "pinnedRevision": said["sentAt"].to_string(), "communication": {
        "kind": "message", "conversation": room, "quote": { "exact": PERMIT },
    } });
    own.link("chat.message", &said["id"], "supporting", quote);
    kept(
        &own,
        "Harbor rules.txt",
        b"No cranes on the quay after six in the evening.\n",
        b"No cranes on the quay after eight in the evening.\n",
    );
    let empty = b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    kept(
        &own,
        "Crane measures.zip",
        empty,
        &[&empty[..], b"\0"].concat(),
    );
}

/// More than a page of everything.
pub fn spring() {
    let Some(own) = begin("Spring fair") else {
        return;
    };
    let grace = person("Grace Hopper");
    for stand in 1..=60 {
        let more = json!({ "due": day(stand * 2).to_string(), "projectAssignee": grace });
        own.task(&format!("Stand {stand:02}"), more);
    }
}

/// Twelve tasks that wait for one another in sixty ways, with a milestone after each.
pub fn road() {
    let Some(own) = begin("Long road") else {
        return;
    };
    let miles = (1..=12).map(|mile| own.task(&format!("Mile {mile:02}"), due(mile * 3)));
    let miles = miles.collect::<Vec<_>>();
    own.plan(|plan| {
        let ways = miles.iter().enumerate();
        let ways = ways.flat_map(|(at, before)| {
            miles[at + 1..]
                .iter()
                .map(move |after| waits(before, after))
        });
        plan["dependencies"] = ways.take(60).collect();
        let inns = (1..).zip(&miles);
        let inns = inns.map(|(inn, mile)| {
            mark(
                &format!("inn{inn}"),
                &format!("Inn {inn:02}"),
                inn * 3 + 1,
                &[mile],
            )
        });
        plan["milestones"] = inns.collect();
    });
}

/// Two policies that hold, one of them with its file, by their names.
pub fn policies() -> HashMap<String, String> {
    let on = json!({ "suiteId": "policies", "enabled": true });
    call("admin.featureSuites.set", &on);
    let known = || -> HashMap<String, String> {
        let there = call("projects.policy.mine", &json!({}));
        let there = there["policies"].as_array().into_iter().flatten();
        let words = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        there
            .map(|policy| (words(&policy["title"]), words(&policy["id"])))
            .collect()
    };
    let there = known();
    let policies = [
        (
            "Travel and expenses",
            "What a trip may cost, and who agrees to more.",
            "A hotel may cost up to 180 euros a night, breakfast included.\nTrains are second class below four hours.",
        ),
        (
            "Quotes and discounts",
            "How far a price may go down without asking.",
            "A discount up to 10 percent needs nobody.\nAnything above is asked of the head of sales.",
        ),
    ];
    for (title, summary, rules) in policies {
        if there.contains_key(title) {
            continue;
        }
        let mut input = json!({ "title": title, "summary": summary, "rulesText": rules });
        if title.starts_with("Quotes") {
            input["driveFileId"] = sent(&format!("{title}.txt"), rules.as_bytes(), None);
        }
        let made = call("projects.policy.createDraft", &input);
        let input = json!({
            "policyId": made["id"], "effectiveFrom": "2026-01-01", "notifyApplicable": false,
        });
        call("projects.policy.approveAndLock", &input);
    }
    known()
}
