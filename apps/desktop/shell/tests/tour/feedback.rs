//! What a person tells about the product, with a picture. The screen is made up: it shows the client as the walk
//! pictured it a moment before. What is sent is heard by a stand-in, and no administrator gets it.

use super::plain;
use ows_client::Store;
use ows_shell::testing::{Says, tour_again};
use ows_ui::{
    Language,
    capture::{
        Capture, Devices, Film, Later, Picture, Scrap, Source, Stage, Standing, Still, Stills,
        Tell, Trouble, Wish, use_capture,
    },
    tour::Tour,
};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

/// A screen that shows one picture, or nothing at all.
struct Screen(Mutex<Result<Picture, Trouble>>);
fn at_once<T>(answer: Result<T, Trouble>) -> Later<T> {
    let (send, later) = futures_channel::oneshot::channel();
    let _ = send.send(answer);
    later
}
impl Capture for Screen {
    fn stills(&self, _: bool) -> Later<Stills> {
        let picture = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        at_once(picture.clone().map(|picture| {
            let (width, height) = (picture.width as i32, picture.height as i32);
            let window = Standing {
                name: "Open Workspace".into(),
                left: 0,
                top: 0,
                width,
                height,
            };
            let still = Still {
                display: 1,
                picture,
                windows: vec![window],
            };
            Stills::Displays(vec![still])
        }))
    }
    fn leaves_us_out(&self) -> bool {
        true
    }
    fn devices(&self) -> Later<Devices> {
        at_once(Err(Trouble::Unsupported))
    }
    fn sources(&self) -> Later<Vec<Source>> {
        at_once(Err(Trouble::Unsupported))
    }
    fn hears_computer(&self) -> bool {
        false
    }
    fn open(&self, _: Wish) -> Later<Arc<dyn Stage>> {
        at_once(Err(Trouble::Unsupported))
    }
    fn film(&self, _: PathBuf, _: Tell<Picture>) -> Later<Arc<dyn Film>> {
        at_once(Err(Trouble::Unsupported))
    }
}

fn walk(look: &str, language: Language) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let says = Says::to(&address, &cookie);
    let sent = json!({ "id": "fb_walk", "labels": ["feedback", "bug"], "hasScreenshot": true,
        "screenshotEdited": true, "reporterIncluded": false, "category": "bug", "createdAt": 0,
        "summary": "", "description": "", "pagePath": "#/plain", "workspaceId": "default",
        "reporterUserId": null });
    says.answer("admin.feedback.submit", sent);
    let kept = (says.address.as_str(), cookie.as_str(), Store::in_memory());
    let entries = vec![plain()];
    let mut tour = tour_again(kept, "feedback", look, language, (1280., 900.), entries);
    let scrap = Scrap::new("png").expect("a place for a picture");
    let file = scrap.path().to_owned();
    // Four fields of color: what is taken of them can be told from what is not.
    let row = |right: [u8; 4], left: [u8; 4]| [left.repeat(640), right.repeat(640)].concat();
    let above = row([240, 214, 170, 255], [250, 240, 230, 255]);
    let below = row([180, 220, 190, 255], [235, 235, 235, 255]);
    let picture = Picture::new(1280, 800, [above.repeat(400), below.repeat(400)].concat());
    std::fs::write(&file, picture.png().expect("a file")).expect("the picture is kept");
    let screen = Arc::new(Screen(Mutex::new(Err(Trouble::Other("walk".into())))));
    tour.update(|_, cx| use_capture(screen.clone(), cx));

    tour.wait("app plain");
    tour.click("me");
    tour.click("account-feedback");
    tour.wait("feedback-take");
    tour.click("summary");
    tour.write("The list of rooms jumps");
    tour.click("details");
    tour.write("I expected it to stay where it was while a message arrives.");
    tour.shot("without");

    // The screen says no: the dialog is there again with everything that was written.
    tour.click("feedback-take");
    tour.wait_gone("feedback-take");
    tour.wait("problem");
    tour.wait("feedback-take");
    tour.shot("refused");

    // The person thinks better of it, and then clicks the client's window.
    *screen.0.lock().unwrap() = Ok(picture);
    tour.click("feedback-take");
    tour.turn_to(1);
    tour.wait("region");
    tour.keys("escape");
    tour.turn_to(0);
    tour.wait("feedback-take");
    tour.click("feedback-take");
    tour.turn_to(1);
    tour.wait("region");
    tour.shot("screen");
    tour.click("region");
    tour.turn_to(0);
    tour.wait("feedback-picture");
    assert!(!tour.sees("feedback-edited"));
    tour.shot("with");

    // Something is drawn on it, which the list says.
    tour.click("feedback-edit");
    tour.wait("annotator-stage");
    tour.click("ui.annotator.mosaic");
    let stage = tour.wait("annotator-stage");
    let at =
        |x: f32, y: f32| stage.origin + gpui::point(stage.size.width * x, stage.size.height * y);
    tour.drag_between(at(0.35, 0.35), at(0.65, 0.65), |_| {});
    tour.shot("drawn-on");
    tour.click("annotator-done");
    tour.wait("feedback-edited");
    tour.click("goes-along");
    tour.shot("edited");

    // It can go again, and another come from a file.
    tour.click("feedback-remove");
    tour.wait("feedback-choose");
    tour.answer([file.with_file_name("nothing.png")]);
    tour.click("feedback-choose");
    tour.wait("problem");
    tour.answer([file]);
    tour.click("feedback-choose");
    tour.wait("feedback-picture");
    tour.wait_gone("problem");
    tour.click("feedback-send");
    tour.wait("feedback-close");
    tour.shot("sent");
    let heard = says.heard("admin.feedback.submit");
    let [heard] = heard.as_slice() else {
        panic!("sent {} times", heard.len());
    };
    let address = heard["screenshotDataUrl"].as_str().unwrap_or_default();
    assert!(address.starts_with("data:image/png;base64,"));
    assert_eq!(heard["screenshotEdited"], false);
    assert_eq!(heard["pagePath"], "#/plain");
    assert_eq!(heard["includeReporter"], false);
    tour.click("feedback-close");
    tour.wait_gone("feedback-close");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_picture_light_in_chinese() {
    walk("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_picture_dark_in_english() {
    walk("clear:dark", Language::English);
}
