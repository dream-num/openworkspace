//! How a project is going: an update that is written and shared, the risk that is looked at before, the tasks that go
//! into it, and what the project calls for.

use ows_ui::tour::Tour;
use serde_json::json;

use crate::{
    common::*,
    own::{Own, text},
};

fn overview(tour: &mut Tour, own: &Own) {
    project(tour, &own.title);
    section(tour, "overview");
    reach(tour, "project overview", "share-progress");
    settle(tour);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn shares_how_it_goes() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-updates", look, language) else {
            return;
        };
        let own = Own::new("Update day");
        let today = jiff::ZonedDateTime::now().date();
        let day = |days: i64| today.saturating_add(jiff::ToSpan::days(days)).to_string();
        let late = own.task("Order the paper", json!({ "due": day(-2) }));
        let next = own.task("Print the programs", json!({ "due": day(3) }));
        own.plan(|plan| plan["dependencies"] = json!([{ "before": late, "after": next }]));
        let read = own.read();
        own.call(
            "projects.progress.change",
            &json!({
                "action": "submit", "projectId": own.id, "taskId": next,
                "version": read["progress"]["version"].as_i64().unwrap_or(0),
            }),
        );
        overview(&mut tour, &own);
        tour.shot("before");
        tour.click("share-progress");
        settle(&mut tour);
        reach(&mut tour, "project overview", "publish-progress");
        tour.shot("form");
        press(&mut tour, "project overview", "progress-more");
        settle(&mut tour);
        press(&mut tour, "project overview", "progress-help");
        tour.write("Somebody who knows a second printer");
        reach(&mut tour, "project overview", "progress-health");
        tour.click("progress-health");
        settle(&mut tour);
        let risk = text(language, "projects.updates.atRisk");
        tour.click(&format!("choose {risk}"));
        settle(&mut tour);
        tour.shot("written");
        tour.click("publish-progress");
        tour.wait_gone("publish-progress");
        settle(&mut tour);
        let progress = own.read()["progress"].clone();
        assert_eq!(progress["updates"][0]["health"], "atRisk");
        assert_eq!(progress["pending"].as_array().map(Vec::len), Some(0));
        let shared = first(&mut tour, "shared ");
        reach(&mut tour, "project overview", &shared);
        tour.shot("shared");

        // It asked for help, which calls for a task.
        reach(&mut tour, "project overview", "next-step");
        tour.click("next-step");
        tour.wait("idea-title");
        settle(&mut tour);
        reach(&mut tour, "project overview", "idea-add");
        tour.shot("idea");
        tour.click("idea-add");
        tour.wait("idea-open");
        settle(&mut tour);
        reach(&mut tour, "project overview", "weekly");
        tour.click("weekly");
        settle(&mut tour);
        tour.wait("plan-week");
        reach(&mut tour, "project overview", "plan-week");
        tour.click("plan-week");
        settle(&mut tour);
        reach(&mut tour, "project overview", "make-week");
        tour.shot("weekly");

        // A task that is done meanwhile changes the numbers an update was begun with.
        reach(&mut tour, "project overview", "share-progress");
        tour.click("share-progress");
        settle(&mut tour);
        reach(&mut tour, "project overview", "progress-text");
        own.call("todos.item.complete", &json!({ "item": late }));
        tour.wait("take-in");
        settle(&mut tour);
        reach(&mut tour, "project overview", "take-in");
        tour.shot("stale");
        tour.click("take-in");
        tour.wait_gone("take-in");
        press(&mut tour, "project overview", "leave-progress");
        tour.wait_gone("leave-progress");
        drop(own);
    }
}
