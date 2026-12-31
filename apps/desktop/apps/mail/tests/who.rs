//! Whoever wrote a mail is looked at from the list and from the mail itself. A door before the workspace answers what Mail
//! asks for, so that none needs a mailbox; the card is of somebody whom the workspace itself knows:
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_OTHER=… cargo test -p ows-mail --test who -- --ignored`.

#[path = "../../forms/tests/fill/door.rs"]
mod door;

use door::Door;
use ows_client::{Address, Api, Client, Store};
use ows_shell::testing::{tour_again, tour_at};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const MINE: &str = "ada@tour.example";
/// Nobody in the workspace has this address: the card says only what the mail says.
const STRANGER: &str = "Nora Vik <nora@tour.example>";

fn to(capability: &str) -> String {
    format!("POST /workspace-api/capabilities/{capability}")
}
fn mail(id: &str, from: &str, subject: &str) -> Value {
    json!({
        "id": id, "threadId": id, "from": from, "to": [MINE], "cc": [], "subject": subject,
        "receivedAt": 1_798_300_000_000_u64, "preview": "The dates hold.", "text": "The dates hold.",
        "unread": false, "attachments": [], "folders": ["inbox"],
    })
}

/// A workspace whose Mail has two mails: one of a colleague, one of a stranger.
fn before(workspace: &str, colleague: &str) -> Door {
    let door = Door::before(workspace);
    let mails = [
        mail("one", colleague, "Rollout"),
        mail("two", STRANGER, "Fair"),
    ];
    let rights = json!({ "read": true, "sendAs": true, "manage": true });
    let mailbox = json!({
        "address": MINE, "name": "Ada", "provider": "native", "kind": "personal", "primary": true, "rights": rights,
        "cacheScope": "personal-connection",
    });
    let status = json!({
        "selfHosted": true, "mode": "test", "configured": true, "ready": true, "abilities": [],
    });
    let folder = json!({ "folder": "inbox", "total": 2, "unread": 0 });
    for (capability, answer) in [
        ("mail.status.get", status),
        ("mail.mailbox.list", json!({ "mailboxes": [mailbox] })),
        (
            "mail.folder.list",
            json!({ "mailbox": MINE, "folders": [folder], "labels": [] }),
        ),
        (
            "mail.message.search",
            json!({ "mailbox": MINE, "messages": mails, "total": 2, "position": 0 }),
        ),
        (
            "mail.thread.get",
            json!({ "mailbox": MINE, "id": "one", "subject": "Rollout", "messages": [mails[0]] }),
        ),
    ] {
        door.answers(&to(capability), 200, answer);
    }
    door
}

/// Who `OWS_TOUR_OTHER` signs in: their name and their address.
fn other(address: &str) -> (String, String) {
    let cookie = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER");
    let cookie = std::fs::read_to_string(cookie).expect("the cookie");
    let address = Address::parse(address).unwrap().unencrypted();
    let api = Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US");
    let session: Value = api.get("/workspace-api/session").expect("their session");
    let told = |field: &str| {
        let user = &session["principal"]["user"];
        user[field].as_str().expect(field).to_owned()
    };
    (told("name"), told("email"))
}

fn who_wrote(look: &str, language: Language) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let (name, email) = other(&address);
    let door = before(&address, &format!("{name} <{email}>"));
    let entries = vec![ows_mail::entry()];
    let size = (1360., 860.);
    let mut tour = tour_at(
        door.address(),
        &cookie,
        "mail-who",
        look,
        language,
        size,
        entries,
    );
    tour.wait("app mail");
    tour.click("app mail");
    let (sender, card) = ("sender Rollout", format!("card {name}"));
    tour.wait(sender);
    tour.hover(sender);
    tour.wait(&card);
    tour.pass(Duration::from_millis(900));
    tour.shot("row");
    // The card lies over the next row: the pointer leaves it upwards first.
    tour.hover("choose-all");
    tour.wait_gone(&card);
    tour.hover("sender Fair");
    tour.wait("card Nora Vik");
    tour.shot("stranger");
    // A press is the row's: it opens the conversation, and the card is not in its way.
    tour.hover("choose-all");
    tour.wait_gone("card Nora Vik");
    tour.click(sender);
    tour.wait("to-list");
    assert_eq!(door.asked(&to("mail.thread.get"))["message"], "one");
    tour.hover("subject");
    tour.wait_gone(&card);
    // The face over the mail keeps the card once it was pressed, until Escape.
    tour.click("face 0");
    tour.wait(&card);
    tour.hover("subject");
    tour.pass(Duration::from_millis(700));
    assert!(tour.sees(&card), "a press keeps it");
    tour.shot("face");
    tour.keys("escape");
    tour.wait_gone(&card);
    tour.wait("to-list");
}

fn switch_folders(look: &str, language: Language) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let door = before(&address, STRANGER);
    let search = to("mail.message.search");
    let inbox = |position: usize| {
        let messages: Vec<_> = (position + 1..=position + 50)
            .map(|id| {
                let mut message = mail(&id.to_string(), STRANGER, &format!("Rollout {id}"));
                message["unread"] = json!(id % 2 == 0);
                message
            })
            .collect();
        json!({ "mailbox": MINE, "messages": messages, "total": 100_000, "position": position })
    };
    door.answers(&search, 200, inbox(0));
    let mut tour = tour_at(
        door.address(),
        &cookie,
        "mail-folders",
        look,
        language,
        (1360., 860.),
        vec![ows_mail::entry()],
    );
    tour.click("app mail");
    tour.wait("message Rollout 1");
    door.answers(&search, 200, inbox(50));
    tour.click("older");
    tour.wait("message Rollout 51");
    assert_eq!(door.asked(&search)["position"], 50);
    tour.click("newer");
    tour.wait("message Rollout 1");
    tour.click("tick Rollout 1");
    tour.wait("all unread");
    tour.click("folder inbox");
    assert!(tour.sees("all unread"));
    let page = |subject| {
        json!({
            "mailbox": MINE, "messages": [mail("three", STRANGER, subject)], "total": 1, "position": 0,
        })
    };
    door.answers(&search, 200, page("Sent copy"));
    tour.click("folder sent");
    tour.wait("message Sent copy");
    assert!(!tour.sees("all unread"));
    door.answers(&search, 200, page("Updated"));
    tour.click("folder inbox");
    assert!(tour.sees("message Rollout 1"));
    tour.click("folder sent");
    assert!(tour.sees("message Sent copy"));
    tour.shot("sent");
    tour.click("folder inbox");
    tour.shot("inbox");
    assert!(tour.sees("message Rollout 1"));
    assert_eq!(door.asked(&search)["folder"], "sent");
    tour.click("refresh");
    tour.wait("message Updated");
    assert_eq!(door.asked(&search)["folder"], "inbox");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn returning_to_a_folder_after_reopening_the_store() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let door = before(&address, STRANGER);
    door.answers(
        &to("workspace.startpage.get"),
        200,
        json!({ "startPage": "mail", "personalChoice": "mail" }),
    );
    let directory = tempfile::tempdir().unwrap();
    let search = to("mail.message.search");
    let open = || {
        let store = Store::open(directory.path()).unwrap();
        tour_again(
            (door.address(), &cookie, store),
            "mail-restart",
            "clear:light",
            Language::English,
            (1360., 860.),
            vec![ows_mail::entry()],
        )
    };
    door.answers(
        &search,
        200,
        json!({
            "mailbox": MINE, "total": 1, "position": 0, "versions": ["held"],
            "messages": [mail("one", STRANGER, "Kept")],
        }),
    );
    {
        let mut tour = open();
        tour.wait("message Kept");
        assert_eq!(door.asked(&search)["knownVersions"], json!([]));
    }
    let (pending, held) = std::sync::mpsc::channel();
    door.answers_after(
        &search,
        200,
        json!({
            "mailbox": MINE, "total": 2, "position": 0, "versions": ["new", "held"],
            "messages": [mail("two", STRANGER, "Just arrived")],
        }),
        Some(held),
    );
    let mut tour = open();
    // The list is visible before any click and while the server still holds the delta.
    assert!(tour.sees("message Kept"));
    assert!(!tour.sees("message Just arrived"));
    drop(pending);
    tour.wait("message Just arrived");
    assert_eq!(door.asked(&search)["knownVersions"], json!(["held"]));
    assert!(tour.sees("message Kept"));
}

#[test]
#[ignore = "needs a workspace that runs"]
fn returning_to_a_folder_in_chinese() {
    switch_folders("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn returning_to_a_folder_in_english() {
    switch_folders("slack.emerald:dark", Language::English);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_chinese() {
    who_wrote("clear:light", Language::Chinese);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_english() {
    who_wrote("slack.emerald:dark", Language::English);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn marketing_mail_keeps_the_layout_and_picture_controls_independent() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    for (look, language) in [
        ("clear:light", Language::Chinese),
        ("slack.emerald:dark", Language::English),
    ] {
        let door = before(&address, STRANGER);
        let mut message = mail("one", STRANGER, "Rollout");
        message["html"] = json!(
            r##"<table width="100%" cellpadding="0" style="max-width:600px;margin:0 auto">
            <tr><td style="font-size:0"><img width="90" data-remote="0" alt="Logo"></td>
            <td bgcolor="#f9e6ce" style="padding:20px"><strong>Weekly digest</strong><img width="20" data-remote="1" alt="Badge"></td></tr></table>"##
        );
        message["remote"] = json!(2);
        door.answers(
            &to("mail.thread.get"),
            200,
            json!({ "mailbox": MINE, "id": "one", "subject": "Rollout", "messages": [message] }),
        );
        let mut tour = tour_at(
            door.address(),
            &cookie,
            "mail-newsletter",
            look,
            language,
            (1360., 860.),
            vec![ows_mail::entry()],
        );
        tour.click("app mail");
        tour.click("message Rollout");
        tour.wait("native-layout");
        tour.wait("show-images");
        assert!(tour.first("held ").is_some());
        assert!(!tour.sees("layout"));
        tour.click("show-layout");
        let layout = tour.wait("layout");
        // Only the dialog's two one-pixel borders stand between the document and the edges.
        assert_eq!(f32::from(layout.size.width), 858.);
        tour.resize(760., 540.);
        let narrow = tour.wait("layout");
        let close = tour.wait("dialog-close");
        assert!(narrow.size.width < layout.size.width);
        assert_eq!(f32::from(narrow.right() - close.right()), 24.);
        assert!(narrow.top() > close.bottom());
        assert!(f32::from(narrow.bottom()) < 540.);
        tour.resize(1360., 860.);
        tour.keys("escape");
        tour.wait_gone("layout");
        tour.wait("show-images");
        assert!(tour.first("held ").is_some());
        let remote = to("mail.remote.get");
        door.answers(
            &remote,
            200,
            json!({"mailbox": MINE, "images": [
                {"index": 0, "type": "image/gif", "content": "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=="},
                {"index": 1, "problem": "unavailable"}
            ]}),
        );
        let held = tour.first("held ").unwrap();
        let picture = held.replacen("held ", "picture ", 1);
        tour.click("show-images");
        tour.wait("images-missing");
        tour.wait(&picture);
        assert_eq!(door.asked(&remote)["message"], "one");
        tour.click("to-list");
        door.answers(&remote, 503, json!({}));
        tour.click("message Rollout");
        tour.wait(&picture);
        tour.wait("images-missing");
        assert!(!tour.sees("show-images"));
        assert!(tour.sees("show-layout"));
        assert!(!tour.sees("layout"));
    }
}
