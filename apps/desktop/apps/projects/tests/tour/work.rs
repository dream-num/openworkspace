//! The tasks of a project as a team works with them: the table, the board and what stands above them.

use crate::common::*;
use ows_shell::testing::tour;
use ows_ui::{Language, Route, tour::Tour};

/// Opens a project of the workspace at its tasks, in a window of some size.
fn at(name: &str, (look, language): (&str, Language), size: (f32, f32)) -> Option<Tour> {
    let project = std::env::var("OWS_PROJECT").ok()?;
    let entries = vec![ows_projects::entry()];
    let mut tour = tour(name, look, language, size, entries)?;
    tour.wait("card projects");
    let route = Route::of(["projects", "p", &project]).with("section", "progress");
    go(&mut tour, route);
    tour.wait("work-table");
    settle(&mut tour);
    Some(tour)
}

/// The project `OWS_PROJECT` of a workspace that runs: it is looked at and not changed.
#[test]
#[ignore = "needs a workspace that runs"]
fn draws_the_table() {
    let sizes = [("wide", (1440., 900.)), ("narrow", (700., 900.))];
    for (look, language) in LOOKS {
        for (size, room) in sizes {
            let name = format!("{size}-{}", language.tag());
            let Some(mut tour) = at(&name, (look, language), room) else {
                return;
            };
            tour.shot("table");
        }
    }
}

/// What opens above the tasks: menus and panels, with nothing in them applied.
#[test]
#[ignore = "needs a workspace that runs"]
fn opens_the_tools() {
    for (look, language) in LOOKS {
        let name = format!("tools-{}", language.tag());
        let Some(mut tour) = at(&name, (look, language), (1440., 900.)) else {
            return;
        };
        for (tool, shown) in [
            ("open-view", "keep-view"),
            ("new-view", "copy-view"),
            ("all-views", "choose-view plain"),
            ("filter-work", "criteria"),
            ("sort-work", "criteria"),
            ("group-work", "group stage"),
            ("view-options-button", "view-options"),
        ] {
            tour.click(tool);
            tour.wait(shown);
            settle(&mut tour);
            if tool == "filter-work" {
                tour.click("add-filter");
                tour.click("preset blocked");
                settle(&mut tour);
            }
            tour.shot(tool);
            tour.keys("escape");
            tour.wait_gone(shown);
        }
        tour.click("search-work");
        tour.wait("work-search");
        tour.write("hi");
        settle(&mut tour);
        tour.shot("search");
        tour.click("close-search");
        tour.click("widen owner");
        tour.right_click("open Brief the support team");
        settle(&mut tour);
        tour.shot("row-menu");
        tour.keys("escape");
        tour.right_click("column due");
        settle(&mut tour);
        tour.shot("column-menu");
        tour.keys("escape");
        tour.click("new-view");
        tour.click("layout board");
        tour.wait("view-name");
        settle(&mut tour);
        tour.shot("save-view");
        tour.keys("escape");
    }
}

/// The same tasks as cards: the columns, their menus, a card's menu, and the lanes across them.
#[test]
#[ignore = "needs a workspace that runs"]
fn draws_the_board() {
    for (look, language) in LOOKS {
        for (kind, size) in [("wide", (1440., 900.)), ("narrow", (760., 860.))] {
            let name = format!("board-{kind}-{}", language.tag());
            let Some(mut tour) = at(&name, (look, language), size) else {
                return;
            };
            tour.click("open-view");
            tour.click("layout board");
            tour.wait("board");
            settle(&mut tour);
            tour.shot("board");
            if kind == "narrow" {
                continue;
            }
            tour.click("card-menu Brief the support team");
            settle(&mut tour);
            tour.shot("card-menu");
            tour.keys("escape");
            tour.click("column-menu In progress");
            settle(&mut tour);
            tour.shot("column-menu");
            tour.keys("escape");
            tour.click("day Brief the support team");
            tour.wait("due-form");
            settle(&mut tour);
            tour.shot("day");
            tour.keys("escape");
            tour.click("quick In progress");
            tour.wait("making");
            settle(&mut tour);
            tour.shot("quick");
            tour.keys("escape");
            tour.click("view-options-button");
            tour.wait("view-options");
            settle(&mut tour);
            tour.shot("options");
            tour.keys("escape");
        }
    }
}
/// The dialog of the fields, a field that is there, a new one with its kinds, and what each kind asks for.
#[test]
#[ignore = "needs a workspace that runs"]
fn draws_the_fields() {
    for (look, language) in LOOKS {
        let name = format!("fields-{}", language.tag());
        let Some(mut tour) = at(&name, (look, language), (1440., 900.)) else {
            return;
        };
        tour.click("fields");
        tour.wait("fields-list");
        settle(&mut tour);
        tour.shot("fields");
        tour.click("edit-field Area");
        tour.wait("field-form");
        settle(&mut tour);
        tour.shot("area");
        tour.click("color 0");
        settle(&mut tour);
        tour.shot("color");
        tour.keys("escape");
        tour.keys("escape");
        tour.wait_gone("field-form");
        tour.click("fields");
        tour.click("new-field");
        tour.wait("field-form");
        settle(&mut tour);
        tour.shot("new");
        for kind in [
            "cycle", "formula", "rollup", "lookup", "currency", "date", "person",
        ] {
            tour.click("field-kind");
            tour.wait("kinds");
            settle(&mut tour);
            if kind == "cycle" {
                tour.shot("kinds");
            }
            tour.click(&format!("kind {kind}"));
            settle(&mut tour);
            tour.shot(kind);
        }
    }
}
