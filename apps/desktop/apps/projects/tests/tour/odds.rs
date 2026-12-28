//! What the other walks leave out: taking a request back out of a project, the day of a reminder, and meeting about a
//! task.

use crate::common::*;

#[test]
#[ignore = "needs a workspace that runs"]
fn takes_a_request_out_again() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-unlink", look, language) else {
            return;
        };
        tour.wait("begin-project");
        fresh(&mut tour, "Tour unlink");
        section(&mut tour, "approvals");
        tour.click("link-request");
        opens(&mut tour, "find-offer");
        settle(&mut tour);
        let offer = first(&mut tour, "offer ");
        tour.click(&offer);
        settle(&mut tour);
        tour.shot("chosen");
        agree(&mut tour);
        tour.wait_gone("confirm");
        let request = offer.replacen("offer", "request", 1);
        tour.wait(&request);
        settle(&mut tour);
        tour.shot("linked");
        tour.click(&request);
        opens(&mut tour, "unlink-request");
        tour.shot("request");
        tour.click("unlink-request");
        agree(&mut tour);
        tour.wait_gone(&request);
        settle(&mut tour);
        tour.shot("unlinked");

        section(&mut tour, "overview");
        press(&mut tour, "project overview", "new-reminder");
        opens(&mut tour, "remind-words");
        tour.click("remind-words");
        tour.write("Ask for the proof");
        tour.some_day("remind-day");
        reach(&mut tour, "project overview", "leave-reminder");
        tour.shot("reminder");
        tour.click("leave-reminder");
        tour.wait_gone("remind-words");
        clear(&mut tour);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn meets_about_a_task() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin_with_days("projects-about", look, language) else {
            return;
        };
        atlas(&mut tour);
        // Later is an event of Calendar, now is a dialog.
        let ways = [
            ("task-schedule-meeting", "later", "all-day"),
            ("task-meet", "now", "confirm"),
        ];
        for (button, shot, shown) in ways {
            section(&mut tour, "progress");
            press(&mut tour, "project progress", "open Write the launch page");
            actions(&mut tour);
            tour.click(button);
            tour.wait_gone("details");
            opens(&mut tour, shown);
            tour.shot(shot);
            tour.keys("escape");
            tour.wait_gone(shown);
        }
    }
}
