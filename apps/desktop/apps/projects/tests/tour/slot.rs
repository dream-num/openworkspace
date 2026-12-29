//! A task of a project in the Tasks app: what is said about it there is what is said in the project.

use ows_shell::testing::tour;
use ows_ui::Route;
use serde_json::json;

use crate::{common::*, own::Own};

#[test]
#[ignore = "needs a workspace that runs"]
fn talks_beside_the_to_do() {
    for (look, language) in LOOKS {
        let entries = vec![ows_projects::entry(), ows_todos::entry()];
        let name = format!("slot-{}", language.tag());
        let Some(mut tour) = tour(&name, look, language, (1360., 900.), entries) else {
            return;
        };
        let mut own = Own::new("Press talk");
        let room = own.room("Press room");
        let task = own.task("Write the announcement", json!({}));
        tour.wait("card projects");
        go(&mut tour, Route::of(["tasks", "item", &task]));
        let pane = "detail";
        tour.wait(pane);
        settle(&mut tour);
        reach(&mut tour, pane, "task-discussion");
        settle(&mut tour);
        tour.shot("empty");
        reach(&mut tour, pane, "task-rooms");
        tour.click("task-rooms");
        settle(&mut tour);
        tour.click(&format!("choose {room}"));
        settle(&mut tour);
        press(&mut tour, pane, "task-words");
        tour.write("Can we name the partners in it?");
        settle(&mut tour);
        tour.keys("cmd-enter");
        tour.wait("said Can we name the partners in it?");
        settle(&mut tour);
        reach(&mut tour, pane, "task-send");
        tour.shot("said");
        assert_eq!(own.read()["threads"][0]["taskId"], json!(task));
    }
}
