//! What is made for a message: a picture of the screen that is drawn on, a recording of the screen, and a video
//! message. The computer is one that is made up (`ows_capture::pretended`): nobody's screen, camera or microphone is
//! ever opened by a walk. What arrived is fetched from the server again and looked into.

use crate::{Sample, ask, leave, open, tours};
use gpui::{Bounds, Pixels, Point, point};
use ows_capture::{
    mp4::Contents,
    pretended::{Moods, pretended},
};
use ows_client::{Api, transfer};
use ows_ui::{
    Language,
    capture::{Permission, Picture, Trouble, use_capture},
    tour::Tour,
};
use serde_json::{Value, json};
use std::{io::Read, sync::Arc, time::Duration};

const fn ms(time: u64) -> Duration {
    Duration::from_millis(time)
}
/// Opens the walk's conversation, with a computer that is made up.
fn begin(name: &str, look: &str, language: Language, sample: &Sample) -> (Tour, Arc<Moods>) {
    let mut tour = open(name, look, language).unwrap();
    let (computer, moods) = pretended();
    tour.update(|_, cx| use_capture(computer, cx));
    let room = format!("room {}", sample.name);
    tour.click(&room);
    tour.wait("screenshot");
    tour.pass(ms(500));
    (tour, moods)
}
/// A place within something, in parts of it.
fn within(bounds: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    bounds.origin + point(bounds.size.width * x, bounds.size.height * y)
}
/// What the server has of a file.
fn fetched(who: &Api, id: &str) -> Vec<u8> {
    let (_, mut content) = who.open(&transfer::content_of(id)).unwrap();
    let mut bytes = vec![];
    content.read_to_end(&mut bytes).unwrap();
    bytes
}
fn file(message: &Value) -> (String, String) {
    let file = &message["files"][0];
    let word = |name: &str| file[name].as_str().unwrap_or_default().to_owned();
    (word("id"), word("name"))
}
/// Whether a film came with a picture of it.
fn known(message: &Value) -> bool {
    let picture = message["files"][0]["preview"].as_str();
    picture.is_some_and(|picture| picture.starts_with("data:image/"))
}
/// How a film is that came back: its length in seconds, its size, and how its picture and its sound are written.
fn looked_into(bytes: Vec<u8>) -> (f64, (u32, u32), Vec<String>) {
    let film = Contents::read(&mut std::io::Cursor::new(bytes)).expect("a film");
    let size = film.lines.iter().map(|line| line.size).max().unwrap();
    let kinds = film.lines.iter();
    let kinds = kinds.map(|line| String::from_utf8_lossy(&line.format).into_owned());
    (film.length.as_secs_f64(), size, kinds.collect())
}

mod picture_retry {
    use super::*;
    use crate::open_at;
    use ows_shell::testing::{Line, Says};

    tours!(retry);

