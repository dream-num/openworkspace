//! Drive the same actions the operating system sends without installing a second icon on the test computer.
use super::*;
use ows_client::{Address, Api, Client};
use ows_shell::testing::tour;
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

#[test]
#[ignore = "needs a workspace and a second person"]
fn a_glance_leaves_the_conversation_unread_until_it_is_opened() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    crate::texts();
    let other = std::env::var("OWS_TOUR_OTHER").expect("another person");
    let other = std::fs::read_to_string(other).expect("the second session");
    let api = |cookie: &str| {
        let address = Address::parse(&address).expect("an address").unencrypted();
        Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
    };
    let (me, writer) = (api(&cookie), api(&other));
    let own = me.call_value("chat.conversation.self", &json!({})).unwrap();
    let room = writer
        .call_value(
            "chat.conversation.create",
            &json!({
                "kind":"space", "name":"Release planning", "people":[own["people"][0]["id"]]
            }),
        )
        .unwrap();
    let id = room["id"].as_str().unwrap();
    let unread = || {
        let room = me
            .call_value("chat.conversation.get", &json!({"conversation":id}))
            .unwrap();
        room["unread"].as_i64().unwrap_or_default() > 0
    };
    for (first_run, language) in [(true, Language::Chinese), (false, Language::English)] {
        writer
            .call_value(
                "chat.message.send",
                &json!({"conversation":id,"text":"Review the plan"}),
            )
            .unwrap();
        let mut tour = if first_run {
            crate::home::tour::new_computer(&address, &cookie, language)
        } else {
            tour(
                "tray",
                "slack.plum:dark",
                language,
                (1040., 760.),
                vec![ows_chat::entry()],
            )
            .unwrap()
        };
        tour.wait(if first_run { "setup skip" } else { "app chat" });
        tour.update(|_, cx| {
            listen(false, cx);
            assert!(chat(cx));
            Workspace::of(cx).store.choose(announce::WORDS, &false);
            does("hover", cx);
            assert!(cx.global::<Held>().panel.is_none());
            Workspace::of(cx).store.choose(announce::WORDS, &true);
            assert!(with_chat(None, false, false, cx).is_none());
            let menu = with_chat(None, true, true, cx).unwrap();
            assert_eq!(menu.sign, Sign::Chat);
            assert!(
                !menu
                    .lines
                    .iter()
                    .any(|line| matches!(line, Line::Does("folder", _)))
            );
            does("hover", cx);
            does("leave", cx);
            does("hover", cx);
        });
        tour.turn_to(1);
        let row = format!("unread {id}");
        tour.wait(&row);
        tour.hover(&row);
        tour.pass(Duration::from_millis(450));
        tour.shot("unread");
        assert!(unread());
        tour.update(|_, cx| does("menu", cx));
        tour.turn_to(0);
        tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
        assert!(unread());
        tour.update(|_, cx| does("unread", cx));
        tour.turn_to(1);
        tour.wait(&row);
        tour.keys("escape");
        tour.turn_to(0);
        tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
        assert!(unread());
        tour.update(|_, cx| does("unread", cx));
        tour.turn_to(1);
        tour.click(&row);
        tour.turn_to(0);
        if first_run {
            tour.wait("setup skip");
            tour.pass(Duration::from_millis(1200));
            assert!(unread(), "no message can be seen behind setup");
            tour.click("setup skip");
        }
        tour.wait("room-title");
        tour.pass(Duration::from_millis(1200));
        assert!(!unread());
    }
    writer
        .call_value("chat.conversation.delete", &json!({"conversation":id}))
        .unwrap();
}
