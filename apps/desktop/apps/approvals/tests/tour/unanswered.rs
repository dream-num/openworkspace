//! What is shown while the workspace does not answer: each place says so and offers to try again, which works once the
//! workspace is back.

use crate::{common::*, project::new_for_atlas};
use ows_ui::{Route, tour::Tour};

/// Finds the template and opens its paper with Enter.
fn write_one(tour: &mut Tour) {
    opens(tour, "find-template");
    tour.click("find-template");
    tour.write("customer");
    tour.wait("template Time with a customer");
    settle(tour);
    tour.keys("enter");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn says_that_nothing_answers() {
    for (look, language) in LOOKS {
        let name = "approvals-unanswered";
        let Some((mut tour, relay)) = begin_on_a_line(name, look, language) else {
            return;
        };
        cut(&mut tour, &relay);
        tour.click("card approvals");
        again(&mut tour, &relay, "list", "requests");
        // What the app asks for as it opens comes by itself.
        tour.wait("analytics");
        // What waits in a flow opens there and not here.
        let waiting = crate::beside::listed(&mut tour, "awaiting_me", "template");
        let (title, _) = waiting.first().expect("a request that waits");
        let request = format!("request {title}");

        reach(&mut tour, "requests", &request);
        cut(&mut tour, &relay);
        tour.click(&request);
        again(&mut tour, &relay, "request", "leave-place");

        cut(&mut tour, &relay);
        go(&mut tour, Route::of(["approvals", "new"]));
        tour.wait("definitions-again");
        settle(&mut tour);
        tour.shot("definitions");
        relay.mend();
        tour.click("definitions-again");
        tour.wait_gone("definitions-again");
        write_one(&mut tour);
        tour.wait("paper");
        settle(&mut tour);
        reach(&mut tour, "paper", "link-requests");
        cut(&mut tour, &relay);
        tour.click("link-requests");
        again(&mut tour, &relay, "to-link", "find-request");
        tour.keys("escape");
        tour.wait_gone("find-request");
        tour.click("cancel-paper");
        tour.wait_gone("paper");

        // Neither the way it goes nor what the project has comes.
        let new = new_for_atlas(&mut tour);
        cut(&mut tour, &relay);
        go(&mut tour, new);
        tour.wait("paper");
        again(&mut tour, &relay, "way", "preview");
        press(&mut tour, "paper", "retry");
        tour.wait_gone("retry");
        reach(&mut tour, "paper", "project file Supplier offer.txt");
        tour.click("cancel-paper");
        tour.wait_gone("paper");

        cut(&mut tour, &relay);
        go(&mut tour, Route::of(["approvals", "delegations"]));
        again(&mut tour, &relay, "delegations", "delegate");
        tour.click("close-delegations");
        tour.wait_gone("delegations-page");
        cut(&mut tour, &relay);
        go(&mut tour, Route::of(["approvals", "analytics"]));
        again(&mut tour, &relay, "analytics", "export");
    }
}

/// These share what the app reads when it opens, so each begins anew.
#[test]
#[ignore = "needs a workspace that runs"]
fn says_that_no_template_came() {
    for (look, language) in LOOKS {
        for (place, shown) in [
            ("templates", "new-template"),
            ("categories", "new-category"),
            ("new", "find-template"),
        ] {
            let name = "approvals-unanswered";
            let Some((mut tour, relay)) = begin_on_a_line(name, look, language) else {
                return;
            };
            cut(&mut tour, &relay);
            go(&mut tour, Route::of(["approvals", place]));
            settle(&mut tour);
            if place == "new" && !tour.sees("retry") {
                // The templates came before the line was cut, and only what else the dialog reads did not.
                tour.wait("definitions-again");
                relay.mend();
                tour.click("definitions-again");
                tour.wait_gone("definitions-again");
                continue;
            }
            again(&mut tour, &relay, place, shown);
        }
    }
}
