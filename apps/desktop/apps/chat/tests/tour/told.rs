//! A message as the system's own notification: who tells the person, what it says, and what comes back from it.

use crate::{Sample, ask, leave, tours};
use ows_shell::testing::{
    shell,
    system::{Allowed, Done, System, with_system},
};
use ows_ui::{Language, Route, Workspace, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

tours!(told);

fn told(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let Some(built) = shell(look, language, vec![ows_chat::entry()]) else {
        return;
    };
    // Nobody asked the person yet whether the system may show anything.
    let (built, system) = with_system(Allowed::Unasked, built);
    let mut tour = Tour::open("told", look, language, (1280., 800.), built);
    tour.wait("online");
    let workspace = sample.workspace();
    let mention = |text: &str| -> Value {
        let input = json!({
            "conversation": sample.room, "text": format!("@Ada Lovelace {text}"),
            "mentions": [{ "start": 0, "length": 13, "ref": {
                "kind": "person", "id": sample.ada,
                "resource": {
                    "workspace": workspace, "type": "chat.conversation", "id": sample.room,
                },
            }}],
        });
        ask(&sample.other, "chat.message.send", input)
    };
    let shown =
        |tour: &mut Tour, system: &System, words: &str| tour.until(words, |_| system.note(words));

    // They are asked in the window first, with what it is for, and the system shows then what it was about.
    mention("can you bring the keys?");
    tour.wait("toast-action");
    assert!(system.board().notes.is_empty());
    tour.pass(Duration::from_millis(600));
    tour.shot("offer");
    tour.click("toast-action");
    let note = shown(&mut tour, &system, "bring the keys?");
    tour.wait_gone("toast-action");
    assert_eq!(note.title, format!("Grace Hopper \u{b7} {}", sample.name));
    assert_eq!(note.group, sample.room);
    assert!(note.read.is_some() && note.reply.is_some(), "{note:?}");
    // The icon has the number of the bell, which counts this one.
    tour.until("the number on the icon", |_| {
        let count = ask(&sample.me, "notifications.notification.count", json!({}));
        let unread = count["unread"].as_u64()? as usize;
        (unread > 0 && system.board().count == unread).then_some(())
    });

    // An answer in the note goes to the conversation, and the note is done with.
    system.press(&note, Done::Replied("They are with me".into()));
    tour.until("the answer on the server", |_| {
        let texts = sample.texts();
        texts
            .iter()
            .any(|text| text == "They are with me")
            .then_some(())
    });
    tour.until("the note to go", |_| {
        system.note("bring the keys?").is_none().then_some(())
    });

    // What the person looks at is not told a second time.
    let room = Route::of(["chat", "c", &sample.room]);
    tour.update(|window, cx| ows_ui::open(room, window, cx));
    tour.wait("field");
    mention("look here");
    tour.wait("message @Ada Lovelace look here");
    tour.pass(Duration::from_secs(2));
    assert!(system.note("look here").is_none());

    // Anywhere else it is, and a click leads to it, wherever they are.
    leave(&mut tour);
    let last = mention("one more thing");
    let note = shown(&mut tour, &system, "one more thing");
    let at = last["id"].as_str().expect("a message has an id");
    assert!(note.link.ends_with(&format!("/m/{at}")), "{note:?}");
    system.press(&note, Done::Opened);
    tour.wait("message @Ada Lovelace one more thing");
    tour.until("the note to go", |_| {
        system.note("one more thing").is_none().then_some(())
    });

    // Read elsewhere, as on the phone, it goes as well.
    leave(&mut tour);
    mention("never mind");
    let note = shown(&mut tour, &system, "never mind");
    let read = json!({ "ids": [note.id] });
    ask(&sample.me, "notifications.notification.read", read);
    tour.until("the note to go", |_| {
        system.note("never mind").is_none().then_some(())
    });

    // Marked as read in the note, the message is read and not the notice alone.
    let unread = || {
        let input = json!({ "conversation": sample.room });
        ask(&sample.me, "chat.conversation.get", input)["unread"].as_i64()
    };
    assert_eq!(unread(), Some(1));
    mention("no answer needed");
    let note = shown(&mut tour, &system, "no answer needed");
    system.press(&note, Done::Read);
    tour.until("the message to be read", |_| {
        (unread() == Some(0)).then_some(())
    });
    tour.until("the note to go", |_| {
        system.note("no answer needed").is_none().then_some(())
    });

    // Without words it names the app alone, and there is nothing to answer.
    tour.update(|_, cx| {
        let store = Workspace::of(cx).store.clone();
        store.choose(ows_shell::announce::WORDS, &false);
    });
    let secret = mention("the code is 4711");
    let end = format!("/m/{}", secret["id"].as_str().expect("an id"));
    let note = tour.until("the note without words", |_| {
        let board = system.board();
        let mut notes = board.notes.iter();
        notes.find(|note| note.link.ends_with(&end)).cloned()
    });
    assert!(!note.title.contains("Grace") && !note.body.contains("4711"));
    assert!(note.reply.is_none() && note.read.is_none(), "{note:?}");
}
