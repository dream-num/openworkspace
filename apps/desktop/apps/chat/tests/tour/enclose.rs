//! Files of Drive for a message: several at once, with what is written or by themselves.

use crate::{Sample, ask, open, tours};
use ows_ui::Language;
use serde_json::json;
use std::time::Duration;

tours!(enclose);

fn enclose(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let of = |what: &str| format!("{what} {}", sample.name);
    let (menu, costs, guests) = (of("Menu"), of("Costs"), of("Guests"));
    for (name, kind) in [(&guests, "doc"), (&menu, "doc"), (&costs, "sheet")] {
        let input = json!({ "name": name, "kind": kind });
        ask(&sample.me, "office.document.create", input);
    }
    let mut tour = open("chat-enclose", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("composer");
    tour.write("Still writing");
    let begin = |tour: &mut ows_ui::tour::Tour| {
        tour.click("add");
        tour.wait("add-drive");
        tour.click("add-drive");
        tour.wait("find-file");
        tour.wait(&format!("file {menu}"));
    };

    // What is taken stays taken while the list shows something else, and can be put back from there.
    begin(&mut tour);
    tour.click(&format!("file {menu}"));
    tour.click(&format!("file {costs}"));
    tour.wait(&format!("taken {costs}"));
    tour.pass(Duration::from_millis(300));
    tour.shot("enclose");
    tour.click("type sheet");
    tour.wait_gone(&format!("file {menu}"));
    tour.wait(&format!("taken {menu}"));
    tour.click(&format!("leave {costs}"));
    tour.wait_gone(&format!("taken {costs}"));
    tour.click(&format!("file {costs}"));
    tour.click("type any");
    tour.wait(&format!("file {menu}"));

    // They go at once, and what is being written stays.
    tour.click("send-files");
    tour.wait("access");
    tour.click("confirm");
    tour.wait_gone("access");
    let sent = tour.until("the files on the server", |_| {
        let last = sample.last();
        (last["files"].as_array().map(Vec::len) == Some(2)).then_some(last)
    });
    assert_eq!(sent["text"], "", "{sent}");
    tour.pass(Duration::from_millis(600));
    tour.shot("enclosed");

    // Or one goes with it. Its name is typed at once, without a click into the search.
    begin(&mut tour);
    tour.wait(&format!("file {guests}"));
    tour.write(&menu);
    tour.wait_gone(&format!("file {guests}"));
    tour.click(&format!("file {menu}"));
    tour.click("enclose");
    tour.wait(&format!("attached {menu}"));
    // The cursor is in what is being written again, as soon as the dialog is gone.
    tour.wait_gone("find-file");
    tour.pass(Duration::from_millis(400));
    tour.shot("attached");
    tour.keys("enter");
    let sent = tour.until("the message on the server", |_| {
        let last = sample.last();
        (last["text"] == "Still writing").then_some(last)
    });
    assert_eq!(sent["files"].as_array().map(Vec::len), Some(1), "{sent}");
}
