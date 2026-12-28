//! The list of projects and every section of one, as they are.

use crate::common::*;

#[test]
#[ignore = "needs a workspace that runs"]
fn lists_projects() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-list", look, language) else {
            return;
        };
        crate::seed::atlas();
        first(&mut tour, "project ");
        settle(&mut tour);
        tour.shot("all");
        // It may stand far below the others, who are gone once it is looked for.
        tour.click("find-project");
        tour.write("atlas");
        tour.wait("project Atlas opening");
        tour.shot("found");
        tour.click("state archived");
        settle(&mut tour);
        tour.shot("archived");
        tour.click("state active");
        for scope in ["mine", "team", "shared"] {
            tour.click(&format!("scope {scope}"));
            settle(&mut tour);
        }
        tour.shot("shared");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn looks_at_a_project() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-look", look, language) else {
            return;
        };
        atlas(&mut tour);
        settle(&mut tour);
        tour.shot("overview");
        tour.scroll("project overview", 700.);
        settle(&mut tour);
        tour.shot("overview-more");
        for name in ["communication", "people", "progress", "approvals", "graph"] {
            section(&mut tour, name);
            tour.shot(name);
        }
        for name in ["related", "reference", "review", "automation"] {
            section(&mut tour, name);
            tour.shot(name);
        }
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn looks_at_the_schedule() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-schedule", look, language) else {
            return;
        };
        atlas(&mut tour);
        section(&mut tour, "progress");
        press(&mut tour, "project progress", "plan-overview");
        settle(&mut tour);
        tour.shot("plan");
        tour.click("plan-overview");
        layout(&mut tour, "gantt");
        tour.wait("timeline");
        settle(&mut tour);
        tour.shot("timeline");
        layout(&mut tour, "calendar");
        tour.wait("month");
        settle(&mut tour);
        tour.shot("month");
        press(&mut tour, "project progress", "event-history");
        settle(&mut tour);
        tour.scroll("project progress", 2000.);
        settle(&mut tour);
        tour.shot("history");
    }
}
