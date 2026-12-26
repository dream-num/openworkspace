//! Mail with the workspace's assistant beside it: its questions open there, and an empty conversation begins with what
//! can be done with the mail that is on the screen. Neither app knows the other, so it is walked in the whole client:
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_ALONE=1 cargo test -p ows-desktop --test mail -- --ignored`, against the
//! workspace that Mail's own tour needs.

#[path = "../src/apps.rs"]
mod apps;

use ows_shell::testing::tour;
use ows_ui::{Language, tour::Tour};
use std::time::Duration;

fn beside(look: &str, language: Language) {
    if std::env::var_os("OWS_TOUR_ALONE").is_none() {
        return;
    }
    let Some(mut tour) = tour("beside-mail", look, language, (1440., 900.), apps::all()) else {
        return;
    };
    tour.wait("online");
    tour.click("app mail");
    tour.wait("folder inbox");
    tour.wait("choose-all");
    // Mail has no button of its own for the assistant then.
    assert!(!tour.sees("assistant-panel"));
    inbox(&mut tour);
    conversation(&mut tour);
    search(&mut tour);
    writing(&mut tour);
    several(&mut tour);
}

fn settle(tour: &mut Tour) {
    tour.pass(Duration::from_millis(700));
}
/// Opens the assistant where it is closed, with what it begins with here.
fn open(tour: &mut Tour, starter: &str) {
    if !tour.sees("beside-close") {
        tour.click("beside copilot");
    }
    tour.wait(&format!("suggest {starter}"));
    settle(tour);
}

fn inbox(tour: &mut Tour) {
    open(tour, "recent");
    assert!(tour.sees("suggest replies") && tour.sees("suggest deadlines"));
    tour.shot("inbox");
    // A question waits in the field until the person asks it.
    tour.click("suggest replies");
    tour.wait("question");
    settle(tour);
    assert!(!tour.sees("answer") && !tour.sees("ask-thread"));
    tour.shot("inbox-question");
    tour.click("ask");
    tour.wait("answer");
    settle(tour);
    tour.shot("inbox-answer");
    tour.click("beside-back");
    tour.wait("suggest recent");
    // In the person's own words "my reply" means the inbox that is open, of the several they may read.
    tour.click("field");
    tour.write("Which emails need my reply?");
    tour.click("send");
    tour.wait("stop");
    // The search of that inbox comes first, and by itself. How a model then reads on is not the client's.
    tour.pass(Duration::from_secs(3));
    tour.shot("inbox-own-words");
    if tour.sees("stop") {
        tour.click("stop");
    }
    tour.wait_gone("stop");
    tour.click("beside-new");
    tour.wait("suggest recent");
    // Closed, the panel forgets that the questions were open.
    tour.click("suggest recent");
    tour.wait("question");
    assert!(!tour.sees("answer"));
    tour.click("beside-close");
    tour.wait_gone("question");
    open(tour, "recent");
}

fn conversation(tour: &mut Tour) {
    tour.click("message Lunch on Thursday?");
    tour.wait("to-list");
    open(tour, "actions");
    assert!(!tour.sees("suggest recent"));
    tour.shot("conversation");
    tour.click("suggest actions");
    tour.wait("ask-thread");
    settle(tour);
    tour.shot("conversation-question");
    tour.click("ask");
    tour.wait("answer");
    settle(tour);
    tour.shot("conversation-answer");
    // The button in the conversation leads back, and opens the questions with the panel.
    tour.click("ask-mail");
    tour.wait_gone("question");
    tour.click("beside-close");
    tour.wait_gone("beside-close");
    tour.click("ask-mail");
    tour.wait("question");
    settle(tour);
    tour.shot("conversation-asking");
    // Back in the list the questions are about the mailbox again.
    tour.click("to-list");
    tour.wait_gone("ask-thread");
    tour.wait("question");
    tour.click("beside-close");
    tour.wait_gone("question");
}

fn search(tour: &mut Tour) {
    tour.click("search");
    tour.write("from:mara");
    tour.keys("enter");
    tour.wait_gone("message Photos from the site visit");
    open(tour, "attachments");
    tour.shot("search");
    tour.click("suggest options");
    tour.wait("options-search");
    tour.wait_gone("beside-close");
    settle(tour);
    tour.shot("search-options");
    tour.keys("escape");
    tour.wait_gone("options-search");
    open(tour, "attachments");
    tour.click("suggest attachments");
    tour.wait_gone("beside-close");
    settle(tour);
    tour.shot("search-files");
    // What the search asks for already is not offered.
    open(tour, "options");
    assert!(!tour.sees("suggest attachments"));
    tour.click("folder inbox");
    tour.wait("suggest recent");
}

fn writing(tour: &mut Tour) {
    tour.click("compose");
    tour.wait("body");
    open(tour, "write");
    tour.shot("writing");
    tour.click("suggest write");
    tour.wait("writing-prompt");
    tour.wait_gone("beside-close");
    settle(tour);
    tour.shot("writing-prompt");
    tour.click("close-writing");
    tour.click("body");
    tour.write("Hello Grace, shall we have lunch on Thursday at twelve?");
    open(tour, "polish");
    assert!(tour.sees("suggest formalize") && tour.sees("suggest shorten"));
    assert!(!tour.sees("suggest write"));
    tour.shot("written");
    tour.click("suggest polish");
    tour.wait("proposal");
    settle(tour);
    tour.shot("polished");
    tour.click("replace-writing");
    // What is small is made large for it.
    tour.click("minimize");
    tour.wait_gone("body");
    open(tour, "shorten");
    tour.click("suggest shorten");
    tour.wait("proposal");
    settle(tour);
    tour.click("discard");
    tour.wait("confirm");
    tour.click("confirm");
    tour.wait_gone("compose-title");
}

/// All inboxes together have no questions of Mail's, as nothing can be asked about several at once.
fn several(tour: &mut Tour) {
    open(tour, "recent");
    tour.click("mailboxes");
    tour.wait("main-mailbox");
    settle(tour);
    tour.shot("mailboxes");
    tour.click("mailbox __all__");
    tour.wait_gone("suggest recent");
    settle(tour);
    tour.shot("all-inboxes");
    // A new mail is written from the main one.
    tour.click("compose");
    open(tour, "write");
    tour.shot("all-inboxes-writing");
    tour.click("discard");
    tour.wait_gone("compose-title");
    tour.click("mailboxes");
    tour.click("mailbox alice@openworkspace.test");
    tour.wait("suggest recent");
    tour.click("beside-close");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn beside_mail_light_in_chinese() {
    beside("clear:light", Language::Chinese);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn beside_mail_dark_in_english() {
    beside("slack.emerald:dark", Language::English);
}
