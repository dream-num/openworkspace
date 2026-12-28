//! One project, apart from its tasks: the sections a person keeps, its progress as people share it, the group that
//! works on it, and what somebody sees who may only look.

use crate::common::*;
use ows_shell::testing::tour_at;
use ows_ui::{Language, Route, Words, tour::Tour};
use serde_json::{Value, json};

/// A project of the walk alone, with two tasks that both wait to be shared. It is put away when the walk is over,
/// however that ends, and its group and its chat with it.
struct Evening {
    id: String,
    title: String,
    /// They are the person's own, so they do not go with the project.
    tasks: Vec<Value>,
}
impl Evening {
    fn new(words: &str) -> Self {
        let title = of_now(words);
        let input = json!({ "title": title, "summary": "A quiet evening, with lanterns." });
        let made = call("projects.project.create", &input);
        let id = made["id"].as_str().expect("an id").to_owned();
        let mut own = Self {
            id,
            title,
            tasks: vec![],
        };
        for (version, task) in ["Ask for the square", "Find a band"].iter().enumerate() {
            let task = call("todos.item.create", &json!({ "title": task }));
            let resource = json!({
                "workspace": made["workspaceId"], "type": "todos.item", "id": task["id"],
            });
            let link = json!({
                "projectId": own.id, "resource": resource, "bindingRole": "supporting",
            });
            call("projects.project.bind", &link);
            let submit = json!({
                "projectId": own.id, "version": version, "action": "submit", "taskId": task["id"],
            });
            call("projects.progress.change", &submit);
            own.tasks.push(task["id"].clone());
        }
        own
    }
}
impl Drop for Evening {
    fn drop(&mut self) {
        let input = json!({ "projectId": self.id });
        let known = workspace().call_value("projects.project.get", &input);
        let progress = known.map_or(Value::Null, |goal| goal["progress"].clone());
        away(&self.id);
        for task in &self.tasks {
            let _ = workspace().call_value("todos.item.delete", &json!({ "item": task }));
        }
        for (made, capability, key) in [
            ("teamId", "organization.group.delete", "id"),
            ("roomId", "chat.conversation.delete", "conversation"),
        ] {
            if progress[made].is_string()
                && let Err(error) =
                    workspace().call_value(capability, &json!({ key: progress[made] }))
            {
                eprintln!("the {made} is still there: {error:?}");
            }
        }
    }
}
fn opened(tour: &mut Tour, id: &str) {
    go(tour, Route::of(["projects", "p", id]));
    tour.wait("section progress");
    settle(tour);
    settle(tour);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn keeps_a_section_in_the_line() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-sections", look, language) else {
            return;
        };
        let own = Evening::new("Tour sections");
        opened(&mut tour, &own.id);
        tour.click("more-sections");
        tour.wait("pin graph");
        settle(&mut tour);
        tour.shot("more");
        tour.click("pin graph");
        settle(&mut tour);
        tour.click("pin people");
        settle(&mut tour);
        tour.shot("pinned");
        tour.keys("escape");
        tour.wait_gone("pin graph");
        tour.wait("section graph");
        tour.wait("section people");
        // What is open stands on the menu, unless it has a place of its own in the line.
        section(&mut tour, "review");
        tour.shot("open");
        for (width, shot) in [(1440., "wide"), (700., "narrow")] {
            tour.resize(width, 860.);
            settle(&mut tour);
            tour.shot(shot);
        }
        tour.click("project-more");
        settle(&mut tour);
        tour.shot("menu");
        tour.keys("escape");
        settle(&mut tour);
        tour.resize(1360., 860.);
        settle(&mut tour);
        tour.click("more-sections");
        tour.wait("pin graph");
        settle(&mut tour);
        tour.click("pin graph");
        settle(&mut tour);
        tour.click("pin people");
        settle(&mut tour);
        tour.keys("escape");
        tour.wait_gone("pin graph");
        tour.wait_gone("section graph");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn shares_progress() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-progress", look, language) else {
            return;
        };
        let own = Evening::new("Tour progress");
        opened(&mut tour, &own.id);
        let pane = "project overview";
        reach(&mut tour, pane, "asked Find a band");
        tour.shot("waits");
        press(&mut tour, pane, "share-progress");
        tour.wait("progress-text");
        settle(&mut tour);
        // Whoever changes what the counts say writes it alone from then on.
        press(&mut tour, pane, "progress-text");
        tour.keys("cmd-a");
        tour.write("The square is asked for, and a band has said yes.");
        // One of the two is not said yet: it stays among those that wait.
        press(&mut tour, pane, "include Ask for the square");
        press(&mut tour, pane, "progress-more");
        settle(&mut tour);
        press(&mut tour, pane, "progress-next");
        tour.write("Walk the route once with the band");
        press(&mut tour, pane, "progress-help");
        tour.write("Someone who knows the office of the town");
        reach(&mut tour, pane, "publish-progress");
        tour.shot("writes");
        press(&mut tour, pane, "progress-health");
        settle(&mut tour);
        let risk = tour.update(|_, cx| cx.text("projects.updates.atRisk"));
        tour.click(&format!("choose {risk}"));
        settle(&mut tour);
        press(&mut tour, pane, "publish-progress");
        tour.wait_gone("publish-progress");
        let shared = first(&mut tour, "shared ");
        reach(&mut tour, pane, &shared);
        tour.shot("shared");
        assert!(!tour.sees("asked Find a band"), "it is still asked about");
        reach(&mut tour, pane, "asked Ask for the square");
        press(&mut tour, pane, "follow project");
        settle(&mut tour);
        tour.shot("follows");
        press(&mut tour, pane, "follow project");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn works_with_a_group() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-team-group", look, language) else {
            return;
        };
        let own = Evening::new("Tour group");
        opened(&mut tour, &own.id);
        section(&mut tour, "people");
        tour.click("make-group");
        opens(&mut tour, "group-name");
        tour.shot("asked");
        tour.click("confirm");
        tour.wait_gone("group-name");
        tour.wait(&format!("group {}", own.title));
        settle(&mut tour);
        tour.shot("made");
        // The name is taken now.
        tour.click("make-group");
        opens(&mut tour, "group-taken");
        tour.shot("taken");
        tour.keys("escape");
        tour.wait_gone("group-name");
        // The group works on the project, and its chat is where the progress is talked about.
        tour.click("share-project");
        opens(&mut tour, "project-team");
        tour.click("project-team");
        tour.wait("room-chosen");
        settle(&mut tour);
        tour.shot("team");
        tour.keys("escape");
        tour.wait_gone("project-team");
        section(&mut tour, "overview");
        reach(&mut tour, "project overview", "chat-words");
        tour.shot("chat");
    }
}

