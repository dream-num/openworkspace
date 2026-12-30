//! Which project is meant where a task is added to one and nobody says it: the one it is linked with, or else the one
//! whose meeting the person is in. The walk makes its own projects and meetings, and takes them away.

use super::*;
use jiff::{Timestamp, ToSpan};
use std::time::Duration;

struct Meant {
    tour: Tour,
    mark: String,
}

impl Meant {
    fn project(&mut self, name: &str) -> (String, String) {
        let title = format!("{name} {}", self.mark);
        let input = json!({ "title": title });
        let made = call(&mut self.tour, "projects.project.create", input);
        (made["id"].as_str().expect("an id").to_owned(), title)
    }
    /// A meeting that goes on now, in the calendar of a project.
    fn meets(&mut self, project: &str) -> Value {
        let now = Timestamp::now();
        let (start, end) = (now - 10.minutes(), now + 30.minutes());
        let at = |time: Timestamp| time.strftime("%Y-%m-%dT%H:%M:%S").to_string();
        let input = json!({
            "title": format!("Rollout {}", self.mark), "calendar": format!("project:{project}"),
            "time": { "kind": "zoned", "timeZone": "UTC", "start": at(start), "end": at(end) },
        });
        call(&mut self.tour, "calendar.event.create", input)["id"].clone()
    }
    fn over(&mut self, meeting: &Value) {
        let input = json!({ "event": meeting });
        call(&mut self.tour, "calendar.event.delete", input);
    }
    /// Opens the dialog for the task.
    fn asks(&mut self, task: &str) {
        let tour = &mut self.tour;
        tour.hover(&format!("item {task}"));
        tour.click(&format!("options {task}"));
        tour.wait("add-to-project");
        tour.click("add-to-project");
        tour.wait("collect-into");
        tour.pass(Duration::from_millis(400));
    }
    fn leaves(&mut self) {
        self.tour.keys("escape");
        self.tour.wait_gone("confirm");
    }
    fn remove(&mut self, project: &str) {
        let read = json!({ "projectId": project });
        call(&mut self.tour, "projects.project.archive", read.clone());
        let version = call(&mut self.tour, "projects.project.get", read)["version"].clone();
        let input = json!({ "projectId": project, "expectedVersion": version });
        call(&mut self.tour, "projects.project.remove", input);
    }
}

fn meant(look: &str, language: Language, mark: &str) {
    let entries = vec![ows_todos::entry()];
    let Some(tour) = tour("todos-meant", look, language, (1280., 800.), entries) else {
        return;
    };
    let mark = format!("{mark} {}", Timestamp::now().as_second());
    let mut walk = Meant { tour, mark };
    let (quay, quay_title) = walk.project("Quay");
    let (hall, hall_title) = walk.project("Market hall");
    let task = format!("Order the crane {}", walk.mark);
    let made = call(
        &mut walk.tour,
        "todos.item.create",
        json!({ "title": task }),
    );
    walk.tour.wait("card tasks");
    walk.tour.click("card tasks");
    let me = walk
        .tour
        .update(|_, cx| Workspace::of(cx).me.user.id.clone());
    let list = Route::of(["tasks", "list", &format!("primary:{me}")]);
    walk.tour.update(|window, cx| open(list, window, cx));
    walk.tour.wait(&format!("item {task}"));
    // The menu offers projects once the workspace has said that there are some.
    walk.tour.pass(Duration::from_secs(2));

    let first = walk.meets(&quay);
    walk.asks(&task);
    walk.tour.wait(&format!("into {quay_title}"));
    walk.tour.shot("meeting");
    // Another one can be chosen all the same.
    walk.tour.click("collect-into");
    walk.tour.wait(&format!("choose {hall_title}"));
    walk.tour.pass(Duration::from_millis(300));
    walk.tour.shot("change");
    walk.tour.click(&format!("choose {hall_title}"));
    walk.tour.wait(&format!("into {hall_title}"));
    walk.leaves();

    // In the meetings of two projects at once, the person says it.
    let second = walk.meets(&hall);
    walk.asks(&task);
    assert!(!walk.tour.sees(&format!("into {quay_title}")));
    assert!(!walk.tour.sees(&format!("into {hall_title}")));
    walk.tour.shot("several");
    walk.leaves();
    walk.over(&first);
    walk.over(&second);

    // Where the task is linked already comes first.
    let workspace = walk.tour.update(|_, cx| {
        let workspace = Workspace::of(cx).me.workspace.as_ref();
        workspace.map(|one| one.id.clone())
    });
    let link = json!({
        "projectId": hall, "bindingRole": "supporting",
        "resource": { "type": "todos.item", "id": made["id"], "workspace": workspace },
    });
    call(&mut walk.tour, "projects.project.bind", link);
    let first = walk.meets(&quay);
    walk.asks(&task);
    walk.tour.wait(&format!("into {hall_title}"));
    walk.leaves();

    walk.over(&first);
    let input = json!({ "item": made["id"] });
    call(&mut walk.tour, "todos.item.delete", input);
    for project in [&quay, &hall] {
        walk.remove(project);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn meant_light_in_chinese() {
    meant("clear:light", Language::Chinese, "one");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn meant_dark_in_english() {
    meant("slack.emerald:dark", Language::English, "two");
}