    fn retry(look: &str, language: Language, mark: &str) {
        let Some(sample) = Sample::new(mark) else {
            return;
        };
        let (address, cookie) = Tour::at().unwrap();
        let says = Says::to(&address, &cookie);
        let line = Line::to(&says.address);
        let mut tour = open_at(&line.address, "chat-picture-retry", look, language);
        let (computer, _moods) = pretended();
        tour.update(|_, cx| use_capture(computer, cx));
        tour.click(&format!("room {}", sample.name));
        let shoot = |tour: &mut Tour| {
            tour.click("screenshot");
            tour.turn_to(1);
            let screen = tour.wait("region");
            tour.drag_between(within(screen, 0.2, 0.2), within(screen, 0.6, 0.6), |_| {});
            tour.turn_to(0);
            tour.click("annotator-done");
            let name = until_first(tour, "attached ");
            tour.click("field");
            name
        };

        // Enter without waiting for a card preview still checks the linked document.
        let doc = ask(
            &sample.me,
            "office.document.create",
            json!({"kind":"doc", "name":sample.name}),
        );
        let name = shoot(&mut tour);
        tour.write(&format!(
            "{}/#/file/{}",
            line.address,
            doc["id"].as_str().unwrap()
        ));
        tour.keys("enter");
        tour.wait("access");
        tour.click("cancel");
        tour.click(&format!("take-out {name}"));
        tour.click("field");
        tour.keys("secondary-a backspace");

        // Delivery fails twice. Retry with the original audience still needs no extra confirmation.
        says.answer("chat.message.send", Value::Null);
        shoot(&mut tour);
        tour.write("Picture");
        tour.keys("enter");
        tour.wait("send-again Picture");
        let first = &says.heard("chat.message.send")[0];
        assert_eq!(first["share"], "viewer");
        tour.click("send-again Picture");
        tour.until("a retry for the same audience", |_| {
            (says.heard("chat.message.send").len() == 2).then_some(())
        });
        tour.wait("send-again Picture");
        let retry = &says.heard("chat.message.send")[1];
        assert_eq!(retry["id"], first["id"]);
        assert_eq!(retry["share"], "viewer");

        // A guest joins before reconnect. No more attempts until the sender reviews access.
        let input = json!({"conversation": sample.room, "files": first["files"]});
        let mut check = ask(&sample.me, "chat.file.check", input);
        check["external"] = true.into();
        says.answer("chat.file.check", check);
        line.cut();
        tour.wait("banner-offline");
        line.mend();
        tour.wait_gone("banner-offline");
        tour.until("the access check on reconnect", |_| {
            (!says.heard("chat.file.check").is_empty()).then_some(())
        });
        assert_eq!(says.heard("chat.message.send").len(), 2);
        tour.click("send-again Picture");
        tour.wait("access");
        tour.click("access-none");
        tour.wait_gone("access-role");
        tour.click("confirm");
        tour.until("the reviewed send", |_| {
            (says.heard("chat.message.send").len() == 3).then_some(())
        });
        let reviewed = &says.heard("chat.message.send")[2];
        assert_eq!(reviewed["id"], first["id"]);
        assert!(reviewed["share"].is_null());
    }
}

mod screenshot {
    use super::*;

    tours!(shoot);

    fn shoot(look: &str, language: Language, mark: &str) {
        let Some(sample) = Sample::new(mark) else {
            return;
        };
        sample.say(&sample.other, "Where do I find the number?");
        let (mut tour, _) = begin("chat-screenshot", look, language, &sample);
        tour.hover("screenshot");
        tour.pass(ms(900));
        tour.shot("offered");
        tour.click("capture-more");
        tour.wait("capture-without-us");
        tour.shot("menu");
        assert!(tour.wait("capture-without-us").bottom() < tour.wait("capture-more").top());
        tour.keys("escape");

        // A window that is clicked.
        tour.click("screenshot");
        tour.turn_to(1);
        let screen = tour.wait("region");
        tour.shot("screen");
        tour.hover_at(within(screen, 0.6, 0.6));
        tour.shot("a-window");
        tour.keys("escape");
        tour.turn_to(0);
        tour.wait("screenshot");
        assert!(!tour.sees("annotator-stage"));

        // A part that is drawn, by the shortcut.
        tour.click("field");
        tour.keys("secondary-shift-a");
        tour.turn_to(1);
        let screen = tour.wait("region");
        let (from, to) = (within(screen, 0.42, 0.29), within(screen, 0.9, 0.93));
        tour.drag_between(from, to, |tour| tour.shot("a-part"));
        tour.turn_to(0);
        tour.wait("annotator-stage");
        tour.pass(ms(500));
        tour.shot("annotator");
        draw(&mut tour);
        tour.click("annotator-done");
        let name = until_first(&mut tour, "attached ");
        assert!(name.ends_with(".png"), "{:?}", tour.names());
        tour.shot("attached");

        // What is in the message is drawn on again, and takes the place of the one before.
        tour.click(&format!("draw {name}"));
        tour.wait("annotator-stage");
        tour.click("ui.annotator.crop");
        let stage = tour.wait("annotator-stage");
        tour.drag_between(within(stage, 0.3, 0.3), within(stage, 0.7, 0.75), |_| {});
        tour.shot("cropped");
        tour.keys("enter");
        tour.wait_gone("annotator-stage");
        tour.wait(&format!("attached {name}"));
        tour.click("field");
        tour.write("Here it is");
        tour.click("send");
        let sent = arrived(&mut tour, &sample);
        assert_eq!(sent["files"][0]["shared"], "viewer");
        let (id, sent_name) = file(&sent);
        assert_eq!(sent_name, name);
        let picture = Picture::read(&fetched(&sample.other, &id)).expect("a picture");
        let (wide, high) = (picture.width, picture.height);
        assert!(
            (300..1400).contains(&wide) && (200..1200).contains(&high),
            "{wide} × {high}"
        );
        tour.pass(ms(1200));
        tour.shot("sent");

        // A picture that was sent is copied, and stays as it is.
        let shown = tour.first("picture ").expect("the picture in the message");
        tour.click(&shown);
        tour.wait("draw-on-picture");
        tour.shot("viewer");
        tour.click("draw-on-picture");
        tour.wait("annotator-stage");
        tour.click("ui.annotator.arrow");
        let stage = tour.wait("annotator-stage");
        tour.drag_between(within(stage, 0.35, 0.4), within(stage, 0.6, 0.6), |_| {});
        tour.click("annotator-done");
        tour.wait(&format!("attached {name}"));
        assert_eq!(file(&sample.last()).0, id);
        tour.click(&format!("take-out {name}"));
    }