/// The app as the second person, whose session `OWS_TOUR_OTHER` names.
fn as_another(name: &str, look: &str, language: Language) -> Option<Tour> {
    let Ok(cookie) = std::env::var("OWS_TOUR_OTHER") else {
        println!(
            "{name} was left out: OWS_TOUR_OTHER names the file with the session of a second person"
        );
        return None;
    };
    let (address, _) = Tour::at()?;
    let cookie = std::fs::read_to_string(cookie).expect("OWS_TOUR_OTHER can be read");
    let entries = vec![ows_projects::entry()];
    let size = (1360., 860.);
    let mut tour = tour_at(&address, cookie.trim(), name, look, language, size, entries);
    tour.wait("card projects");
    tour.click("card projects");
    tour.wait("scope all");
    Some(tour)
}

#[test]
#[ignore = "needs a workspace that runs"]
fn only_looks() {
    for (look, language) in LOOKS {
        let Some(mut tour) = as_another("projects-reader", look, language) else {
            return;
        };
        let me = tour.update(|_, cx| ows_ui::Workspace::of(cx).me.user.id.clone());
        let own = Evening::new("Tour reader");
        let id = own.id.as_str();
        let publish = json!({
            "projectId": id, "version": 2, "action": "publish", "text": "The band has said yes.",
            "health": "onTrack", "next": "Walk the route once", "tasks": [], "confirm": true,
        });
        call("projects.progress.change", &publish);
        let grant = |only: bool| {
            json!({
                "projectId": id, "subject": { "kind": "user", "id": me }, "role": "viewer",
                "progressOnly": only,
            })
        };
        // Who may know the progress alone gets what was published, and no way to anything else.
        call("projects.project.share.grant", &grant(true));
        go(&mut tour, Route::of(["projects", "p", id]));
        tour.wait("project-published");
        settle(&mut tour);
        tour.shot("published");
        assert!(!tour.sees("section progress"), "a section is offered");

        let take = json!({
            "projectId": id, "subject": { "kind": "user", "id": me }, "progressOnly": true,
        });
        call("projects.project.share.revoke", &take);
        call("projects.project.share.grant", &grant(false));
        go(&mut tour, Route::of(["projects"]));
        opened(&mut tour, id);
        for (section_, withheld) in [
            (
                "overview",
                &["share-progress", "new-reminder", "new-report", "add-file"][..],
            ),
            ("communication", &["link-chat", "link-meeting"]),
            ("people", &["add-person", "make-group", "link-group"]),
            ("approvals", &["start-request", "link-request"]),
            ("related", &["link-more"]),
            ("review", &["write-review"]),
        ] {
            section(&mut tour, section_);
            if tour.sees("show-rooms") {
                tour.click("show-rooms");
                settle(&mut tour);
            }
            tour.shot(section_);
            let all = all_of(&mut tour, &format!("project {section_}"));
            for name in withheld {
                assert!(!all.contains(*name), "{section_} offers {name}");
            }
        }
        tour.click("project-more");
        tour.wait("copy-project-link");
        settle(&mut tour);
        tour.shot("menu");
        assert!(!tour.sees("edit-project") && !tour.sees("archive-project"));
        tour.keys("escape");
    }
}

