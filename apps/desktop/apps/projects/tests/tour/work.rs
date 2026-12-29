//! The tasks of a project as a team works with them: the table, the board and what stands above them.

use crate::{common::*, harbor::harbor};
use ows_shell::testing::{tour, tour_at};
use ows_ui::{Language, Route, tour::Tour};
use serde_json::{Value, json};

/// Opens "Harbor app" at its tasks, in a window of some size.
fn at(name: &str, (look, language): (&str, Language), size: (f32, f32)) -> Option<Tour> {
    let entries = vec![ows_projects::entry()];
    let mut tour = tour(name, look, language, size, entries)?;
    let project = harbor();
    tour.wait("card projects");
    let route = Route::of(["projects", "p", &project]).with("section", "progress");
    go(&mut tour, route);
    tour.wait("work-table");
    settle(&mut tour);
    Some(tour)
}

/// The table, wide and narrow.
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
/// The views the team keeps: groups with their sums, and a board with a lane for everybody.
#[test]
#[ignore = "needs a workspace that runs"]
fn draws_the_views() {
    for (look, language) in LOOKS {
        let name = format!("views-{}", language.tag());
        let Some(mut tour) = at(&name, (look, language), (1880., 1000.)) else {
            return;
        };
        let views = tour.names().into_iter();
        let views = views.filter(|name| name.starts_with("view "));
        for (at, view) in views.collect::<Vec<_>>().iter().enumerate() {
            tour.click(view);
            settle(&mut tour);
            settle(&mut tour);
            tour.shot(&format!("view-{at}"));
            let fold = tour.names().into_iter().find(|name| {
                name.starts_with("group ") || name.starts_with("fold ") && name.len() > 5
            });
            tour.click(&fold.expect("a group or a column"));
            settle(&mut tour);
            tour.shot(&format!("view-{at}-folded"));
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

/// What the workspace keeps of a task in a project's plan.
fn kept(project: &str, title: &str) -> Value {
    let id = task_of(project, title);
    let goal = call("projects.project.get", &json!({ "projectId": project }));
    let rows = goal["plan"]["work"]["rows"].as_array().cloned();
    let row = rows.unwrap_or_default().into_iter();
    let mut row = row.filter(|row| row["taskId"] == id.as_str());
    row.next().unwrap_or(Value::Null)
}
fn task_of(project: &str, title: &str) -> String {
    let input = json!({ "projectIds": [project], "limit": 50, "offset": 0, "filter": "open" });
    let all = call("projects.work.query", &input);
    let all = all["items"].as_array().cloned().unwrap_or_default();
    let one = all.iter().find(|one| one["title"] == title);
    let one = one.unwrap_or_else(|| panic!("{title} is not in the project: {all:?}"));
    one["taskId"].as_str().expect("its id").to_owned()
}
/// Waits until the workspace has something, which the client saves behind what it shows.
fn until(tour: &mut Tour, what: &str, done: impl Fn() -> bool) {
    for _ in 0..40 {
        if done() {
            return settle(tour);
        }
        tour.pass(std::time::Duration::from_millis(150));
    }
    panic!("{what} was not saved: {:?}", tour.names());
}

/// Tasks are written one after another, get their values in cells, by the keyboard and several at once, and what was
/// done is taken back. On the board they are carried to another column.
#[test]
#[ignore = "needs a workspace that runs"]
fn works_with_tasks() {
    for (look, language) in LOOKS {
        let name = format!("works-{}", language.tag());
        let Some(mut tour) = begin(&name, look, language) else {
            return;
        };
        tour.resize(1880., 900.);
        let own = Own::new("Quay work");
        let route = Route::of(["projects", "p", &own.id]).with("section", "progress");
        go(&mut tour, route);
        tour.click("add-first");
        for title in ["Book the hall", "Print the signs", "Send the letters"] {
            tour.wait("making");
            settle(&mut tour);
            tour.write(title);
            tour.keys("enter");
            tour.wait(&format!("open {title}"));
        }
        tour.shot("made");
        tour.keys("escape");
        tour.wait_gone("making");

        // One value, out of the list a cell opens.
        tour.click("cell stage Book the hall");
        tour.wait("choose Made");
        settle(&mut tour);
        tour.click("choose Made");
        let is_made = |title: &str| kept(&own.id, title)["stage"] == "made";
        until(&mut tour, "the stage", || is_made("Book the hall"));
        // It is copied into the cell below, and taken back.
        let at = tour.wait("cell stage Book the hall");
        tour.click_at(gpui::point(at.right() - gpui::px(4.), at.center().y));
        tour.keys("escape");
        settle(&mut tour);
        tour.keys("secondary-c down secondary-v");
        until(&mut tour, "what was pasted", || is_made("Print the signs"));
        tour.shot("pasted");
        tour.click("undo");
        until(&mut tour, "the way back", || !is_made("Print the signs"));
        tour.click("redo");
        until(&mut tour, "the way there again", || {
            is_made("Print the signs")
        });

        // A number, written where it stands. A press on nothing leaves it open, and the next letter goes into it too. One
        // on another cell saves it.
        let size = |title: &str| kept(&own.id, title)["values"][0]["values"][0].clone();
        let at = tour.wait("cell size Send the letters");
        tour.click_at(at.center());
        settle(&mut tour);
        tour.keys("escape");
        settle(&mut tour);
        tour.write("5");
        tour.wait("cell-input");
        let table = tour.wait("work-table");
        tour.click_at(gpui::point(
            table.center().x,
            table.bottom() + gpui::px(60.),
        ));
        settle(&mut tour);
        assert!(tour.sees("cell-input"), "the number is still being written");
        tour.write("2");
        tour.shot("number");
        tour.click("cell stage Print the signs");
        tour.wait_gone("cell-input");
        until(&mut tour, "the number", || size("Send the letters") == "52");
        tour.keys("escape");
        settle(&mut tour);

        // A filter that is being set stays as well, until Escape gives it up.
        tour.click("filter-work");
        tour.wait("criteria");
        settle(&mut tour);
        tour.click("preset blocked");
        tour.click_at(gpui::point(
            table.center().x,
            table.bottom() + gpui::px(60.),
        ));
        settle(&mut tour);
        assert!(tour.sees("criteria"), "the filter is still being set");
        tour.shot("filter-kept");
        tour.keys("escape");
        tour.wait_gone("criteria");

        // Another name, written in its line.
        tour.hover("row Send the letters");
        tour.click("rename Send the letters");
        tour.wait("naming");
        settle(&mut tour);
        tour.keys("secondary-a");
        tour.write("Send the invitations");
        tour.keys("enter");
        tour.wait("open Send the invitations");

        // A task under another.
        tour.right_click("open Book the hall");
        settle(&mut tour);
        tour.click("add-child");
        tour.wait("making");
        settle(&mut tour);
        tour.write("Pay the deposit");
        tour.keys("enter escape");
        tour.wait("open Pay the deposit");
        settle(&mut tour);
        let parent = json!(task_of(&own.id, "Book the hall"));
        assert_eq!(kept(&own.id, "Pay the deposit")["parentTask"], parent);
        tour.shot("under");

        // Several at once.
        for title in ["Send the invitations", "Pay the deposit"] {
            tour.hover(&format!("row {title}"));
            tour.click(&format!("select {title}"));
        }
        tour.click("batch-button");
        opens(&mut tour, "batch");
        tour.click("batch-field");
        settle(&mut tour);
        tour.shot("batch-fields");
        let priority = match language {
            Language::Chinese => "choose \u{4f18}\u{5148}\u{7ea7}",
            Language::English => "choose Priority",
        };
        tour.click(priority);
        settle(&mut tour);
        tour.click("batch choice");
        settle(&mut tour);
        let high = match language {
            Language::Chinese => "choose \u{9ad8}",
            Language::English => "choose High",
        };
        tour.click(high);
        settle(&mut tour);
        tour.shot("batch");
        tour.click("confirm");
        tour.wait_gone("confirm");
        until(&mut tour, "the priorities", || {
            let titles = ["Send the invitations", "Pay the deposit"];
            titles
                .iter()
                .all(|one| kept(&own.id, one)["priority"] == "high")
        });
        tour.shot("changed");

        // The same tasks in columns: one is carried to another, and one is moved by its menu.
        tour.click("open-view");
        tour.click("layout board");
        tour.wait("board");
        settle(&mut tour);
        tour.click("group-work");
        settle(&mut tour);
        tour.click("group stage");
        tour.wait("column Made");
        settle(&mut tour);
        assert!(!is_made("Send the invitations"));
        tour.take_up("card Send the invitations");
        tour.carry_to("card Print the signs");
        tour.shot("carried");
        tour.let_go();
        until(&mut tour, "the new column", || {
            is_made("Send the invitations")
        });
        tour.shot("dropped");
        tour.click("card-menu Send the invitations");
        settle(&mut tour);
        tour.click("move-to To do");
        until(&mut tour, "the first column", || {
            !is_made("Send the invitations")
        });
        // One more, straight into a column.
        tour.click("quick Made");
        tour.wait("making");
        settle(&mut tour);
        tour.write("Thank everyone");
        tour.keys("enter escape");
        tour.wait("card Thank everyone");
        until(&mut tour, "the column of a new task", || {
            is_made("Thank everyone")
        });
        tour.shot("quick");

        // What is open is kept as a view of the team, opens again by its name, and is deleted.
        tour.click("save-view");
        opens(&mut tour, "view-name");
        tour.keys("secondary-a");
        tour.write("Board of the walk");
        tour.click("confirm");
        tour.wait_gone("confirm");
        settle(&mut tour);
        tour.shot("saved");
        tour.click("open-view");
        settle(&mut tour);
        tour.click("keep-view");
        opens(&mut tour, "remove-view");
        tour.click("remove-view");
        agree(&mut tour);
        tour.wait_gone("confirm");
        settle(&mut tour);
        tour.shot("removed");
    }
}

/// The columns of a view: another order and width, what stays in place, a rule, an order of the tasks and groups.
#[test]
#[ignore = "needs a workspace that runs"]
fn arranges_a_view() {
    for (look, language) in LOOKS {
        let name = format!("arranges-{}", language.tag());
        let Some(mut tour) = at(&name, (look, language), (1880., 1000.)) else {
            return;
        };
        let left = |tour: &mut Tour, key: &str| tour.wait(&format!("column {key}")).left();
        // The days stand before the people by then.
        let wide = |tour: &mut Tour| left(tour, "owner") - left(tour, "due");
        assert!(left(&mut tour, "owner") < left(&mut tour, "due"));
        tour.drag("column due", "column owner", |tour| tour.shot("moved"));
        settle(&mut tour);
        assert!(
            left(&mut tour, "owner") > left(&mut tour, "due"),
            "the days stand first"
        );
        let before = wide(&mut tour);
        let edge = tour.wait("widen due").center();
        let to = gpui::point(edge.x + gpui::px(60.), edge.y);
        tour.drag_between(edge, to, |_| {});
        settle(&mut tour);
        let after = wide(&mut tour);
        assert!(
            (f32::from(after - before) - 60.).abs() < 3.,
            "{before} became {after}"
        );
        // The first column stays while the others scroll.
        tour.right_click("column due");
        settle(&mut tour);
        tour.click("freeze-here");
        settle(&mut tour);
        let stays = left(&mut tour, "due");
        tour.scroll_across("row Offline trips", 180.);
        settle(&mut tour);
        assert_eq!(left(&mut tour, "due"), stays);
        tour.shot("frozen");

        // Tasks in order of their names, and then only those that are important.
        tour.click("sort-work");
        opens(&mut tour, "criteria");
        tour.click("add-sort");
        settle(&mut tour);
        tour.shot("sort");
        tour.click("apply-rules");
        tour.wait_gone("criteria");
        settle(&mut tour);
        tour.shot("sorted");
        tour.click("search-work");
        tour.wait("work-search");
        tour.write(match language {
            Language::Chinese => "\u{9ad8}",
            Language::English => "high",
        });
        tour.wait("offer priority high");
        settle(&mut tour);
        tour.click("offer priority high");
        tour.wait("open Offline trips");
        tour.wait_gone("open Brief the support team");
        settle(&mut tour);
        tour.shot("found");
        tour.click("group-work");
        settle(&mut tour);
        tour.click("group owner");
        settle(&mut tour);
        tour.shot("grouped");
        // Nothing of this was kept: the view is as it was once it is put back.
        tour.click("open-view");
        settle(&mut tour);
        tour.click("restore-view");
        tour.wait("open Brief the support team");
        settle(&mut tour);
        assert!(
            left(&mut tour, "owner") < left(&mut tour, "due"),
            "the first order is back"
        );
    }
}

/// A field of one's own, from its kind to its options, is used in a cell, changed and deleted.
#[test]
#[ignore = "needs a workspace that runs"]
fn makes_a_field() {
    for (look, language) in LOOKS {
        let name = format!("field-{}", language.tag());
        let Some(mut tour) = begin(&name, look, language) else {
            return;
        };
        tour.resize(1880., 900.);
        let own = Own::new("Quay field");
        let route = Route::of(["projects", "p", &own.id]).with("section", "progress");
        go(&mut tour, route);
        tour.click("add-first");
        tour.wait("making");
        settle(&mut tour);
        tour.write("Book the hall");
        tour.keys("enter escape");
        tour.wait("open Book the hall");
        let fields = || {
            let goal = call("projects.project.get", &json!({ "projectId": own.id }));
            let fields = goal["plan"]["work"]["fields"].as_array().cloned();
            fields.unwrap_or_default()
        };
        tour.click("fields");
        tour.click("new-field");
        opens(&mut tour, "field-form");
        tour.click("field-name");
        tour.write("Room");
        tour.click("field-kind");
        tour.wait("kinds");
        settle(&mut tour);
        tour.click("kind single");
        settle(&mut tour);
        tour.click("option 0");
        tour.keys("secondary-a");
        tour.write("Upstairs");
        settle(&mut tour);
        tour.shot("written");
        tour.click("confirm");
        until(&mut tour, "the field", || {
            fields().iter().any(|one| one["name"] == "Room")
        });
        tour.keys("escape");
        settle(&mut tour);
        let id = fields().iter().find(|one| one["name"] == "Room").unwrap()["id"].clone();
        let id = id.as_str().unwrap().to_owned();
        let cell = format!("cell {id} Book the hall");
        if !tour.sees(&cell) {
            tour.scroll_across("row Book the hall", 900.);
            settle(&mut tour);
        }
        tour.click(&cell);
        tour.wait("choose Upstairs");
        settle(&mut tour);
        tour.click("choose Upstairs");
        until(&mut tour, "the value", || {
            !kept(&own.id, "Book the hall")["values"][0].is_null()
        });
        tour.shot("chosen");
        tour.click("fields");
        tour.click("edit-field Room");
        opens(&mut tour, "field-form");
        settle(&mut tour);
        tour.shot("used");
        tour.click("remove-field");
        settle(&mut tour);
        tour.shot("sure");
        agree(&mut tour);
        until(&mut tour, "the field that goes", || {
            !fields().iter().any(|one| one["name"] == "Room")
        });
    }
}

/// Whoever may only read a project finds its tasks, opens them and copies their links, and is offered no change.
/// `OWS_TOUR_OTHER` holds the session of somebody else.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_reader_only_looks() {
    let (Some((address, _)), Ok(other)) = (Tour::at(), std::env::var("OWS_TOUR_OTHER")) else {
        return;
    };
    let other = std::fs::read_to_string(other).expect("OWS_TOUR_OTHER names a file");
    let own = Own::new("Quay reader");
    let goal = call("projects.project.get", &json!({ "projectId": own.id }));
    let task = json!({ "title": "Paint the gate", "list": goal["scheduleId"], "projectAssignee": "", "busy": false });
    call("todos.item.create", &task);
    let people = call("organization.member.list", &json!({}));
    let people = people.as_array().expect("people");
    let grace = people.iter().find(|one| one["name"] == "Grace Hopper");
    let grace = &grace.expect("somebody who reads")["userId"];
    let reader = json!([{ "userId": grace, "role": "observer" }]);
    let input = json!({ "projectId": own.id, "participants": reader });
    call("projects.project.participants.set", &input);
    for (look, language) in LOOKS {
        let name = format!("reader-{}", language.tag());
        let entries = vec![ows_projects::entry()];
        let size = (1440., 900.);
        let mut tour = tour_at(&address, other.trim(), &name, look, language, size, entries);
        tour.wait("card projects");
        let route = Route::of(["projects", "p", &own.id]).with("section", "progress");
        go(&mut tour, route);
        tour.wait("open Paint the gate");
        settle(&mut tour);
        tour.shot("table");
        // The cells say what is in them, and none of them opens.
        let changes = [
            "add-to ",
            "add-first",
            "add-field",
            "cell ",
            "select ",
            "rename ",
        ];
        for change in changes {
            let offered = tour.first(change);
            assert!(offered.is_none(), "{offered:?} is offered to a reader");
        }
        tour.right_click("open Paint the gate");
        tour.wait("copy-link");
        settle(&mut tour);
        tour.shot("menu");
        assert!(!tour.sees("add-child"));
        tour.keys("escape");
        tour.click("open-view");
        tour.click("layout board");
        tour.wait("card Paint the gate");
        settle(&mut tour);
        tour.shot("board");
        assert!(!tour.sees("new-stage"));
    }
}
