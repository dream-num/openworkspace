//! What Projects shows beside one project: the list with its scopes, the next steps of all projects, a team's
//! overview, portfolios, and a project that begins with the layout of another. Each walk looks at projects that are
//! there, and what it makes is gone when it is over.

use crate::common::*;
use ows_ui::{Language, Route, tour::Tour};
use serde_json::{Value, json};

const LOOKS_ALIKE: [(&str, Language); 2] = [
    ("google:light", Language::English),
    ("clear:dark", Language::Chinese),
];
const FILTERS: [&str; 7] = [
    "mine",
    "waiting",
    "open",
    "late",
    "blocked",
    "unscheduled",
    "workload",
];

fn call(id: &str, input: &Value) -> Value {
    let answer = workspace().call_value(id, input);
    answer.unwrap_or_else(|error| panic!("{id}: {error:?}"))
}

/// A project of the walk alone, with a layout, milestones and two tasks that hang together. It is put away when the
/// walk is over, however that ends.
struct Own {
    id: String,
    title: String,
}
impl Own {
    fn new(words: &str) -> Self {
        let title = of_now(words);
        let made = call("projects.project.create", &json!({ "title": title }));
        let id = made["id"].as_str().expect("a project").to_owned();
        let own = Self { id, title };
        let mark = |id: &str, title: &str, date: &str| json!({ "id": id, "title": title, "date": date, "done": true, "taskIds": [] });
        let stage =
            |id: &str, name: &str, color: &str| json!({ "id": id, "name": name, "color": color });
        let plan = json!({
            "dependencies": [],
            "milestones": [
                mark("trial", "Trial run", "2026-02-27"),
                mark("live", "Go live", "2026-03-31"),
            ],
            "work": {
                "stages": [stage("todo", "To do", "slate"), stage("made", "Made", "green")],
                "fields": [{ "id": "size", "name": "Size", "kind": "number", "options": [], "required": true, "defaults": ["3"] }],
                "rows": [], "views": [],
            },
        });
        let input =
            json!({ "projectId": own.id, "plan": plan, "expectedVersion": made["version"] });
        call("projects.project.update", &input);
        own
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        away(&self.id);
    }
}
/// Puts a project away and deletes it. The walk may be ending with a failure already, so this one only tells of its own.
fn away(id: &str) {
    let gone = workspace()
        .call_value("projects.project.archive", &json!({ "projectId": id }))
        .and_then(|goal| {
            let input = json!({ "projectId": id, "expectedVersion": goal["version"] });
            workspace().call_value("projects.project.remove", &input)
        });
    if let Err(error) = gone {
        eprintln!("the project {id} is still there: {error:?}");
    }
}
fn named(title: &str) -> Option<String> {
    let input = json!({ "query": title, "cards": true });
    let all = call("projects.project.list", &input);
    Some(all["cards"][0]["id"].as_str()?.to_owned())
}

/// A project that is over.
fn over() -> Option<String> {
    let input = json!({ "state": "archived", "cards": true, "limit": 1 });
    let all = call("projects.project.list", &input);
    Some(all["cards"][0]["title"].as_str()?.to_owned())
}

/// The project whose tasks belong to several people: the walks only look at it.
fn busiest() -> (String, String) {
    let all = call(
        "projects.project.list",
        &json!({ "state": "active", "cards": true, "limit": 50 }),
    );
    let all = all["cards"].as_array().expect("projects").iter();
    let tasks = |card: &Value| {
        let input =
            json!({ "projectIds": [card["id"]], "limit": 1, "offset": 0, "filter": "open" });
        call("projects.work.query", &input)["total"].as_i64()
    };
    let card = all.max_by_key(|card| tasks(card)).expect("a project");
    let text = |at: &str| card[at].as_str().expect("its name").to_owned();
    (text("id"), text("title"))
}

