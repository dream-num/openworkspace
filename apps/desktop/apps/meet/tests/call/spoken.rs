//! Translated captions, private written questions and requests to an invited hosting agent.

use super::{
    activities::{fill, panel},
    *,
};

/// The first words may come before the voice track reaches the listener.
fn says(tour: &mut Tour, participant: &str, text: &str, shown: &str) {
    stand_in::heard(text);
    let began = Instant::now();
    while !tour.sees(shown) {
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "{shown} is not there"
        );
        stand_in::speaks(participant, 1200);
        tour.pass(Duration::from_millis(1500));
    }
}

fn translated(look: &str, language: Language) {
    let Some(place) = Workspace::known().filter(|_| stand_in::known()) else {
        return;
    };
    let (code, link) = meeting(&place.api("ada"), "Harbour walk", "open");
    let grace = Other::joins(
        place.api("grace"),
        &code,
        &[Control::Microphone, Control::Camera],
        false,
    );
    let mut tour = place.tour("captions", look, language, SIZE);
    enter(&mut tour, &link);
    tour.click("join");
    tour.wait(&format!("seen {}", grace.participant));
    tour.click("choose-language");
    tour.wait("languages");
    tour.pass(Duration::from_millis(600));
    tour.shot("languages");
    tour.click("caption-language");
    tour.pass(Duration::from_millis(300));
    tour.shot("language-choice");
    tour.click("choose \u{4e2d}\u{6587}\u{ff08}\u{7b80}\u{4f53}\u{ff09}");
    tour.pass(Duration::from_millis(900));
    tour.click("interpretation off");
    tour.wait("interpretation on");
    tour.shot("languages-chosen");
    if !tour.sees("captions on") {
        tour.click("captions off");
        tour.wait("captions on");
    }
    tour.click("close-languages");
    tour.wait("interpreted");
    says(
        &mut tour,
        &grace.participant,
        "The harbour is quiet in the morning.",
        "caption-original",
    );
    tour.wait("caption-language-now");
    tour.click("caption-original");
    tour.pass(Duration::from_millis(400));
    tour.shot("translated");
    end_for_all(&mut tour);
    tour.wait("over meet.ended.ended");
}

#[test]
#[ignore = "needs a workspace with a media service and stand-in models"]
fn translated_in_the_light() {
    translated("google:light", Language::Chinese);
}
#[test]
#[ignore = "needs a workspace with a media service and stand-in models"]
fn translated_in_the_dark() {
    translated("clear:dark", Language::English);
}

/// Written meeting questions stay private and readable without a second microphone.
fn private(look: &str, language: Language) {
    let Some(place) = Workspace::known().filter(|_| stand_in::known()) else {
        return;
    };
    let ada = place.api("ada");
    let (code, link) = meeting(&ada, "Garden plans", "open");
    let grace = Other::joins(place.api("grace"), &code, &[Control::Camera], false);
    let mut tour = place.tour("private", look, language, SIZE);
    enter(&mut tour, &link);
    tour.click("join");
    tour.wait(&format!("seen {}", grace.participant));
    tour.click("more");
    tour.wait("more window");
    assert!(!tour.sees("more private-agent"));
    tour.keys("escape");
    panel(&mut tour, "assistant");
    tour.shot("no-microphone");
    stand_in::answers(json!([{ "text": "Three beds are still free by the south wall." }]));
    fill(&mut tour, "the-question", "Which beds are free?");
    tour.click("ask-assistant");
    tour.wait("reply ask");
    tour.shot("reply");
    let read = grace
        .api
        .call_value("meet.message.list", &json!({ "call": grace.id }))
        .unwrap();
    assert_eq!(read["messages"], json!([]), "nobody else hears of it");
    tour.click("close-panel");
    panel(&mut tour, "assistant");
    tour.wait("reply ask");
    tour.opened();
    tour.click("private-search");
    // Copilot is not part of this walk. Its search is opened, and the call goes on.
    tour.pass(Duration::from_millis(400));
    let opened = tour.opened();
    let search = opened.iter().any(|it| it.ends_with("#/copilot/search"));
    assert!(search, "{opened:?}");
    assert!(tour.sees("leave"));
    end_for_all(&mut tour);
    tour.wait("over meet.ended.ended");
}

/// Asking the hosting agent for a lecture about a file opens the list of files with what was said, and nothing is
/// presented before the person says so.
#[test]
#[ignore = "needs a workspace with a media service and stand-in models"]
fn a_wished_file() {
    let Some(place) = Workspace::known().filter(|_| stand_in::known()) else {
        return;
    };
    let ada = place.api("ada");
    let agent = ada.call_value("copilot.agent.get", &json!({})).unwrap();
    let agent = agent["name"].as_str().unwrap().to_owned();
    let deck = json!({ "kind": "slide", "name": "Winter opening hours" });
    let deck = ada.call_value("office.document.create", &deck).unwrap();
    let (code, link) = meeting(&ada, "Opening hours", "open");
    let grace = Other::joins(place.api("grace"), &code, &[Control::Camera], false);
    let mut tour = place.tour("wished", "clear:light", Language::Chinese, SIZE);
    enter(&mut tour, &link);
    tour.click("join");
    tour.wait(&format!("seen {}", grace.participant));
    ada.call_value("meet.agent.appoint", &json!({"call":grace.id,"hear":true}))
        .unwrap();
    tour.wait("agent-hears");
    let participant = ada
        .call_value("rtc.call.get", &json!({"call":grace.id}))
        .unwrap();
    let host = participant["you"]["participant"].as_str().unwrap();
    tour.click("microphone off");
    tour.wait("microphone on");
    says(
        &mut tour,
        host,
        &format!("Hey {agent}, open Winter opening hours and start the lecture."),
        "find-file",
    );
    tour.wait("file Winter opening hours");
    stand_in::heard("Let us go on.");
    tour.pass(Duration::from_millis(600));
    tour.shot("asked");
    tour.keys("escape");
    tour.wait_gone("find-file");
    let read = ada
        .call_value("meet.present.get", &json!({ "call": grace.id }))
        .unwrap();
    assert!(read["presentation"].is_null(), "{read}");
    ada.call_value("drive.file.trash", &json!({ "id": deck["id"] }))
        .unwrap();
    end_for_all(&mut tour);
    tour.wait("over meet.ended.ended");
}

#[test]
#[ignore = "needs a workspace with a media service and stand-in models"]
fn private_in_the_light() {
    private("google:light", Language::Chinese);
}
#[test]
#[ignore = "needs a workspace with a media service and stand-in models"]
fn private_in_the_dark() {
    private("clear:dark", Language::English);
}
