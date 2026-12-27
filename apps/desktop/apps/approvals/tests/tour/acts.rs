//! What is done with a request: decided, sent back, handed on, taken back and asked about again. The requests it needs
//! are made before it, new for each walk, out of the template for leave that every workspace begins with:
//! `Act <what> <zh or en> <run>`, with the run in `OWS_ACTS`.

use crate::common::*;
use ows_ui::{Language, tour::Tour};

/// A request of this walk, by what is done with it.
fn act(what: &str, language: Language) -> String {
    let tag = if language == Language::Chinese {
        "zh"
    } else {
        "en"
    };
    let run = std::env::var("OWS_ACTS").expect("the run of the requests that were made");
    format!("Act {what} {tag} {run}")
}
fn show(tour: &mut Tour, title: &str) {
    let line = format!("request {title}");
    // What was done before may still move the list.
    settle(tour);
    reach(tour, "requests", &line);
    tour.click(&line);
    tour.wait(&format!("open {title}"));
    settle(tour);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn decides() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-decide", look, language) else {
            return;
        };
        let title = act("approve", language);
        show(&mut tour, &title);
        tour.click("approve");
        opens(&mut tour, "decision-note");
        tour.shot("approve");
        // Enter does not decide by itself: the button has to be meant.
        tour.write("Have a good trip.");
        tour.keys("enter");
        settle(&mut tour);
        assert!(tour.sees("decision-note"));
        agree(&mut tour);
        tour.wait_gone("decision-note");
        settle(&mut tour);
        tour.shot("approved");
        tour.wait_gone(&format!("request {title}"));

        let title = act("decline", language);
        show(&mut tour, &title);
        tour.click("decline");
        opens(&mut tour, "decision-note");
        tour.write("Not this month.");
        tour.shot("decline");
        tour.keys("escape");
        tour.wait_gone("decision-note");
        assert!(tour.sees("decline"));
        // What was written waits for the next time.
        tour.click("decline");
        opens(&mut tour, "decision-note");
        agree(&mut tour);
        tour.wait_gone(&format!("request {title}"));
        settle(&mut tour);
        tour.click("decided_by_me");
        tour.wait(&format!("request {title}"));
        show(&mut tour, &title);
        tour.shot("declined");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn sends_back_and_asks_another() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-back", look, language) else {
            return;
        };
        let title = act("return", language);
        show(&mut tour, &title);
        do_with(&mut tour, &title, "return");
        opens(&mut tour, "return-words");
        tour.shot("return");
        // Without words nothing is sent.
        press(&mut tour, "acts", "send-back");
        settle(&mut tour);
        assert!(tour.sees("return-words"));
        press(&mut tour, "acts", "return-words");
        tour.write("Which day suits them?");
        press(&mut tour, "acts", "send-back");
        tour.wait_gone(&format!("request {title}"));

        let title = act("extra", language);
        show(&mut tour, &title);
        let request = format!("open {title}");
        press(&mut tour, &request, "discussion");
        press(&mut tour, &request, "comment");
        tour.write("Somebody else knows them best.");
        tour.keys("enter");
        settle(&mut tour);
        do_with(&mut tour, &title, "add-approver");
        opens(&mut tour, "approver");
        let name = ows_shell::testing::colleague(&mut tour);
        tour.write(&name);
        tour.wait(&format!("found {name}"));
        tour.click(&format!("found {name}"));
        press(&mut tour, "acts", "step-label");
        tour.write("Sales");
        settle(&mut tour);
        tour.shot("approver");
        press(&mut tour, "acts", "ask-approver");
        tour.wait_gone("approver");
        settle(&mut tour);
        tour.shot("asked");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn follows_what_was_sent() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-sent", look, language) else {
            return;
        };
        tour.click("sent");
        let title = act("remind", language);
        show(&mut tour, &title);
        do_with(&mut tour, &title, "remind");
        opens(&mut tour, "confirm");
        tour.shot("remind");
        agree(&mut tour);
        tour.wait_gone("confirm");
        settle(&mut tour);
        tour.shot("reminded");

        let title = act("withdraw", language);
        show(&mut tour, &title);
        do_with(&mut tour, &title, "withdraw");
        opens(&mut tour, "confirm");
        tour.shot("withdraw");
        agree(&mut tour);
        tour.wait_gone("withdraw");
        settle(&mut tour);
        tour.shot("withdrawn");

        let title = act("again", language);
        show(&mut tour, &title);
        tour.shot("returned");
        let request = format!("open {title}");
        press(&mut tour, &request, "write-again");
        tour.wait("paper");
        settle(&mut tour);
        press(&mut tour, &request, "field Reason & coverage plan");
        tour.keys("cmd-a");
        tour.write("They meet us on Tuesday.");
        press(&mut tour, &request, "resubmit-note");
        tour.write("The day is in it now.");
        settle(&mut tour);
        tour.shot("again");
        press(&mut tour, &request, "send");
        tour.wait_gone("paper");
        tour.wait("facts");
        settle(&mut tour);
        tour.shot("resubmitted");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn decides_several() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-several", look, language) else {
            return;
        };
        let two = [act("first", language), act("second", language)];
        press(&mut tour, "requests", "choose-several");
        settle(&mut tour);
        for title in &two {
            press(&mut tour, "requests", &format!("choose {title}"));
        }
        settle(&mut tour);
        tour.shot("chosen");
        press(&mut tour, "requests", "approve-chosen");
        opens(&mut tour, "confirm");
        tour.shot("ask");
        agree(&mut tour);
        for title in &two {
            tour.wait_gone(&format!("request {title}"));
        }
        settle(&mut tour);
        tour.shot("done");
        // What narrows a list is always over it.
        tour.click("all");
        clear(&mut tour);
        tour.wait("filter-person");
        tour.click("filter-person");
        tour.write("grace");
        tour.wait("found Grace Hopper");
        tour.click("found Grace Hopper");
        tour.wait_gone("filter-person");
        settle(&mut tour);
        tour.shot("narrowed");
        tour.click("other-person");
        tour.wait("filter-person");
        tour.wait_gone("clear-filters");
        settle(&mut tour);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn sums_up_a_request() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-summary", look, language) else {
            return;
        };
        let title = act("sum", language);
        show(&mut tour, &title);
        do_with(&mut tour, &title, "summarize");
        tour.wait("summary");
        settle(&mut tour);
        tour.shot("summary");
        tour.click("use-comment");
        settle(&mut tour);
        tour.shot("used");
        // The decision begins with the words that were taken over.
        tour.click("approve");
        opens(&mut tour, "decision-note");
        tour.shot("decision");
        tour.keys("escape");
        tour.wait_gone("decision-note");
        tour.click("close-summary");
        tour.wait_gone("summary");
        tour.click("leave-place");
        tour.wait_gone("facts");
        settle(&mut tour);
        tour.shot("closed");
    }
}

