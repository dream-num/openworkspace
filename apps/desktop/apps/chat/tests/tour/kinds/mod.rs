//! Every kind of thing a message can be or hold, each with a picture of its own: the list the pictures are held against
//! is made from the page's code. `OWS_TOUR_KEEP=1` leaves the rooms standing, so that the page can be looked at beside.

mod acts;
mod approval;
mod attached;
mod formats;
mod given;
mod links;
mod lost;
pub mod made;
mod moving;
mod outside;

use crate::Sample;
use ows_shell::testing::tour;
use ows_ui::{Language, tour::Tour};
use std::time::Duration;

/// The chat with this room in front, in a window that shows several messages at once.
fn enter(sample: &Sample, name: &str, look: &str, language: Language) -> Tour {
    let entries = vec![ows_chat::entry()];
    let mut tour = tour(name, look, language, (1280., 960.), entries).unwrap();
    tour.wait("app chat");
    tour.click("app chat");
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour
}

/// A picture once nothing moves any more.
fn still(tour: &mut Tour, shot: &str) {
    tour.pass(Duration::from_millis(500));
    tour.shot(shot);
}

/// Waits until a message is there whose words begin like this.
fn said(tour: &mut Tour, begins: &str) {
    let begins = format!("message {begins}");
    for _ in 0..200 {
        if tour.first(&begins).is_some() {
            return;
        }
        tour.pass(Duration::from_millis(60));
    }
    tour.wait(&begins);
}
