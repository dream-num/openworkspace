//! What is made of a project: its graph, its approvals, reports and a review, and a policy that is cited.

use crate::common::*;
use ows_ui::{Route, tour::Tour};
use std::time::Duration;

#[test]
#[ignore = "needs a workspace that runs"]
fn follows_connections() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-graph", look, language) else {
            return;
        };
        atlas(&mut tour);
        map(&mut tour);
        tour.wait("node Write the launch page");
        tour.click("node Write the launch page");
        settle(&mut tour);
        close_evidence(&mut tour);
        filters(&mut tour);
        tour.click("mode-focus");
        settle(&mut tour);
        tour.shot("focus");
        tour.click("mode-every");
        tour.click("map-in");
        settle(&mut tour);
        tour.shot("every");
        tour.click("wide");
        settle(&mut tour);
        tour.click("map-fit");
        settle(&mut tour);
        tour.shot("wide");
        tour.click("wide");
        settle(&mut tour);
        tour.click("map-fit");
        tour.click("graph-list");
        settle(&mut tour);
        tour.shot("list");
        tour.click("find-connection");
        tour.write("grace");
        settle(&mut tour);
        tour.shot("found");
        tour.click("find-connection");
        tour.write(" of nowhere");
        settle(&mut tour);
        tour.shot("nothing");
        tour.click("graph-clear");
        settle(&mut tour);
        tour.click("compare-projects");
        settle(&mut tour);
        tour.shot("offers");
        press_in_short(&mut tour, "offers", "compare with Atlas site");
        settle(&mut tour);
        settle(&mut tour);
        tour.click("graph-map");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("compared");
        // The legend has two lines here, and hides nothing of the map.
        let legend = tour.wait("only person").top();
        let lowest = tour
            .names()
            .into_iter()
            .filter(|name| name.starts_with("node "));
        let lowest = lowest.map(|name| tour.wait(&name).bottom()).max();
        assert!(lowest.expect("points on the map") <= legend);
        filters(&mut tour);
        tour.click("graph-common");
        settle(&mut tour);
        tour.shot("common");
        tour.click("stop-comparing");
        settle(&mut tour);
        tour.wait("compare-projects");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn sees_the_requests() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-requests", look, language) else {
            return;
        };
        atlas(&mut tour);
        section(&mut tour, "approvals");
        reach(
            &mut tour,
            "project approvals",
            "request Atlas: supplier deposit",
        );
        for filter in ["mine", "others", "closed"] {
            press(
                &mut tour,
                "project approvals",
                &format!("requests {filter}"),
            );
            settle(&mut tour);
            tour.shot(filter);
        }
        tour.click("link-request");
        opens(&mut tour, "find-offer");
        settle(&mut tour);
        tour.shot("link");
        tour.keys("escape");
        settle(&mut tour);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn writes_a_report_and_a_review() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-report", look, language) else {
            return;
        };
        tour.wait("begin-project");
        fresh(&mut tour, "Tour report");
        act(&mut tour, "make-report");
        opens(&mut tour, "report-audience");
        tour.click("report-audience");
        tour.write("The board");
        tour.shot("asked");
        tour.click("confirm");
        tour.wait("open-report");
        settle(&mut tour);
        tour.shot("made");
        tour.keys("escape");
        tour.wait_gone("open-report");
        section(&mut tour, "review");
        tour.click("review-notes");
        tour.write("The supplier was booked in time.");
        tour.click("write-review");
        // Where no model answers, the review is drafted from the template: `model.rs` walks through both.
        let made = |tour: &Tour| tour.sees("review-made") || tour.sees("review-fallback");
        for _ in 0..200 {
            if made(&tour) {
                break;
            }
            tour.pass(Duration::from_millis(100));
        }
        assert!(made(&tour), "there is no review");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("review");
        section(&mut tour, "overview");
        press(&mut tour, "project overview", "records");
        settle(&mut tour);
        tour.shot("records");
        act(&mut tour, "archive-project");
        agree(&mut tour);
        tour.wait_gone("confirm");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn reads_a_policy_that_has_no_file() {
    let policies = crate::seed::policies();
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-policy", look, language) else {
            return;
        };
        tour.wait("begin-project");
        assert!(!tour.sees("my-policies"));
        let link = crate::leads::cited(&policies["Travel and expenses"]);
        go(&mut tour, link);
        tour.wait("policy-text");
        settle(&mut tour);
        tour.shot("policy");
        // Closing it leads to where the documents are, and so do a policy that is not there and the old list.
        tour.keys("escape");
        tour.wait_gone("policy-text");
        led(&mut tour, "#/shared-drives");
        go(&mut tour, crate::leads::cited("nowhere"));
        led(&mut tour, "#/shared-drives");
        go(&mut tour, Route::of(["projects", "policies"]));
        led(&mut tour, "#/shared-drives");
    }
}