    /// One of each mark, one that is moved, and one that is taken back.
    fn draw(tour: &mut Tour) {
        let stage = tour.wait("annotator-stage");
        let at = |x: f32, y: f32| within(stage, x, y);
        // A colour is for what is chosen as well: whoever takes a tool first leaves what was drawn as it is.
        let pull = |tour: &mut Tour, tool: &str, colour: &str, from: (f32, f32), to: (f32, f32)| {
            tour.click(&format!("ui.annotator.{tool}"));
            tour.click(&format!("ui.annotator.{colour}"));
            tour.drag_between(at(from.0, from.1), at(to.0, to.1), |_| {});
        };
        pull(tour, "rectangle", "red", (0.28, 0.2), (0.45, 0.38));
        pull(tour, "arrow", "red", (0.62, 0.62), (0.47, 0.4));
        pull(tour, "ellipse", "blue", (0.55, 0.2), (0.7, 0.36));
        pull(tour, "line", "black", (0.3, 0.8), (0.5, 0.8));
        pull(tour, "marker", "yellow", (0.3, 0.5), (0.5, 0.5));
        pull(tour, "pen", "green", (0.55, 0.75), (0.68, 0.85));
        pull(tour, "mosaic", "green", (0.62, 0.16), (0.8, 0.28));
        tour.click("ui.annotator.number");
        tour.click("ui.annotator.red");
        tour.click_at(at(0.26, 0.2));
        tour.click_at(at(0.53, 0.2));
        tour.click("ui.annotator.text");
        tour.click_at(at(0.52, 0.63));
        tour.wait("annotator-text");
        tour.write("Total");
        tour.shot("writes");
        tour.keys("enter");
        tour.wait_gone("annotator-text");
        // What is begun and left is not written.
        tour.click("ui.annotator.text");
        tour.click_at(at(0.4, 0.7));
        tour.wait("annotator-text");
        tour.write("Never");
        tour.keys("escape");
        tour.wait_gone("annotator-text");
        tour.shot("marked");
        // The ellipse goes elsewhere, and becomes larger.
        tour.click("ui.annotator.select");
        tour.click_at(at(0.55, 0.28));
        tour.shot("chosen");
        tour.keys("right right right down down");
        tour.keys("delete");
        tour.keys("secondary-z");
        tour.shot("back");
        tour.click("ui.annotator.larger");
        tour.click("ui.annotator.larger");
        tour.shot("near");
        tour.click("ui.annotator.fit");
    }
}

