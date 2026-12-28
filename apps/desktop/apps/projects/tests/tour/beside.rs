//! The groups, the projects and the project that is open beside each other, as wide as they are drawn, and a project in
//! a window of its own.

use crate::common::*;
use ows_ui::{Language, Route, tour::Tour};
use std::time::Duration;

fn left(tour: &mut Tour, name: &str) -> f32 {
    tour.wait(name).left().into()
}
/// Draws an edge to the right by so much.
fn draw(tour: &mut Tour, edge: &str, right: f32) {
    tour.take_up(edge);
    tour.carry_by(right, 0.);
    tour.let_go();
    settle(tour);
}

fn beside(tour: &mut Tour) {
    let (first, second) = (of_now("Harbor signs"), of_now("Spring market"));
    let ids = [&first, &second].map(|title| {
        let made = workspace().call_value(
            "projects.project.create",
            &serde_json::json!({ "title": title, "summary": "What people read on their way in" }),
        );
        let made = made.unwrap_or_else(|error| panic!("a project: {error}"));
        made["id"].as_str().unwrap().to_owned()
    });
    let (one, two) = (format!("project {first}"), format!("project {second}"));
    // One click opens a project at the right of the list, and the next one in its place.
    press(tour, "projects-list", &one);
    tour.wait(&format!("name {first}"));
    tour.wait("scope all");
    settle(tour);
    settle(tour);
    tour.shot("one");
    tour.click(&two);
    tour.wait(&format!("name {second}"));
    tour.wait_gone(&format!("name {first}"));
    for part in ["communication", "people", "progress", "approvals", "graph"] {
        section(tour, part);
        tour.shot(part);
    }

    // The list is as wide as it is drawn, between a least and a most.
    let at = left(tour, "alone-grip");
    draw(tour, "alone-grip", 80.);
    let wider = left(tour, "alone-grip");
    assert!((wider - at - 80.).abs() < 8., "{at} {wider}");
    draw(tour, "alone-grip", 900.);
    let most = left(tour, "alone-grip");
    assert!(most < at + 260., "{at} {most}");
    tour.shot("widest");
    draw(tour, "alone-grip", -900.);
    let least = left(tour, "alone-grip");
    assert!(least > left(tour, "groups-grip") + 200.);
    tour.shot("narrowest");
    tour.double_click("alone-grip");
    settle(tour);
    assert!((left(tour, "alone-grip") - at).abs() < 2.);
    let groups = left(tour, "groups-grip");
    draw(tour, "groups-grip", -40.);
    assert!(left(tour, "groups-grip") < groups);
    tour.double_click("groups-grip");

    // The groups are put away and come back.
    tour.click("toggle-groups");
    tour.wait_gone("scope all");
    settle(tour);
    tour.shot("no-groups");
    tour.click("toggle-groups");
    tour.wait("scope all");

    // Another group and a search change the list, and the project stays.
    tour.click("state archived");
    tour.wait_gone(&one);
    tour.wait(&format!("name {second}"));
    tour.click("state active");
    tour.wait(&one);
    tour.click("search");
    tour.write(&first);
    tour.wait_gone(&two);
    tour.keys("secondary-a backspace");
    tour.wait(&two);

    // A schedule may have the whole window, and gives the projects their room back.
    section(tour, "progress");
    press(tour, "project progress", "view-gantt");
    tour.wait("timeline");
    press(tour, "project progress", "wide");
    tour.wait_gone(&two);
    settle(tour);
    tour.shot("schedule");
    tour.click("wide");
    tour.wait(&two);
    tour.wait("scope all");

    // A small window leaves the groups out, which lie over the list then.
    tour.resize(960., 760.);
    tour.wait_gone("scope all");
    section(tour, "overview");
    settle(tour);
    tour.shot("small");
    tour.click("toggle-groups");
    tour.wait("scope mine");
    settle(tour);
    tour.shot("small-groups");
    tour.click("scope all");
    tour.wait_gone("scope mine");
    tour.resize(1280., 800.);
    tour.wait("scope all");

    // A double click takes a project out, and the right side closes.
    tour.double_click(&one);
    tour.wait("begin-project");
    tour.wait_gone("alone-grip");
    tour.turn_to(1);
    tour.wait(&format!("name {first}"));
    settle(tour);
    settle(tour);
    tour.shot("window");
    // What leads to it goes to its window.
    tour.turn_to(0);
    go(
        tour,
        Route::of(["projects", "p", &ids[0]]).with("section", "people"),
    );
    settle(tour);
    assert!(!tour.sees("alone-grip"));
    tour.turn_to(1);
    tour.wait("project people");
    tour.keys("secondary-w");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));

    // Deleted, it closes by itself.
    for one in [one, two] {
        press(tour, "projects-list", &one);
        tour.wait("project-more");
        settle(tour);
        clear(tour);
        tour.wait_gone(&one);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn stands_beside_the_projects() {
    let looks = [
        ("clear:light", Language::Chinese),
        ("google:dark", Language::English),
    ];
    for (look, language) in looks {
        let Some(mut tour) = begin("projects-beside", look, language) else {
            return;
        };
        tour.resize(1280., 800.);
        tour.pass(Duration::from_millis(300));
        beside(&mut tour);
    }
}

/// A schedule as a chart and as a calendar, and then as a list again.
fn each_view(tour: &mut Tour, size: &str) {
    for view in ["view-gantt", "view-month"] {
        tour.click(view);
        settle(tour);
        settle(tour);
        tour.shot(&format!("{size}-{view}"));
    }
    tour.click("view-list");
    settle(tour);
}

/// The parts of a project that hold tables, plans and a map, in the least room they get and in the most. It opens the
/// first project there is and changes nothing.
#[test]
#[ignore = "needs a workspace that runs"]
fn lays_itself_out_by_its_room() {
    for (look, language) in [
        ("clear:light", Language::Chinese),
        ("google:dark", Language::English),
    ] {
        let Some(mut tour) = begin("projects-room", look, language) else {
            return;
        };
        let all = workspace().call_value("projects.project.list", &serde_json::json!({}));
        let all = all.expect("the projects");
        let Some(id) = all["goals"][0]["id"].as_str() else {
            return;
        };
        tour.resize(1280., 800.);
        go(&mut tour, Route::of(["projects", "p", id]));
        tour.wait("alone-grip");
        settle(&mut tour);
        draw(&mut tour, "alone-grip", 900.);
        let parts = ["overview", "progress", "approvals", "graph"];
        for part in parts {
            section(&mut tour, part);
            tour.shot(&format!("least-{part}"));
            if part == "progress" {
                each_view(&mut tour, "least");
            }
        }
        tour.double_click("alone-grip");
        tour.resize(960., 760.);
        settle(&mut tour);
        for part in parts {
            section(&mut tour, part);
            tour.shot(&format!("small-{part}"));
            if part == "progress" {
                each_view(&mut tour, "small");
            }
        }
        tour.resize(1560., 900.);
        settle(&mut tour);
        for part in parts {
            section(&mut tour, part);
            tour.shot(&format!("much-{part}"));
            if part == "progress" {
                each_view(&mut tour, "much");
            }
        }
    }
}
