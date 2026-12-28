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
    reach(tour, "project overview", "write-update");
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
        tour.click("write-update");
        tour.wait("update-form");
        settle(&mut tour);
        reach(&mut tour, "project overview", "update-publish");
        tour.shot("form");
        tour.click("update-more");
        settle(&mut tour);
        tour.click("update-help");
        tour.write("Somebody who knows a second printer");
        reach(&mut tour, "project overview", "update-health");
        tour.click("update-health");
        settle(&mut tour);
        let risk = text(language, "projects.updates.atRisk");
        tour.click(&format!("choose {risk}"));
        settle(&mut tour);
        tour.shot("written");
        tour.click("update-publish");
        tour.wait_gone("update-form");
        settle(&mut tour);
        let progress = own.read()["progress"].clone();
        assert_eq!(progress["updates"][0]["health"], "atRisk");
        assert_eq!(progress["pending"].as_array().map(Vec::len), Some(0));
        reach(&mut tour, "project overview", "updates");
        tour.shot("shared");

        // It asked for help, which calls for a task.
        reach(&mut tour, "project overview", "suggest-task");
        tour.click("suggest-task");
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
        tour.wait("weekly-dates");
        reach(&mut tour, "project overview", "weekly-dates");
        tour.click("weekly-dates");
        settle(&mut tour);
        reach(&mut tour, "project overview", "weekly-flow");
        tour.shot("weekly");

        // A task that is done meanwhile changes the numbers an update was begun with.
        reach(&mut tour, "project overview", "write-update");
        tour.click("write-update");
        tour.wait("update-form");
        settle(&mut tour);
        own.call("todos.item.complete", &json!({ "item": late }));
        tour.wait("update-stale");
        settle(&mut tour);
        reach(&mut tour, "project overview", "update-stale");
        tour.shot("stale");
        tour.click("update-refresh");
        tour.wait_gone("update-stale");
        tour.click("update-cancel");
        tour.wait_gone("update-form");
        drop(own);
    }
}