/// Not everybody in the conversation can open what is new in it: the message goes once the person said who may.
fn shared(tour: &mut Tour) {
    tour.wait("access");
    tour.click("confirm");
    tour.wait_gone("access");
}

/// Waits until the person's message is on the server.
fn arrived(tour: &mut Tour, sample: &Sample) -> Value {
    let who = sample.ada.clone();
    tour.until("the message", |_| {
        let last = sample.last();
        let mine = last["sender"]["id"] == who.as_str();
        (mine && !last["files"].as_array().is_none_or(Vec::is_empty)).then_some(last)
    })
}

mod recording {
    use super::*;

    tours!(record);

    fn record(look: &str, language: Language, mark: &str) {
        let Some(sample) = Sample::new(mark) else {
            return;
        };
        sample.say(&sample.other, "How did you do that?");
        let beside = format!("{} beside", sample.name);
        let made = json!({ "kind": "space", "name": beside, "people": [] });
        ask(&sample.me, "chat.conversation.create", made);
        let (mut tour, moods) = begin("chat-recording", look, language, &sample);
        tour.click("capture-more");
        tour.click("capture-recording");
        tour.wait("recording-options");
        tour.shot("options");

        // The system refuses.
        let refuses = |trouble| *moods.devices.lock().unwrap() = trouble;
        refuses(Some(Trouble::Denied(Permission::Screen)));
        tour.click("recording-start");
        tour.wait("confirm");
        tour.shot("refused");
        refuses(None);
        tour.click("cancel");
        tour.wait_gone("confirm");
        tour.click("capture-more");
        tour.click("capture-recording");
        tour.click("recording-start");
        tour.wait("source Roadmap");
        tour.shot("sources");
        // It is gone in the meantime.
        refuses(Some(Trouble::Missing));
        tour.click("source Built-in display");
        tour.wait("recording-again");
        tour.shot("gone");
        refuses(None);
        tour.click("recording-again");
        tour.pass(ms(200));
        tour.shot("counts");
        tour.wait("recording-stop");
        tour.pass(ms(1500));
        tour.shot("runs");
        // The small window over everything else.
        tour.turn_to(1);
        tour.shot("bar");
        tour.click("capture-pause");
        tour.pass(ms(400));
        tour.shot("bar-rests");
        tour.click("capture-pause");
        tour.turn_to(0);

        // Another list beside the conversation leaves the recording where it is.
        tour.update(|window, cx| {
            let mentions = ows_ui::Route::of(["chat", "mentions"]);
            ows_ui::open(mentions, window, cx);
        });
        tour.pass(ms(500));
        assert!(!tour.sees("recording-dock"), "the panel is there still");
        tour.wait("recording-stop");
        // Elsewhere in the client it follows the person.
        leave(&mut tour);
        tour.wait("recording-dock");
        tour.shot("elsewhere");
        // In another conversation the buttons of its field are not covered.
        tour.click(&format!("room {beside}"));
        let field = tour.wait("composer");
        tour.pass(ms(500));
        let (dock, field) = (tour.wait("recording-dock"), field.top());
        assert!(dock.bottom() <= field, "{dock:?} over {field:?}");
        tour.shot("beside");
        tour.click("dock-back");
        tour.wait("recording-chip");
        tour.pass(ms(1000));
        tour.click("recording-stop");
        tour.wait("recording-add");
        tour.wait("film-picture");
        tour.shot("review");
        tour.click("film-play");
        tour.pass(ms(900));
        tour.shot("plays");
        tour.click("recording-add");
        let name = until_first(&mut tour, "attached ");
        assert!(name.ends_with(".mp4"), "{name}");
        tour.shot("attached");
        tour.click("send");
        shared(&mut tour);
        let sent = arrived(&mut tour, &sample);
        let (id, _) = file(&sent);
        assert_eq!(sent["files"][0]["mediaType"], "video/mp4", "{sent}");
        assert!(known(&sent), "{sent}");
        let (seconds, size, kinds) = looked_into(fetched(&sample.me, &id));
        println!("the recording: {seconds} s, {size:?}, {kinds:?}");
        assert!(seconds > 2.5 && seconds < 60., "{seconds}");
        assert_eq!((size, kinds.len()), ((1280, 800), 2));

        // It plays where it stands.
        let film = until_first(&mut tour, "film ");
        tour.pass(ms(800));
        tour.shot("sent");
        tour.click(&format!("film {film}"));
        tour.wait("film-line");
        tour.pass(ms(1000));
        tour.shot("heard");
    }
}

