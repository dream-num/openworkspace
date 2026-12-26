//! What stands beside a conversation, drawn wider and narrower: a thread and each of its tools share one width, and the
//! conversation keeps enough to be read.

use crate::{Sample, ask, open, tours};
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

tours!(panes);

fn panes(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let said = sample.say(&sample.other, "Which way is the hall?");
    let reply =
        json!({ "conversation": sample.room, "text": "Left of the stairs.", "thread": said["id"] });
    ask(&sample.me, "chat.message.send", reply);
    let pinned = json!({ "conversation": sample.room, "message": said["id"] });
    ask(&sample.me, "chat.message.pin", pinned);
    let mut tour = open("chat-panes", look, language).unwrap();
    tour.resize(1600., 900.);
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("message Which way is the hall?");

    let wide = |tour: &mut Tour, pane: &str| f32::from(tour.wait(pane).size.width);
    let draw = |tour: &mut Tour, by: f32| {
        tour.take_up("pane-grip");
        tour.carry_by(by, 0.);
        tour.let_go();
        tour.pass(Duration::from_millis(400));
    };
    tour.click("tool-tasks");
    tour.wait("panel");
    tour.pass(Duration::from_millis(500));
    let usual = wide(&mut tour, "panel");
    tour.shot("usual");

    // To the left it gets wider, and the conversation keeps its least. To the right it keeps its own.
    draw(&mut tour, -120.);
    let wider = wide(&mut tour, "panel");
    assert!((110. ..130.).contains(&(wider - usual)), "{usual} {wider}");
    draw(&mut tour, -900.);
    let widest = wide(&mut tour, "panel");
    assert!(widest > wider && widest <= 800., "{widest}");
    assert!(tour.wait("composer").size.width >= gpui::px(300.));
    tour.shot("widest");
    draw(&mut tour, 1200.);
    let least = wide(&mut tour, "panel");
    assert!((319. ..=320.).contains(&least), "{least}");
    tour.shot("narrowest");

    // Every other one is as wide.
    draw(&mut tour, -110.);
    let drawn = wide(&mut tour, "panel");
    assert!((420. ..440.).contains(&drawn), "{drawn}");
    for tool in ["board", "threads", "files", "members"] {
        tour.click(&format!("tool-{tool}"));
        tour.pass(Duration::from_millis(700));
        assert_eq!(wide(&mut tour, "panel"), drawn, "{tool}");
        tour.shot(tool);
    }
    tour.click("close-panel");
    tour.wait_gone("panel");
    tour.click("replies 1");
    tour.wait("thread");
    assert_eq!(wide(&mut tour, "thread"), drawn);
    tour.shot("thread");

    // The arrows move the edge too, and two clicks take it back.
    tour.click("pane-grip");
    tour.keys("left");
    tour.pass(Duration::from_millis(300));
    assert_eq!(wide(&mut tour, "thread"), drawn + 16.);
    tour.keys("end");
    tour.pass(Duration::from_millis(300));
    assert_eq!(wide(&mut tour, "thread"), widest);

    // In a smaller window it gives way to the conversation, and is as wide again with the room.
    tour.resize(1240., 800.);
    tour.pass(Duration::from_millis(500));
    let less = wide(&mut tour, "thread");
    assert!((319. ..widest).contains(&less), "{less}");
    tour.shot("smaller");
    tour.resize(1600., 900.);
    tour.pass(Duration::from_millis(500));
    assert_eq!(wide(&mut tour, "thread"), widest);
    tour.double_click("pane-grip");
    tour.pass(Duration::from_millis(300));
    assert_eq!(wide(&mut tour, "thread"), usual);
    tour.click("pane-grip");
    tour.keys("home");
    tour.pass(Duration::from_millis(300));
    assert!(wide(&mut tour, "thread") < usual);
    tour.keys("enter");
    tour.pass(Duration::from_millis(300));
    assert_eq!(wide(&mut tour, "thread"), usual);
}
