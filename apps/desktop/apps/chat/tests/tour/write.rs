//! The field.

use crate::{Sample, ask, files, leave, open, tours};
use ows_ui::Language;
use serde_json::json;

tours!(write);

mod gallery {
    use super::*;
    use gpui::{PinchEvent, PlatformInput};

    tours!(gallery);

    fn gallery(look: &str, language: Language, mark: &str) {
        let Some(sample) = Sample::new(mark) else {
            return;
        };
        let mut tour = open("chat-gallery", look, language).unwrap();
        let room = ows_ui::Route::of(["chat", "c", &sample.room]);
        tour.update(|window, cx| ows_ui::open(room, window, cx));
        tour.wait("field");
        let files = files(mark);
        tour.drop_files(files.clone(), "composer", |_| {});
        tour.wait("to-drive van.png");
        tour.wait("to-drive notes.txt");
        tour.wait("to-drive plan.svg");
        tour.click("look plan.svg");
        tour.wait("picture 1 / 2");
        tour.click("next-picture");
        tour.wait("picture 2 / 2");
        tour.keys("escape");
        tour.wait_gone("picture-viewer");
        tour.click("field");
        tour.write("Pictures");
        tour.keys("enter");
        tour.wait("access");
        tour.click("confirm");
        tour.wait("picture plan.svg");
        tour.wait("picture van.png");
        tour.click("picture plan.svg");
        tour.wait("picture 1 / 2");
        tour.wait("copy-picture");
        let position = tour.wait("picture-viewer").center();
        tour.scroll("picture-viewer", 40.);
        assert!(tour.sees("zoom 100%"));
        tour.update(|window, cx| {
            let pinch = PinchEvent {
                position,
                delta: 3.,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::Pinch(pinch), cx);
        });
        tour.wait("zoom 400%");
        // Tour bounds are clipped to the viewport, so follow the scrolled content inside it.
        let before = tour.first("picture-offset ").unwrap();
        tour.scroll("picture-viewer", 30.);
        let down = tour.first("picture-offset ").unwrap();
        assert_ne!(before, down);
        tour.scroll_across("picture-viewer", 20.);
        assert_ne!(down, tour.first("picture-offset ").unwrap());
        assert!(tour.sees("zoom 400%"));
        tour.click("zoom-reset");
        tour.click("zoom-in");
        tour.wait("zoom 150%");
        tour.keys("right");
        assert!(tour.sees("picture 1 / 2"));
        tour.click("next-picture");
        tour.wait("picture 2 / 2");
        tour.wait("zoom 100%");
        tour.keys("left");
        tour.wait("picture 1 / 2");
        tour.keys("right");
        tour.wait("picture 2 / 2");
        tour.wait("copy-picture");
        tour.shot("current");
        tour.click("copy-picture");
        tour.until("the current picture on the clipboard", |cx| {
            let item = cx.read_from_clipboard()?;
            let images = ows_ui::picture::pasted(&item);
            (images.first()?.bytes() == include_bytes!("van.png")).then_some(())
        });
        tour.click("previous-picture");
        tour.wait("picture 1 / 2");
        tour.keys("escape");
        tour.wait_gone("picture-viewer");

        // Grace lets Ada see the picture and then restricts copying while it is open.
        let maker = crate::kinds::made::Maker::new(&sample);
        let other = &sample.other;
        let file = maker.uploaded(other, files.last().unwrap());
        maker.share(other, &file, &sample.ada, "viewer");
        maker.send(other, "Look", &[&file]);
        let picture = format!("picture {}.png", maker.named("van"));
        tour.wait(&picture);
        tour.click(&picture);
        tour.wait("copy-picture");
        let setting = json!({ "id": file, "key": "copy", "value": "editor", "expectedVersion": 0 });
        ask(other, "drive.access.settings.update", setting);
        tour.wait_gone("toast");
        tour.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("Keep".into())));
        tour.click("copy-picture");
        tour.wait("toast");
        let kept = tour.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        assert_eq!(kept.as_deref(), Some("Keep"));
        tour.keys("escape");
        tour.wait_gone("picture-viewer");
    }
}