/// The first thing whose name begins like this, and how it goes on.
fn until_first(tour: &mut Tour, begins: &str) -> String {
    for _ in 0..200 {
        if let Some(name) = tour.first(begins) {
            return name[begins.len()..].to_owned();
        }
        tour.pass(ms(100));
    }
    panic!("no {begins:?} is there: {:?}", tour.names());
}

mod video {
    use super::*;

    tours!(say);

    fn say(look: &str, language: Language, mark: &str) {
        let Some(sample) = Sample::new(mark) else {
            return;
        };
        sample.say(&sample.other, "Tell us about the trip!");
        let (mut tour, moods) = begin("chat-video", look, language, &sample);
        tour.click("field");
        tour.write("What is written stays");
        *moods.devices.lock().unwrap() = Some(Trouble::Denied(Permission::Camera));
        tour.click("video-message");
        tour.wait("system-settings");
        tour.shot("refused");
        *moods.devices.lock().unwrap() = Some(Trouble::Busy);
        tour.click("video-again");
        tour.pass(ms(500));
        tour.shot("busy");
        *moods.devices.lock().unwrap() = None;
        tour.click("video-again");
        tour.wait("video-start");
        tour.pass(ms(600));
        tour.shot("ready");
        tour.resize(820., 600.);
        tour.click("video-microphone");
        assert!(tour.wait("device Headset").bottom() < tour.wait("video-microphone").top());
        tour.keys("escape");
        tour.wait_gone("device Headset");
        tour.click("video-camera");
        tour.wait("device Desk camera");
        tour.shot("cameras");
        assert!(tour.wait("device Desk camera").bottom() < tour.wait("video-camera").top());
        tour.click("device Desk camera");
        tour.resize(1280., 800.);
        tour.wait("video-start");
        tour.click("video-start");
        tour.pass(ms(300));
        tour.shot("counts");
        tour.click("video-wait");
        tour.wait("video-start");
        tour.click("video-start");
        tour.wait("video-stop");
        tour.pass(ms(1200));
        tour.click("recording-pause");
        tour.shot("rests");
        tour.click("recording-pause");
        tour.pass(ms(1600));
        tour.shot("runs");
        tour.click("video-stop");
        tour.wait("video-send");
        tour.wait("film-picture");
        tour.shot("review");
        tour.click("video-send");
        shared(&mut tour);
        tour.wait_gone("video-send");
        let sent = arrived(&mut tour, &sample);
        let clip = &sent["clip"];
        assert_eq!(
            (&clip["kind"], &clip["width"]),
            (&json!("video"), &json!(1280))
        );
        let (id, name) = file(&sent);
        assert!(name.ends_with(".mp4"), "{name}");
        assert!(known(&sent), "{sent}");
        let (seconds, size, kinds) = looked_into(fetched(&sample.me, &id));
        println!("the video message: {seconds} s, {size:?}, {kinds:?}");
        assert!(
            (clip["seconds"].as_f64().unwrap() - seconds).abs() < 1.,
            "{seconds} {clip}"
        );
        assert_eq!((size, kinds.len()), ((1280, 720), 2));
        // The field has what was written before.
        let kept = ask(
            &sample.me,
            "chat.conversation.get",
            json!({ "conversation": sample.room }),
        );
        assert_eq!(kept["id"], sample.room.as_str());
        let film = until_first(&mut tour, "film ");
        tour.pass(ms(1200));
        tour.shot("sent");
        tour.click(&format!("film {film}"));
        tour.wait("film-line");
        tour.pass(ms(1000));
        tour.shot("plays");
    }
}
