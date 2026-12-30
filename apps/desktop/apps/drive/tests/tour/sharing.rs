//! What is shared with a second person, and what they ask for.

use super::*;
use gpui::{point, px};
use ows_ui::tour::Stands;

/// A setting of the organization that a walk changes. It is as it was again when the walk ends, however it ends.
struct Setting(&'static str, Value);
impl Setting {
    fn change(key: &'static str, value: Value) -> Self {
        let before = Self::now(key)["own"]["value"].take();
        Self::put(key, value);
        Self(key, before)
    }
    fn now(key: &str) -> Value {
        let known = Person::me().call("admin.setting.list", json!({ "scope": "organization" }));
        let mut known = known.as_array().unwrap().iter();
        known.find(|one| one["key"] == key).unwrap().clone()
    }
    fn put(key: &str, value: Value) {
        let version = Self::now(key)["own"]["version"].as_u64().unwrap_or(0);
        let mut input = json!({ "key": key, "expectedVersion": version });
        // Without a value the organization has none of its own.
        if !value.is_null() {
            input["value"] = value;
        }
        Person::me().call("admin.setting.change", input);
    }
}
impl Drop for Setting {
    fn drop(&mut self) {
        Self::put(self.0, self.1.take());
    }
}

/// A document with words in it, which a link for everybody needs, in the folder that the walk is in.
fn document(me: &Person, folder: &str, name: &str) -> String {
    let parent = me.file(folder).unwrap()["id"].clone();
    let input = json!({ "kind": "doc", "name": name, "parentId": parent });
    let made: Value = me.0.post("/workspace-api/files", &input).unwrap();
    let id = made["id"].as_str().unwrap().to_owned();
    let content = json!({
        "content": { "id": id, "body": { "dataStream": "What we do next\r\n" } }, "preview": "",
    });
    let path = format!("/workspace-api/files/{id}/content");
    let _: Value = me.0.put(&path, &content).unwrap();
    id
}
/// Who has a file and as what: the roles by the ids of those who have it.
fn roles(me: &Person, id: &str) -> Vec<(String, String)> {
    let access = me.call("drive.access.get", json!({ "id": id }));
    let access = access["grants"].as_array().unwrap().iter().map(|one| {
        let of = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        (of(&one["subject"]["id"]), of(&one["role"]))
    });
    access.collect()
}
/// Sets who may do something with a file, as the version that it has now.
fn set(me: &Person, id: &str, key: &str, value: &str) {
    let version = setting(me, id, key)["version"].clone();
    let input = json!({ "id": id, "key": key, "value": value, "expectedVersion": version });
    me.call("drive.access.settings.update", input);
}
fn setting(me: &Person, id: &str, key: &str) -> Value {
    let access = me.call("drive.access.get", json!({ "id": id }));
    let mut settings = access["settings"].as_array().unwrap().iter();
    settings.find(|one| one["key"] == key).unwrap().clone()
}
/// Waits for what is named with somebody's name somewhere in it, as a department is with those above it.
fn with(tour: &mut Tour, begins: &str, somebody: &str) -> String {
    tour.until(&format!("{begins} {somebody}"), |_| {
        let mut names = Stands::names().into_iter();
        names.find(|name| name.starts_with(begins) && name.contains(somebody))
    })
}
/// Finds somebody in the field and chooses them.
fn add(tour: &mut Tour, words: &str, found: &str) {
    tour.click("add-people");
    tour.write(words);
    tour.wait(&format!("found {found}"));
    tour.shot("found");
    tour.click(&format!("found {found}"));
    tour.wait(&format!("chosen {found}"));
}

/// The card of somebody who has the file: under the pointer on their face, and for a press on their name.
fn shows_who(tour: &mut Tour, name: &str) {
    let card = format!("card {name}");
    // At the end of the line the card is never over the pointer, wherever it finds room.
    let aside = format!("role {name}");
    let line = tour.wait(&format!("has {name}"));
    let at = |right: f32| point(line.left() + px(right), line.top() + line.size.height / 2.);
    tour.hover_at(at(16.));
    tour.wait(&card);
    tour.shot("card");
    tour.hover(&aside);
    tour.wait_gone(&card);
    tour.click_at(at(60.));
    tour.wait(&card);
    tour.hover(&aside);
    tour.pass(Duration::from_millis(700));
    assert!(tour.sees(&card), "a press keeps it");
    // Escape closes the card and not the dialog under it.
    tour.keys("escape");
    tour.wait_gone(&card);
    tour.wait("general");
}

/// Shares a document with a person, a group and a department, changes what they may do, opens it to everybody and
/// closes its outputs, and takes it all back.
fn sharing(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-sharing", look, language) else {
        return;
    };
    let (me, other, mark) = (Person::me(), Person::other(), mark());
    let (name, them) = (other.name(), other.id());
    let team = format!("{mark} team");
    let input = json!({ "name": team });
    let team_id = me.call("organization.group.create", input)["id"].clone();
    let team_id = team_id.as_str().unwrap().to_owned();
    folder(&mut tour, &mark);
    let file = format!("{mark} plan");
    let id = document(&me, &mark, &file);
    tour.wait(&format!("file {file}"));
    choose(&mut tour, &file);

    // The button beside what is chosen has the menu of the page: the link, Chat, Mail, and who has it.
    tour.click("share-options");
    for way in ["copy", "chat", "mail", "manage"] {
        tour.wait(&format!("share {way}"));
    }
    tour.shot("ways");
    tour.click("share copy");
    let origin = std::env::var("OWS_TOUR").unwrap();
    tour.until("the link in the clipboard", |cx| {
        let copied = cx.read_from_clipboard()?.text()?;
        (copied == format!("{origin}/d/{id}")).then_some(())
    });
    tour.click("share");
    tour.wait("general");
    tour.shot("alone");

    // A person, told or not, with a role chosen before.
    add(&mut tour, &name[..4], &name);
    tour.wait("notify");
    tour.click("new-role");
    tour.wait("choose commenter");
    tour.shot("role");
    tour.click("choose commenter");
    tour.click("send");
    let role = format!("role {name}");
    tour.wait(&role);
    tour.shot("given");
    assert_eq!(other.file(&file).unwrap()["role"], "commenter");
    shows_who(&mut tour, &name);
    tour.click(&role);
    tour.click("choose editor");
    tour.until("the second person edits", |_| {
        (other.file(&file).unwrap()["role"] == "editor").then_some(())
    });

    // A group. It cannot be told, so nobody asks.
    add(&mut tour, &team, &team);
    assert!(!tour.sees("notify"), "a group is told nothing");
    tour.click("send");
    let of_team = format!("role {team}");
    tour.wait(&of_team);
    tour.shot("group");
    assert!(roles(&me, &id).iter().any(|(who, _)| *who == team_id));
    department(&mut tour, &me);

    tour.click("general");
    tour.click("choose members");
    tour.wait("general-role");
    tour.shot("open-to-all");
    tour.click("share-settings");
    tour.wait("outputs");
    tour.shot("settings");
    if !tour.sees("setting copy") {
        tour.click("outputs");
    }
    tour.click("setting copy");
    tour.wait("choose editor");
    tour.shot("setting");
    tour.click("choose editor");
    tour.until("whoever edits copies", |_| {
        (setting(&me, &id, "copy")["value"] == "editor").then_some(())
    });
    tour.shot("settings-changed");
    tour.click("back");

    for role in [&role, &of_team] {
        tour.click(role);
        tour.click("choose remove");
        tour.wait_gone(role);
    }
    tour.click("general");
    tour.click("choose restricted");
    tour.wait_gone("general-role");
    assert_eq!(other.file(&file), None);
    assert!(
        roles(&me, &id)
            .iter()
            .all(|(who, _)| *who != them && *who != team_id)
    );
    tour.click("done");
    tour.wait_gone("sheet");
    me.call("organization.group.delete", json!({ "id": team_id }));
    clean(&mut tour, &mark);
}

