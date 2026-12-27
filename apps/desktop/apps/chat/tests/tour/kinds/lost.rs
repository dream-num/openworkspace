//! A file on its way while the line to the workspace is cut: it says so, and goes when it is asked to again.

use crate::{Sample, files, open_at, tours};
use ows_shell::testing::Line;
use ows_ui::{Language, tour::Tour};
use std::time::Duration;

tours!(lost);

fn lost(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let line = Line::to(&Tour::at().unwrap().0);
    let mut tour = open_at(&line.address, "chat-kind", look, language);
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("field");
    tour.pass(Duration::from_millis(600));

    line.cut();
    tour.wait("banner-offline");
    let paths = files(mark);
    tour.drop_files(paths[..2].to_vec(), "composer", |_| {});
    tour.wait("failed plan.svg");
    tour.wait("failed notes.txt");
    tour.pass(Duration::from_millis(500));
    tour.shot("file-lost");

    line.mend();
    tour.wait_gone("banner-offline");
    tour.click("again plan.svg");
    tour.wait("attached plan.svg");
    tour.click("again notes.txt");
    tour.wait("attached notes.txt");
    tour.click("field");
    tour.write("Here they are");
    tour.pass(Duration::from_millis(400));
    tour.shot("file-again");
    tour.keys("enter");
    tour.wait("access");
    tour.click("confirm");
    tour.wait("message Here they are");
    tour.wait("picture plan.svg");
    tour.pass(Duration::from_millis(600));
    tour.shot("file-sent");
}
