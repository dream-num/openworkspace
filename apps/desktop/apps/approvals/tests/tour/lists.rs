//! The lists, and a request that waits.

use crate::common::*;

#[test]
#[ignore = "needs a workspace that runs"]
fn lists() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-lists", look, language) else {
            return;
        };
        settle(&mut tour);
        tour.shot("waiting");
        for view in ["sent", "decided_by_me", "copied_to_me", "all", "records"] {
            tour.click(view);
            settle(&mut tour);
            tour.shot(view);
            // Every list leads to a new request. The data that is managed is not a place to begin one.
            assert_eq!(tour.sees("begin-request"), view != "records", "{view}");
        }
        tour.click("awaiting_me");
        settle(&mut tour);
        tour.click("begin-request");
        opens(&mut tour, "find-template");
        tour.click("awaiting_me");
        settle(&mut tour);
        // Any request that waits for a decision will do: the list only knows the newest of a workspace.
        // What waits in a flow opens there and not here.
        let waiting = crate::beside::listed(&mut tour, "awaiting_me", "template");
        let (title, _) = waiting.first().expect("a request that waits");
        press(&mut tour, "requests", &format!("request {title}"));
        tour.wait("approve");
        settle(&mut tour);
        tour.shot("request");
        // The list stands beside it, and a new request begins at the groups.
        assert!(tour.sees("alone-grip") && !tour.sees("begin-request"));
        // Another list beside it, where nothing may be.
        tour.click("copied_to_me");
        settle(&mut tour);
        tour.shot("list-beside");
        assert!(tour.sees("no-requests") || tour.first("request ").is_some());
    }
}

/// Walked where the organization has published no template, as when it begins.
#[test]
#[ignore = "needs a workspace that runs"]
fn begins_without_a_template() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-nothing", look, language) else {
            return;
        };
        tour.shot("inbox");
        tour.click("new-request");
        settle(&mut tour);
        settle(&mut tour);
        if !tour.sees("go-templates") {
            return;
        }
        tour.shot("none");
        tour.click("go-templates");
        tour.wait("new-template");
        settle(&mut tour);
        tour.shot("templates");
    }
}