/// Shares with a department and those under it, which says what that means. Nobody is told of it.
fn department(tour: &mut Tour, me: &Person) {
    let known = me.call("organization.department.list", json!({}));
    let known = known["departments"].as_array().unwrap();
    let Some(name) = known.last().and_then(|one| one["name"].as_str()) else {
        return;
    };
    tour.click("add-people");
    tour.write(name);
    let found = with(tour, "found", name);
    tour.shot("departments");
    tour.click(&found);
    tour.wait("impact");
    assert!(!tour.sees("notify"), "a department is told nothing");
    tour.shot("department");
    tour.click("send");
    let role = with(tour, "role", name);
    tour.click(&role);
    tour.click("choose remove");
    tour.wait_gone(&role);
}

#[test]
#[ignore = "walks through a running workspace"]
fn sharing_in_english() {
    sharing("slack:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn sharing_in_chinese() {
    sharing("slack:dark", Language::Chinese);
}

/// Sends a file to a conversation, which gets a card of it and may comment on it from then on, and takes that back.
fn sending(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-sending", look, language) else {
        return;
    };
    let (me, other, mark) = (Person::me(), Person::other(), mark());
    let room = format!("{mark} room");
    let input = json!({ "kind": "space", "name": room, "people": [other.id()] });
    let room_id = me.call("chat.conversation.create", input)["id"].clone();
    folder(&mut tour, &mark);
    let file = format!("{mark} plan");
    let id = document(&me, &mark, &file);
    tour.wait(&format!("file {file}"));
    choose(&mut tour, &file);
    tour.click("share-options");
    tour.wait("share chat");
    tour.keys("escape");
    tour.wait_gone("share chat");
    tour.right_click(&format!("file {file}"));
    tour.wait("share chat");
    tour.wait("share mail");
    tour.shot("send-shortcuts");
    tour.click("share chat");
    tour.wait("recipients");
    tour.shot("person");
    tour.click("send to room");
    tour.pass(Duration::from_millis(400));
    tour.click("recipients");
    tour.write(&room);
    tour.wait(&format!("found {room}"));
    tour.shot("rooms");
    tour.click(&format!("found {room}"));
    tour.wait("gets commenter");
    tour.click("gets commenter");
    tour.wait("impact");
    tour.click("note");
    tour.write("The plan for next week");
    tour.shot("ready");
    tour.click("send");
    tour.wait("sent");
    tour.shot("sent");
    assert_eq!(other.file(&file).unwrap()["role"], "commenter");
    let known = other.call("chat.message.list", json!({ "conversation": room_id }));
    let known = known.to_string();
    assert!(
        known.contains(&id) && known.contains("The plan for next week"),
        "{known}"
    );
    tour.click("done");
    tour.wait_gone("sheet");

    // The conversation stands among those who have the file, and is taken out there.
    tour.click("share");
    let role = format!("role {room}");
    tour.wait(&role);
    tour.shot("room-has-it");
    tour.click(&role);
    tour.click("choose viewer");
    tour.until("the conversation only reads", |_| {
        (other.file(&file).unwrap()["role"] == "viewer").then_some(())
    });
    tour.click(&role);
    tour.click("choose remove");
    tour.wait_gone(&role);
    assert_eq!(other.file(&file), None);
    tour.click("done");
    tour.wait_gone("sheet");
    me.call(
        "chat.conversation.delete",
        json!({ "conversation": room_id }),
    );
    clean(&mut tour, &mark);
}