/// Walked as the one who sent `Act anew`, which came back. Nothing is sent again.
#[test]
#[ignore = "needs a workspace that runs"]
fn keeps_what_is_written_anew() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-anew", look, language) else {
            return;
        };
        tour.resize(1280., 800.);
        tour.click("sent");
        let title = act("anew", language);
        show(&mut tour, &title);
        tour.shot("returned");
        // What was only looked at closes without a question.
        let request = format!("open {title}");
        press(&mut tour, &request, "write-again");
        tour.wait("paper");
        settle(&mut tour);
        tour.shot("paper");
        press(&mut tour, &request, "cancel-paper");
        tour.wait_gone("paper");
        press(&mut tour, &request, "write-again");
        tour.wait("paper");
        settle(&mut tour);
        press(&mut tour, &request, "request-title");
        tour.write(" once more");
        // Closed, it waits as it was left.
        tour.click("leave-place");
        tour.wait_gone("alone-grip");
        press(&mut tour, "requests", &format!("request {title}"));
        tour.wait("paper");
        settle(&mut tour);
        tour.shot("kept");
        // A window of its own would begin anew: it asks, and stays where nobody agrees.
        tour.double_click(&format!("request {title}"));
        opens(&mut tour, "confirm");
        tour.shot("ask");
        tour.keys("escape");
        tour.wait_gone("confirm");
        assert!(tour.sees("paper"));
        tour.double_click(&format!("request {title}"));
        agree(&mut tour);
        tour.wait_gone("alone-grip");
        tour.turn_to(1);
        tour.wait("facts");
        assert!(!tour.sees("paper"));
        tour.keys("secondary-w");
        tour.turn_to(0);
    }
}

/// Walked as someone whose requests another person decides. What was sent is taken back at the end.
#[test]
#[ignore = "needs a workspace that runs"]
fn sends_a_request_and_sees_it_beside() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-send", look, language) else {
            return;
        };
        tour.resize(1280., 800.);
        // The template and its questions are in the language of the workspace.
        let [template, kind, of_kind, start, end, days, reason] = match language {
            Language::Chinese => [
                "template 请假申请",
                "field 请假类型",
                "年假",
                "field 开始日期",
                "field 结束日期",
                "field 总天数",
                "field 请假事由与工作交接安排",
            ],
            _ => [
                "template Leave request",
                "field Leave type",
                "Annual",
                "field Start date",
                "field End date",
                "field Total days",
                "field Reason & coverage plan",
            ],
        };
        tour.click("new-request");
        tour.wait(template);
        settle(&mut tour);
        tour.shot("chooser");
        tour.click(template);
        tour.wait("paper");
        settle(&mut tour);
        if tour.sees("discard") {
            tour.click("discard");
            agree(&mut tour);
            tour.wait_gone("discard");
            settle(&mut tour);
        }
        let title = of_now("Tour: two days");
        press(&mut tour, "paper", "request-title");
        tour.keys("cmd-a");
        tour.write(&title);
        pick(&mut tour, "paper", kind, of_kind);
        for day in [start, end] {
            some_day(&mut tour, day);
        }
        press(&mut tour, "paper", days);
        tour.write("2");
        press(&mut tour, "paper", reason);
        tour.write("Grace looks after the desk.");
        settle(&mut tour);
        tour.shot("written");
        tour.click("send");
        // It opens beside what the person sent, where it is lit.
        tour.wait(&format!("open {title}"));
        tour.wait(&format!("request {title}"));
        tour.wait("alone-grip");
        settle(&mut tour);
        tour.shot("sent");
        do_with(&mut tour, &title, "withdraw");
        agree(&mut tour);
        tour.wait_gone("withdraw");
        settle(&mut tour);
        tour.shot("withdrawn");
    }
}