#[test]
#[ignore = "needs a workspace that runs"]
fn finds_projects() {
    let own = Own::new("Quay list");
    let line = format!("project {}", own.title);
    for (look, language) in LOOKS_ALIKE {
        let Some(mut tour) = begin("projects-find", look, language) else {
            return;
        };
        tour.resize(1440., 900.);
        tour.wait(&line);
        settle(&mut tour);
        tour.shot("all");
        // The workspace searches. Without a result the page says so, and nothing else is offered.
        tour.click("find-project");
        tour.write(&own.title);
        tour.wait(&line);
        tour.write(" nowhere");
        tour.wait("no-projects");
        settle(&mut tour);
        tour.shot("none");
        tour.keys("secondary-a backspace");
        tour.wait(&line);
        // Those that are over stand apart from whose they are.
        tour.click("state archived");
        tour.wait_gone(&line);
        settle(&mut tour);
        tour.shot("archived");
        tour.click("scope mine");
        settle(&mut tour);
        assert!(!tour.sees(&line), "the state stays when the scope changes");
        tour.click("state active");
        tour.wait(&line);
        for scope in ["shared", "team"] {
            tour.click(&format!("scope {scope}"));
            settle(&mut tour);
            tour.shot(scope);
        }
        tour.click("scope all");
        tour.wait(&line);
        tour.resize(700., 860.);
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("narrow");
        // Beside an open project they have the same two states.
        tour.resize(1440., 900.);
        settle(&mut tour);
        press(&mut tour, "projects-list", &line);
        tour.wait("alone-grip");
        settle(&mut tour);
        tour.shot("beside");
        tour.click("state archived");
        tour.wait_gone(&line);
        tour.click("state active");
        tour.wait(&line);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn reviews_the_next_steps() {
    let Some(_) = Tour::at() else { return };
    let (team, title) = busiest();
    for (look, language) in LOOKS_ALIKE {
        let Some(mut tour) = begin("projects-focus", look, language) else {
            return;
        };
        tour.resize(1440., 900.);
        tour.click("my-focus");
        tour.wait("focus mine");
        for filter in FILTERS {
            tour.click(&format!("focus {filter}"));
            settle(&mut tour);
            settle(&mut tour);
            tour.shot(filter);
        }
        // Whoever is chosen out of the workload has their open tasks alone, until that is taken back.
        let one = first(&mut tour, "tasks of ");
        press(&mut tour, "focus", &one);
        tour.wait("clear-owner");
        settle(&mut tour);
        tour.shot("one-person");
        tour.click("clear-owner");
        tour.wait_gone("clear-owner");
        tour.resize(700., 860.);
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("narrow");
        tour.click("focus workload");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("narrow-workload");
        tour.resize(1440., 900.);

        // The overview of a team begins with everybody's open tasks, and leads to one of them.
        go(&mut tour, Route::of(["projects", "team", &team]));
        tour.wait("copy-overview");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("team");
        tour.click("copy-overview");
        settle(&mut tour);
        tour.shot("copied");
        let task = first(&mut tour, "task ");
        press(&mut tour, "focus", &task);
        tour.wait(&format!("name {title}"));
        tour.wait("scope all");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn keeps_portfolios() {
    let own = Own::new("Quay portfolio");
    let (_, busy) = busiest();
    for (look, language) in LOOKS_ALIKE {
        let Some(mut tour) = begin("projects-portfolio", look, language) else {
            return;
        };
        tour.resize(1440., 900.);
        tour.click("my-portfolio");
        tour.wait("create-portfolio");
        settle(&mut tour);
        tour.shot("following");
        let name = of_now("Harbor");
        tour.click("create-portfolio");
        tour.wait("portfolio-name");
        tour.write(&name);
        for title in [&own.title, &busy] {
            tour.click("find-projects");
            tour.keys("secondary-a");
            tour.write(title);
            let line = format!("choose {title}");
            tour.wait(&line);
            settle(&mut tour);
            tour.click(&line);
        }
        settle(&mut tour);
        tour.shot("choose");
        tour.click("save-portfolio");
        tour.wait(&format!("card {busy}"));
        tour.wait(&format!("card {}", own.title));
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("made");
        tour.click("workload");
        tour.wait("focus workload");
        settle(&mut tour);
        tour.click("focus workload");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("tasks");
        tour.click("workload");
        tour.wait_gone("focus workload");
        tour.resize(700., 860.);
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("narrow");
        tour.resize(1440., 900.);
        settle(&mut tour);

        // One of the two goes out of it.
        tour.click("edit-portfolio");
        tour.wait("portfolio-name");
        tour.click("find-projects");
        tour.write(&own.title);
        let line = format!("choose {}", own.title);
        tour.wait_gone(&format!("choose {busy}"));
        settle(&mut tour);
        tour.click(&line);
        tour.click("save-portfolio");
        tour.wait_gone(&format!("card {}", own.title));
        tour.wait(&format!("card {busy}"));
        // The first press asks.
        tour.click("delete-portfolio");
        settle(&mut tour);
        tour.shot("sure");
        tour.click("delete-portfolio");
        tour.wait_gone("delete-portfolio");
        tour.wait_gone(&format!("card {busy}"));
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn begins_with_a_layout() {
    let own = Own::new("Quay layout");
    for (look, language) in LOOKS_ALIKE {
        let Some(mut tour) = begin("projects-template", look, language) else {
            return;
        };
        tour.resize(1440., 900.);
        let title = of_now("Quay again");
        tour.wait("begin-project");
        tour.click("begin-project");
        opens(&mut tour, "project-name");
        tour.shot("form");
        tour.write(&title);
        tour.click("template-fold");
        tour.wait("find-template");
        tour.click("find-template");
        tour.write(&own.title);
        settle(&mut tour);
        settle(&mut tour);
        tour.click("template");
        settle(&mut tour);
        tour.click(&format!("choose {}", own.title));
        tour.wait("template-work");
        reach(
            &mut tour,
            "project-form",
            "template mark Go live 2026-03-31",
        );
        tour.shot("template");
        // The last milestone goes to the chosen day, and the other one with it.
        reach(&mut tour, "project-form", "template-end");
        tour.some_day("template-end");
        tour.wait_gone("template mark Go live 2026-03-31");
        tour.scroll("project-form", 2000.);
        settle(&mut tour);
        tour.shot("rest");
        if let Some(past) = over() {
            // It shows how much of each it had, and gives nothing.
            press(&mut tour, "project-form", "reference-fold");
            press(&mut tour, "project-form", "find-past");
            tour.write(&past);
            let line = format!("learn from {past}");
            press(&mut tour, "project-form", &line);
            reach(&mut tour, "project-form", "learned");
            settle(&mut tour);
            tour.shot("reference");
            press(&mut tour, "project-form", &line);
            tour.wait_gone("learned");
        }
        tour.click("confirm");
        tour.wait("section progress");
        tour.wait_gone("confirm");
        settle(&mut tour);
        let id = named(&title).expect("the new project");
        let made = call("projects.project.get", &json!({ "projectId": id }));
        let plan = &made["plan"];
        assert_eq!(plan["work"]["stages"][1]["name"], "Made");
        assert_eq!(plan["work"]["fields"][0]["name"], "Size");
        assert_ne!(plan["work"]["fields"][0]["required"], true);
        let day = |at: usize| {
            let date = plan["milestones"][at]["date"].as_str().expect("a day");
            date.parse::<jiff::civil::Date>().expect("a day")
        };
        assert!(day(1) > jiff::civil::date(2026, 3, 31));
        assert_eq!((day(1) - day(0)).get_days(), 32);
        assert_eq!(plan["milestones"][1]["done"], false);
        away(&id);
    }
}

/// With people a group is made for them, unless that is not wanted: they take part through it.
#[test]
#[ignore = "needs a workspace that runs"]
fn begins_with_a_group() {
    for (look, language) in LOOKS_ALIKE {
        let Some(mut tour) = begin("projects-group", look, language) else {
            return;
        };
        tour.resize(1440., 900.);
        let title = of_now("Quay people");
        tour.wait("begin-project");
        tour.click("begin-project");
        opens(&mut tour, "project-name");
        tour.write(&title);
        reach(&mut tour, "project-form", "project-people");
        tour.click("project-people");
        tour.write("grace");
        tour.wait("found Grace Hopper");
        tour.click("found Grace Hopper");
        settle(&mut tour);
        tour.scroll("project-form", 2000.);
        settle(&mut tour);
        tour.shot("group");
        tour.click("confirm");
        tour.wait("section progress");
        tour.wait_gone("confirm");
        settle(&mut tour);
        let id = named(&title).expect("the new project");
        let made = call("projects.project.get", &json!({ "projectId": id }));
        let (group, room) = (&made["progress"]["teamId"], &made["progress"]["roomId"]);
        away(&id);
        assert!(group.is_string(), "the project knows its group");
        assert!(room.is_string(), "the project knows its chat");
        let team = made["teamMembers"].as_array().expect("who is in it");
        assert!(team.iter().any(|one| one["name"] == "Grace Hopper"));
        call("organization.group.delete", &json!({ "id": group }));
        call("chat.conversation.delete", &json!({ "conversation": room }));
    }
}
