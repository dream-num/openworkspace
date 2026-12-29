//! Steering the schedule, talking and meeting in a project, and following up what was found.

use crate::common::*;

#[test]
#[ignore = "needs a workspace that runs"]
fn steers_the_schedule() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-steer", look, language) else {
            return;
        };
        atlas(&mut tour);
        section(&mut tour, "progress");
        tour.click("search-work");
        tour.write("launch");
        settle(&mut tour);
        tour.shot("found");
        tour.keys("cmd-a backspace");
        settle(&mut tour);
        tour.click("open Write the launch page");
        actions(&mut tour);
        tour.shot("task");
        press(&mut tour, "details", "task-connections");
        tour.wait_gone("details");
        settle(&mut tour);
        // Beside the list there is no room for the evidence, so it is asked for.
        press(
            &mut tour,
            "project graph",
            "connection Write the launch page",
        );
        tour.wait("evidence");
        settle(&mut tour);
        tour.shot("connections");
        close_evidence(&mut tour);

        section(&mut tour, "progress");
        layout(&mut tour, "gantt");
        tour.wait("timeline");
        settle(&mut tour);
        tour.click("zoom-out");
        tour.click("zoom-out");
        settle(&mut tour);
        tour.shot("far");
        tour.click("zoom-in");
        tour.click("zoom-in");
        tour.click("zoom-in");
        settle(&mut tour);
        tour.click("timeline-today");
        tour.click("events-track");
        settle(&mut tour);
        tour.shot("near");
        tour.click("events-track");
        tour.click("fit");
        tour.click("wide");
        settle(&mut tour);
        if tour.sees("compare") {
            tour.click("compare");
            settle(&mut tour);
        }
        tour.shot("wide");
        tour.keys("escape");
        settle(&mut tour);
        if tour.sees("wide") && !tour.sees("section progress") {
            tour.click("wide");
        }
        tour.wait("section progress");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn talks_and_meets() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-talk", look, language) else {
            return;
        };
        tour.wait("begin-project");
        fresh(&mut tour, "Tour talk");
        section(&mut tour, "people");
        tour.click("make-group");
        opens(&mut tour, "group-name");
        settle(&mut tour);
        tour.click("confirm");
        tour.wait_gone("confirm");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("group");
        section(&mut tour, "overview");
        press(&mut tour, "project overview", "chat-words");
        tour.write("The text is ready.");
        tour.click("send-chat");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("sent");
        section(&mut tour, "communication");
        settle(&mut tour);
        tour.shot("communication");
        show_rooms(&mut tour);
        tour.click("link-meeting");
        opens(&mut tour, "find-offer");
        settle(&mut tour);
        tour.shot("meetings");
        tour.keys("escape");
        settle(&mut tour);
        let chat = first(&mut tour, "channel ");
        tour.click(&chat.replacen("channel", "more", 1));
        settle(&mut tour);
        tour.click(&chat.replacen("channel", "unlink", 1));
        tour.wait_gone(&chat);
        tour.shot("unlinked");
        act(&mut tour, "archive-project");
        agree(&mut tour);
        tour.wait_gone("confirm");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn follows_up() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-follow", look, language) else {
            return;
        };
        atlas(&mut tour);
        // Where nothing was found, the check stands with the records.
        press(&mut tour, "project overview", "records");
        settle(&mut tour);
        press(&mut tour, "project overview", "check-now");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("checked");
        press(&mut tour, "project overview", "tasks late");
        settle(&mut tour);
        tour.shot("late");
        section(&mut tour, "approvals");
        press(
            &mut tour,
            "project approvals",
            "request Atlas: visit the first customer",
        );
        settle(&mut tour);
        tour.shot("request");
        tour.keys("escape");
        settle(&mut tour);
        section(&mut tour, "related");
        settle(&mut tour);
        let linked = first(&mut tour, "linked ");
        tour.click(&linked);
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("related");
        section(&mut tour, "reference");
        settle(&mut tour);
        tour.shot("reference");
        section(&mut tour, "automation");
        settle(&mut tour);
        tour.shot("automation");
    }
}
