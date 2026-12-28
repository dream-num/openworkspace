//! What is shown while the workspace does not answer: each place says so and offers to try again, which works once the
//! workspace is back.

use crate::common::*;

#[test]
#[ignore = "needs a workspace that runs"]
fn says_that_nothing_answers() {
    for (look, language) in LOOKS {
        let name = "projects-unanswered";
        let Some((mut tour, relay)) = begin_on_a_line(name, look, language) else {
            return;
        };
        cut(&mut tour, &relay);
        tour.click("card projects");
        again(&mut tour, &relay, "list", "project Atlas opening");
        // What the app asks for as it opens comes by itself.
        tour.wait("new-project");

        cut(&mut tour, &relay);
        tour.click("project Atlas opening");
        tour.wait("retry");
        settle(&mut tour);
        tour.shot("project");
        relay.mend();
        tour.click("retry");
        // What stands in the project is asked for once it is there, and comes with it.
        tour.wait("section progress");
        settle(&mut tour);
        assert!(!tour.sees("retry"), "a part of the project did not come");
        tour.shot("parts");

        cut(&mut tour, &relay);
        tour.click("share-project");
        again(&mut tour, &relay, "share", "share-person");
        tour.keys("escape");
        tour.wait_gone("share-person");
        section(&mut tour, "communication");
        show_rooms(&mut tour);
        cut(&mut tour, &relay);
        tour.click("link-chat");
        again(&mut tour, &relay, "to-link", "find-offer");
        tour.keys("escape");
        tour.wait_gone("find-offer");

        map(&mut tour);
        cut(&mut tour, &relay);
        tour.click("compare-projects");
        again(&mut tour, &relay, "to-compare", "offers");
        cut(&mut tour, &relay);
        press_in_short(&mut tour, "offers", "compare with Atlas site");
        tour.wait("graph-again");
        settle(&mut tour);
        tour.shot("compared");
        relay.mend();
        tour.click("graph-again");
        tour.wait_gone("graph-again");
        filters(&mut tour);
        tour.wait("graph-common");
        settle(&mut tour);
        tour.shot("compared-after-all");
    }
}