#[test]
#[ignore = "walks through a running workspace"]
fn sending_in_english() {
    sending("slack:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn sending_in_chinese() {
    sending("slack:dark", Language::Chinese);
}

/// The link for everybody: closed by the organization, refused while the file may not be copied by whoever sees it,
/// made with a password and an end, copied, and revoked.
fn publishing(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-publishing", look, language) else {
        return;
    };
    let (me, mark) = (Person::me(), mark());
    let state = |id: &str| me.call("drive.publiclink.get", json!({ "id": id }));
    folder(&mut tour, &mark);
    let file = format!("{mark} plan");
    let id = document(&me, &mark, &file);
    tour.wait(&format!("file {file}"));
    choose(&mut tour, &file);
    let open_link = |tour: &mut Tour| {
        tour.click("share");
        tour.wait("public");
        tour.pass(Duration::from_millis(400));
        if !tour.sees("public-explained") {
            tour.click("public");
        }
        tour.wait("public-explained");
    };
    let close = |tour: &mut Tour| {
        tour.click("done");
        tour.wait_gone("sheet");
    };
    {
        let _closed = Setting::change("files.publicLinks", json!(false));
        open_link(&mut tour);
        tour.pass(Duration::from_millis(400));
        assert!(
            !tour.sees("public-create"),
            "the organization has closed it"
        );
        tour.shot("closed");
        close(&mut tour);
    }
    let _links = Setting::change("files.publicLinks", json!(true));
    let _password = Setting::change("files.publicLinkPassword", json!(true));
    let _days = Setting::change("files.publicLinkDays", json!(7));

    // What the settings of the file keep from whoever only reads it, a link for everybody cannot give away.
    set(&me, &id, "copy", "editor");
    open_link(&mut tour);
    let make = |tour: &mut Tour, days: &str, password: &str| {
        tour.wait("public-create");
        tour.click("public-days");
        tour.keys("secondary-a");
        tour.write(days);
        tour.click("public-password");
        tour.keys("secondary-a");
        tour.write(password);
        tour.shot("filled");
        tour.click("public-create");
    };
    make(&mut tour, "3", "a long enough password");
    tour.wait("problem");
    tour.shot("refused");
    assert_ne!(state(&id)["active"], true);
    set(&me, &id, "copy", "viewer");

    // More days than the organization allows are not even asked for.
    make(&mut tour, "30", "a long enough password");
    tour.pass(Duration::from_millis(600));
    tour.shot("too-long");
    assert_ne!(state(&id)["active"], true);
    make(&mut tour, "3", "a long enough password");
    tour.wait("public-address");
    tour.shot("made");
    assert_eq!(state(&id)["active"], true);
    tour.click("public-copy");
    let copied = tour.until("the link in the clipboard", |cx| {
        let copied = cx.read_from_clipboard()?.text()?;
        copied.contains("/#/public-files/").then_some(copied)
    });
    assert!(copied.starts_with(&std::env::var("OWS_TOUR").unwrap()));
    tour.shot("copied");
    close(&mut tour);
    // The address is told once. Afterwards the link has only its end, and is revoked.
    open_link(&mut tour);
    tour.wait("public-state");
    assert!(!tour.sees("public-address"));
    tour.shot("active");
    tour.click("public-revoke");
    tour.wait_gone("public-revoke");
    tour.shot("revoked");
    assert_ne!(state(&id)["active"], true);
    close(&mut tour);
    clean(&mut tour, &mark);
}