/// Writes messages in every way the field offers.
fn write(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    sample.say(&sample.other, "Write to me");
    let mut tour = open("chat", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("message Write to me");

    // Someone is named, by the list and the keys.
    tour.write("Hello @gra");
    tour.wait("offer Grace Hopper");
    tour.shot("offers");
    tour.keys("enter");
    tour.wait_gone("offer Grace Hopper");
    tour.write("look: ");
    tour.keys("secondary-b");
    tour.write("today");
    tour.keys("secondary-b");
    tour.write(" :rocket");
    tour.wait("offer \u{1f680}");
    tour.keys("down up enter shift-enter");
    tour.write("Second line");
    tour.shot("written");
    tour.keys("secondary-enter");
    let said = "Hello @Grace Hopper look: *today* \u{1f680}\nSecond line";
    tour.wait("message Hello @Grace Hopper look: today \u{1f680} Second line");
    tour.pass(std::time::Duration::from_millis(500));
    let message = sample.last();
    assert_eq!(message["text"], said);
    let named = &message["mentions"][0];
    assert_eq!(named["ref"]["id"], sample.grace, "{message}");
    assert_eq!((&named["start"], &named["length"]), (&json!(6), &json!(13)));

    // Whoever was named is told a little later, and not at all when that is taken back: by the button, and by its keys.
    let held = || {
        let held = ask(&sample.me, "notifications.mention.pending", json!({}));
        held["mentions"].as_array().map_or(0, Vec::len)
    };
    tour.wait("toast-action");
    tour.shot("mentioned");
    tour.click("toast-action");
    tour.until("nobody to be told", |_| (held() == 0).then_some(()));
    tour.wait_gone("toast-action");
    tour.wait("toast");
    tour.shot("mention-undone");
    tour.click("field");
    tour.write("And @gra");
    tour.wait("offer Grace Hopper");
    tour.keys("enter");
    tour.wait_gone("offer Grace Hopper");
    tour.keys("secondary-enter");
    tour.wait("toast-action");
    tour.keys("alt-shift-z");
    tour.until("nobody to be told", |_| (held() == 0).then_some(()));
    tour.wait_gone("toast-action");
    let told = ask(&sample.other, "chat.mention.list", json!({ "limit": 5 }));
    assert!(!told.to_string().contains(&sample.room), "{told}");

    // The bar with the formats, which the shortcut opened, and a link by its dialog.
    tour.wait("formats");
    tour.click("bullets");
    tour.write("First");
    tour.keys("shift-enter");
    tour.click("link");
    tour.wait("link-text");
    tour.click("link-text");
    tour.write("Plan");
    tour.click("link-address");
    tour.keys("secondary-a");
    tour.write("https://example.invalid/plan");
    tour.shot("link");
    tour.click("confirm");
    tour.wait_gone("link-text");
    tour.shot("formats");
    tour.click("send");
    tour.until("the list on the server", |_| {
        (sample.last()["text"] == "- First\n[Plan](https://example.invalid/plan)").then_some(())
    });
    tour.click("format");

    // Files: chosen, dropped, one of them taken out again.
    let files = files(mark);
    tour.answer([files[0].clone()]);
    tour.click("add");
    tour.wait("add-file");
    tour.shot("plus");
    assert!(tour.wait("add-survey").bottom() < tour.wait("add").top());
    tour.click("add-file");
    tour.wait("attached plan.svg");
    tour.drop_files(files[..2].to_vec(), "composer", |_| {});
    tour.wait("to-drive notes.txt");
    tour.hover("attached notes.txt");
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("attached");
    // Only the person has them, and their Drive has none, until they say so or send the message.
    let of_room = json!({ "conversation": sample.room });
    let folder = ask(&sample.me, "chat.upload.prepare", of_room)["folder"].clone();
    let in_drive = || {
        let files = ask(&sample.me, "drive.file.list", json!({ "folder": folder }));
        let files = files.as_array().unwrap().iter();
        let names = files.map(|file| file["name"].as_str().unwrap().to_owned());
        names.collect::<Vec<_>>()
    };
    assert_eq!(in_drive(), [""; 0]);
    tour.click("look plan.svg");
    tour.wait("picture-viewer");
    tour.pass(std::time::Duration::from_millis(600));
    assert!(!tour.sees("picture-in-drive"));
    tour.shot("viewer-before");
    tour.keys("escape");
    tour.wait_gone("picture-viewer");
    tour.pass(std::time::Duration::from_millis(400));
    tour.click("take-out plan.svg");
    tour.click("to-drive notes.txt");
    tour.wait_gone("to-drive notes.txt");
    assert_eq!(in_drive(), ["notes.txt"]);
    // They wait with what is half written.
    tour.click("field");
    tour.write("With files");
    tour.pass(std::time::Duration::from_millis(900));
    leave(&mut tour);
    tour.wait_gone("composer");
    tour.click(&room);
    tour.wait("to-drive plan.svg");
    tour.wait("attached notes.txt");
    tour.shot("restored");
    tour.click("field");
    tour.keys("enter");
    // Grace cannot open them yet: the message goes once that is settled.
    tour.wait("access");
    tour.shot("access");
    tour.click("confirm");
    tour.wait_gone("access");
    let sent = tour.until("the files on the server", |_| {
        let last = sample.last();
        (last["text"] == "With files").then_some(last)
    });
    assert_eq!(sent["files"].as_array().map(Vec::len), Some(2), "{sent}");
    assert_eq!(in_drive().len(), 2);
    // The page makes the small picture as it uploads, and so does the client.
    let shown = sent["files"].as_array().unwrap().iter();
    let mut shown = shown.map(|file| (file["name"] == "plan.svg", file["preview"].is_string()));
    assert!(shown.all(|(picture, shown)| picture == shown), "{sent}");
    let input = json!({ "conversation": sample.room, "message": sent["id"] });
    let seen = ask(&sample.other, "chat.message.get", input);
    assert_eq!(seen["files"][0]["state"], "ok", "{seen}");
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("files");

    // The picture grows, and both go to this computer.
    tour.click("picture plan.svg");
    tour.wait("picture-viewer");
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("viewer");
    tour.click("zoom-in");
    tour.click("zoom-in");
    tour.wait("zoom 200%");
    tour.shot("viewer-large");
    tour.keys("0");
    tour.wait("zoom 100%");
    for (button, file) in [("save-picture", &files[0]), ("save notes.txt", &files[1])] {
        let kept = file.with_file_name(format!("kept {button}"));
        tour.answer([kept.clone()]);
        tour.click(button);
        let saved = tour.until("the saved file", |_| {
            std::fs::read(&kept).ok().filter(|saved| !saved.is_empty())
        });
        assert_eq!(saved, std::fs::read(file).unwrap(), "{button}");
        if tour.sees("picture-viewer") {
            tour.keys("escape");
            tour.wait_gone("picture-viewer");
        }
    }
    tour.click("file notes.txt");
    tour.wait("picture-viewer");
    tour.wait_gone("zoom-in");
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("viewer-text");
    tour.keys("escape");
    tour.wait_gone("picture-viewer");
    tour.pass(std::time::Duration::from_millis(400));
    tour.click("field");

    // What is half written waits for its writer.
    tour.write("Half a thou");
    tour.pass(std::time::Duration::from_millis(600));
    leave(&mut tour);
    tour.wait_gone("composer");
    tour.click(&room);
    tour.wait("composer");
    tour.write("ght");
    tour.keys("enter");
    tour.wait("message Half a thought");
}
