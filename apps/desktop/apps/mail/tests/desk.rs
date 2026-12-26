//! Mail's widget of the Workbench's desk, in every size: as it is for whoever runs it, and with the made-up mails of the
//! dialogs where `OWS_SAMPLE` is set. See `apps/desktop/AGENTS.md`.

use ows_client::{Address, Api, Client};
use ows_mail::entry;
use ows_shell::testing::desk;
use ows_ui::{Language, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const ID: &str = "mail.inbox";
const SIZES: [(&str, Size); 4] = [
    (ID, Size::Icon),
    (ID, Size::Small),
    (ID, Size::Medium),
    (ID, Size::Large),
];
const LOOKS: [(&str, &str, Language); 2] = [
    ("light", "clear:light", Language::English),
    ("dark", "clear:dark", Language::Chinese),
];

/// Every size on a desk of six columns, of four, and of the small square places.
#[test]
#[ignore = "needs a workspace that runs"]
fn every_size() {
    let sample = std::env::var("OWS_SAMPLE").is_ok();
    for (name, look, language) in LOOKS {
        for (width, columns) in [(1160., "wide"), (800., "four"), (366., "small")] {
            let title = format!("{name}-{columns}");
            let Some(mut tour) = desk(&title, look, language, width, vec![entry()], &SIZES) else {
                return;
            };
            tour.wait("mail.inbox large");
            // The faces come by themselves.
            tour.pass(Duration::from_millis(1800));
            if sample && columns == "wide" {
                tour.hover("mail-desk-card-1");
                tour.shot("hover");
            }
            tour.hover("mail.inbox small");
            tour.shot("sizes");
        }
    }
}

/// Without a mailbox nothing waits, and nothing can be done.
#[test]
#[ignore = "needs a workspace that runs"]
fn without_a_mailbox() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let address = Address::parse(&address).expect("an address").unencrypted();
    let ada = Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US");
    let own: Value = ada
        .call_value("mail.mailbox.list", &json!({}))
        .expect("an answer");
    if !own["mailboxes"].as_array().is_some_and(Vec::is_empty) {
        return;
    }
    let size = [(ID, Size::Large)];
    let Some(mut tour) = desk(
        "none",
        "clear:light",
        Language::English,
        1160.,
        vec![entry()],
        &size,
    ) else {
        return;
    };
    tour.pass(Duration::from_millis(1500));
    for name in ["mail-desk-reply", "mail-desk-archive", "mail-desk-read"] {
        assert!(!tour.sees(name), "{name} is not there");
    }
    tour.shot("none");
}