/// Whoever works in a project of somebody else adds to all of it, and leaves its head and its people to the owner.
#[test]
#[ignore = "needs a workspace that runs"]
fn works_with_the_owner() {
    for (look, language) in LOOKS {
        let Some(mut tour) = as_another("projects-helper", look, language) else {
            return;
        };
        let me = tour.update(|_, cx| ows_ui::Workspace::of(cx).me.user.id.clone());
        let own = Evening::new("Tour helper");
        let id = own.id.as_str();
        let people = json!([{ "userId": me, "role": "contributor" }]);
        let input = json!({ "projectId": id, "participants": people });
        call("projects.project.participants.set", &input);
        go(&mut tour, Route::of(["projects"]));
        opened(&mut tour, id);
        for (section_, offered, withheld) in [
            ("overview", &["add-file"][..], &["share-progress"][..]),
            ("communication", &["link-chat", "link-meeting"], &[]),
            ("people", &[], &["add-person", "make-group", "link-group"]),
            ("approvals", &["start-request", "link-request"], &[]),
            ("related", &["link-more"], &[]),
            ("review", &["write-review"], &[]),
        ] {
            section(&mut tour, section_);
            if tour.sees("show-rooms") {
                tour.click("show-rooms");
                settle(&mut tour);
            }
            tour.shot(section_);
            let all = all_of(&mut tour, &format!("project {section_}"));
            for name in offered {
                assert!(all.contains(*name), "{section_} lacks {name}: {all:?}");
            }
            for name in withheld {
                assert!(!all.contains(*name), "{section_} offers {name}");
            }
        }
        tour.click("project-more");
        tour.wait("make-report");
        settle(&mut tour);
        tour.shot("menu");
        for name in ["edit-project", "archive-project", "copy-project-link"] {
            assert!(!tour.sees(name), "the menu offers {name}");
        }
        tour.keys("escape");

        // A task that is written there is one of the project for everybody.
        section(&mut tour, "progress");
        let add = tour.first("add-to ").unwrap_or("add-first".into());
        tour.click(&add);
        tour.wait("making");
        settle(&mut tour);
        tour.write("Hang the lanterns");
        tour.keys("enter");
        tour.wait("open Hang the lanterns");
        settle(&mut tour);
        tour.shot("added");
        let goal = call("projects.project.get", &json!({ "projectId": id }));
        assert!(goal.to_string().contains("Hang the lanterns"));
    }
}
