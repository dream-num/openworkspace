//! Whoever wrote a mail is looked at from the list and from the mail itself. A door before the workspace answers what Mail
//! asks for, so that none needs a mailbox; the card is of somebody whom the workspace itself knows:
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_OTHER=… cargo test -p ows-mail --test who -- --ignored`.

#[path = "../../forms/tests/fill/door.rs"]
mod door;

use door::Door;
use ows_client::{Address, Api, Client};
use ows_shell::testing::tour_at;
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