#[test]
#[ignore = "walks through a running workspace"]
fn publishing_in_english() {
    publishing("slack:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn publishing_in_chinese() {
    publishing("slack:dark", Language::Chinese);
}

/// Another app asks who has a file, by its address: one's own, one that is only read, and one that is not there.
fn linking(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-linking", look, language) else {
        return;
    };
    let (me, other, mark) = (Person::me(), Person::other(), mark());
    let go = |tour: &mut Tour, id: &str| {
        let place = Route::of(["drive", "share", id]);
        tour.update(|window, cx| open(place, window, cx));
    };
    let parent = me.call("drive.folder.create", json!({ "name": mark }));
    let input = json!({ "kind": "sheet", "name": "Own plan", "parentId": parent["id"] });
    let own: Value = me.0.post("/workspace-api/files", &input).unwrap();
    // The list may not have it yet: the dialog comes as soon as it does.
    go(&mut tour, own["id"].as_str().unwrap());
    tour.wait("add-people");
    tour.wait("general");
    tour.pass(Duration::from_millis(500));
    tour.shot("own");
    tour.click("done");
    tour.wait("file Own plan");
    assert!(tour.sees("share"), "the file is chosen where it lies");

    let theirs = format!("{mark} to read");
    let input = json!({ "kind": "sheet", "name": theirs, "parentId": null });
    let made: Value = other.0.post("/workspace-api/files", &input).unwrap();
    let id = made["id"].as_str().unwrap().to_owned();
    let grant = json!({
        "id": id, "role": "viewer", "notify": false,
        "subject": { "kind": "user", "id": me.id() },
    });
    other.call("drive.access.grant", grant);
    go(&mut tour, &id);
    tour.wait("done");
    tour.pass(Duration::from_millis(900));
    // Whoever only reads sees who has it and what everybody may do, and changes none of it.
    tour.wait("general-fixed");
    assert!(!tour.sees("public") && !tour.sees("general"));
    tour.shot("only-read");
    // Whoever may share nothing can still give up what they have.
    let file = format!("file {theirs}");
    assert!(tour.sees(&file));
    tour.click(&format!("role {}", me.name()));
    tour.wait("choose remove");
    tour.shot("leaving");
    tour.click("choose remove");
    tour.wait_gone(&file);
    tour.wait_gone("done");
    assert_eq!(me.file(&theirs), None);

    go(&mut tour, "no-such-file");
    tour.wait("ask");
    assert!(!tour.sees("filter-type"), "there is nothing to filter");
    tour.shot("not-here");
    tour.click("place files");
    tour.wait("filter-type");
    assert!(!tour.sees("ask"));

    // What was thrown away is shown in the trash, and says what to do first.
    let place = Route::of(["folder", parent["id"].as_str().unwrap()]);
    tour.update(|window, cx| open(place, window, cx));
    tour.wait("file Own plan");
    me.call("drive.file.trash", json!({ "id": own["id"] }));
    tour.wait_gone("file Own plan");
    go(&mut tour, own["id"].as_str().unwrap());
    tour.wait("file Own plan");
    assert!(!tour.sees("done"));
    tour.shot("thrown-away");
    me.call("drive.file.restore", json!({ "id": own["id"] }));
    other.destroy(&id);
    clean(&mut tour, &mark);
}

