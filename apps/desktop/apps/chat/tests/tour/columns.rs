//! The three columns: the groups, the list of the one that is open, and the conversation beside it.

use crate::{Sample, open, tours};
use ows_ui::{Language, tour::Tour};
use std::time::Duration;

tours!(columns);

fn columns(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    sample.say(&sample.other, "Which way is the hall?");
    let mut tour = open("chat-columns", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("message Which way is the hall?");
    // Another group changes the list, and leaves the conversation open.
    for group in [
        "go spaces",
        "go direct",
        "go apps",
        "go alternate_email",
        "go star",
    ] {
        tour.click(group);
        tour.pass(Duration::from_millis(500));
        tour.shot(&group[3..]);
        tour.wait("composer");
    }
    tour.click("go spaces");
    tour.wait(&room);

    // Both lines are drawn, as far as their ends, and stand where they were after two clicks.
    for (grip, name) in [("groups-grip", "groups"), ("list-grip", "list")] {
        let line = |tour: &mut Tour| f32::from(tour.wait(grip).center().x);
        let draw = |tour: &mut Tour, by: f32| {
            tour.take_up(grip);
            tour.carry_by(by, 0.);
            tour.let_go();
            tour.pass(Duration::from_millis(400));
            line(tour)
        };
        let stood = line(&mut tour);
        let stands = draw(&mut tour, 40.);
        assert!(
            (30. ..50.).contains(&(stands - stood)),
            "{name}: {stood} {stands}"
        );
        let most = draw(&mut tour, 400.);
        tour.shot(&format!("{name}-wide"));
        let least = draw(&mut tour, -600.);
        tour.shot(&format!("{name}-narrow"));
        assert!(
            (100. ..260.).contains(&(most - least)),
            "{name}: {least} {most}"
        );
        tour.double_click(grip);
        tour.pass(Duration::from_millis(400));
        assert!(
            (line(&mut tour) - stood).abs() < 1.,
            "{name} stands where it was"
        );
    }

    // The groups go away, and come back.
    tour.click("toggle-groups");
    tour.wait_gone("side");
    tour.wait(&room);
    tour.pass(Duration::from_millis(400));
    tour.shot("without-groups");
    tour.click("toggle-groups");
    tour.wait("go home");

    // Where there is no room for all three the groups lie over the list while they are asked for.
    tour.resize(820., 720.);
    tour.wait_gone("side");
    tour.wait("composer");
    tour.shot("tight");
    tour.click("toggle-groups");
    tour.wait("go home");
    tour.pass(Duration::from_millis(400));
    tour.shot("over");
    tour.click("go spaces");
    tour.wait_gone("side");
}