#[test]
#[ignore = "walks through a running workspace"]
fn linking_in_english() {
    linking("google:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn linking_in_chinese() {
    linking("clear:dark", Language::Chinese);
}

/// An address that opens nothing for the person: they ask, the owner agrees, and the folder opens.
fn asking(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-asking", look, language) else {
        return;
    };
    let (other, mark) = (Person::other(), mark());
    let folder = other.call("drive.folder.create", json!({ "name": mark }));
    let id = folder["id"].as_str().unwrap().to_owned();
    let place = Route::of(["drive", "folder", &id]);
    let again = place.clone();
    tour.update(|window, cx| open(place, window, cx));
    tour.wait("ask");
    assert!(!tour.sees("filter-type"), "there is nothing to filter");
    tour.shot("unknown");
    tour.click("place files");
    tour.wait("filter-type");
    tour.update(|window, cx| open(again, window, cx));
    tour.wait("ask");
    tour.click("ask-role");
    let edits = match language {
        Language::English => "choose Edit",
        _ => "choose \u{7f16}\u{8f91}",
    };
    tour.click(edits);
    tour.click("ask-message");
    tour.write("I write the second part");
    tour.click("ask");
    tour.wait("asked");
    tour.shot("asked");
    // Whoever owns the folder agrees, and it opens where the person asked for it.
    let waiting = other.call(
        "workspace.request.list",
        json!({ "role": "decider", "states": ["waiting"] }),
    );
    let request = waiting
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["kind"] == "access");
    let request = request.unwrap_or_else(|| panic!("nobody was asked: {waiting}"));
    other.call(
        "workspace.request.decide",
        json!({ "id": request["id"], "decision": "approve" }),
    );
    tour.wait("empty");
    tour.shot("granted");
    other.destroy(&id);
}

#[test]
#[ignore = "walks through a running workspace"]
fn asking_in_english() {
    asking("google:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn asking_in_chinese() {
    asking("clear:dark", Language::Chinese);
}

/// What a second person shares arrives, and what they write is answered from the activity.
fn receiving(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-receiving", look, language) else {
        return;
    };
    let (me, other, mark) = (Person::me(), Person::other(), mark());
    let input = json!({ "kind": "sheet", "name": mark, "parentId": null });
    let made: Value = other.0.post("/workspace-api/files", &input).unwrap();
    let id = made["id"].as_str().unwrap().to_owned();
    let grant = json!({
        "id": id, "role": "commenter", "notify": true,
        "subject": { "kind": "user", "id": me.id() },
    });
    other.call("drive.access.grant", grant);
    // It comes by itself, while the place is open.
    tour.click("place shared");
    let file = format!("file {mark}");
    tour.wait(&file);
    tour.shot("arrived");
    choose(&mut tour, &mark);
    tour.wait("do info");
    tour.click("do info");
    tour.pass(Duration::from_millis(900));
    tour.shot("their-file");
    tour.keys("escape");
    let comment = json!({
        "id": id, "cell": "A1", "text": "Is this the final sum?",
        "mentions": [{ "person": me.id() }],
    });
    let comment = other.call("office.comment.add", comment);
    tour.click("place activity");
    tour.wait(&format!("reply {mark}"));
    tour.shot("activity");
    tour.click(&format!("reply {mark}"));
    tour.wait("answer");
    tour.pass(Duration::from_millis(400));
    tour.write("Yes, it is.");
    tour.shot("answering");
    tour.click("send-answer");
    tour.wait("answered");
    let thread = json!({ "id": id, "threadId": comment["threadId"] });
    let thread = other.call("office.comment.list", thread);
    let comments = &thread["threads"][0]["comments"];
    assert_eq!(comments[1]["text"], "Yes, it is.", "{thread}");
    tour.click("activity-unread");
    tour.pass(Duration::from_millis(900));
    tour.shot("unread");
    tour.click("activity-all");
    tour.wait(&format!("resolve {mark}"));
    tour.click(&format!("resolve {mark}"));
    tour.wait(&format!("resolved {mark}"));
    tour.shot("resolved");
    // Taken back, it is gone from here too.
    tour.click("place shared");
    tour.wait(&file);
    let revoke = json!({ "id": id, "subject": { "kind": "user", "id": me.id() } });
    other.call("drive.access.revoke", revoke);
    tour.wait_gone(&file);
    other.destroy(&id);
}

#[test]
#[ignore = "walks through a running workspace"]
fn receiving_in_english() {
    receiving("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn receiving_in_chinese() {
    receiving("google:dark", Language::Chinese);
}
