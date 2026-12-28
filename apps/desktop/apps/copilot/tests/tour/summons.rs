//! Talking to the agent from anywhere: the star that is held, the key, the capsule with what was understood, and what
//! becomes of the words. The microphone is a pretended one, and `OWS_TOUR_SPEECH` is the address of
//! `tests/support/speech-stub.mjs`, which says what was heard.

use crate::{
    dictates,
    seen::files,
    support::{answers, call, go, model, stamp, start_with, trash, until, upload},
};
use gpui::{Modifiers, ModifiersChangedEvent, PlatformInput};
use ows_ui::{
    Language, Route, Words, apart,
    tour::Tour,
    voice::{
        cues::{Cue, Cues, Pack, heard},
        shortcut::Shortcut,
        summon::{Star, shown},
    },
};
use serde_json::{Value, json};
use std::time::Duration;

const SOON: Duration = Duration::from_millis(600);
const STAR: &str = "beside copilot";

fn speech(path: &str, body: Value) {
    let speech = std::env::var("OWS_TOUR_SPEECH").expect("a stand-in that hears");
    let sent = ureq::post(format!("{speech}/stub/{path}")).send_json(body);
    sent.expect("the stand-in takes it");
}
/// What is heard from now on.
fn says(words: &str) {
    speech("say", json!({ "text": words }));
}
/// The question with this mark, once it was answered.
fn asked(mark: &str) -> Option<Value> {
    let sessions = call("copilot.session.list", json!({}));
    let mut runs = sessions.as_array()?.iter().take(3).flat_map(|session| {
        let read = call("copilot.session.read", json!({ "id": session["id"] }));
        read["turns"].as_array().cloned().unwrap_or_default()
    });
    runs.find(|run| {
        let prompt = run["prompt"].as_str();
        run["state"] == "done" && prompt.is_some_and(|prompt| prompt.contains(mark))
    })
}
/// Holds the key or lets it go.
fn alt(tour: &mut Tour, down: bool) {
    let modifiers = Modifiers {
        alt: down,
        ..Default::default()
    };
    tour.update(|window, cx| {
        let event = ModifiersChangedEvent {
            modifiers,
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::ModifiersChanged(event), cx);
    });
}
fn begins(tour: &mut Tour) {
    alt(tour, true);
    tour.wait("voice-summon");
    tour.until("it listens", |_| {
        heard().contains(&Cue::VoiceStart).then_some(())
    });
}
/// The key is held for long enough, and nothing listens.
fn begins_not(tour: &mut Tour) {
    alt(tour, true);
    tour.pass(SOON);
    assert!(!tour.sees("voice-summon"), "no key starts it");
    alt(tour, false);
}
fn star(tour: &mut Tour) -> Star {
    tour.update(|_, cx| shown(cx).star)
}
fn shortcut() -> Value {
    let voice = call("models.voice.get", json!({ "use": "copilot.voice" }));
    voice["shortcut"].clone()
}
fn chooses(shortcut: Value) {
    let input = json!({ "use": "copilot.voice", "shortcut": shortcut, "silenceSeconds": 0 });
    call("models.voice.set", input);
}

fn talks(look: &str, language: Language) {
    if std::env::var("OWS_TOUR_SPEECH").is_err() {
        return eprintln!("skipped: nothing stands in for the speech model");
    }
    speech("reset", json!({}));
    chooses(Value::Null);
    dictates::tidy(&["copilot.voice"]);
    let others = vec![files()];
    let Some(mut tour) = start_with("copilot-talks", look, language, others) else {
        return;
    };
    let (first, spoken, tidied, answer) = match language {
        Language::English => (
            "Summarize the Q4 budget by department and mark what is over",
            "Um, turn the notes of the weekly into, into three points",
            "Turn the notes of the weekly into three points",
            "**Platform** is the most over budget. Every other department is within it.",
        ),
        Language::Chinese => (
            "\u{6309}\u{90e8}\u{95e8}\u{603b}\u{7ed3}\u{7b2c}\u{56db}\u{5b63}\u{5ea6}\u{9884}\u{7b97}\u{ff0c}\u{6807}\u{51fa}\u{8d85}\u{652f}\u{7684}\u{90e8}\u{95e8}",
            "\u{55ef}\u{ff0c}\u{90a3}\u{4e2a}\u{ff0c}\u{628a}\u{5468}\u{4f1a}\u{7eaa}\u{8981}\u{6574}\u{7406}\u{6210}\u{4e09}\u{6761}",
            "\u{628a}\u{5468}\u{4f1a}\u{7eaa}\u{8981}\u{6574}\u{7406}\u{6210}\u{4e09}\u{6761}",
            "**\u{5e73}\u{53f0}\u{90e8}**\u{8d85}\u{51fa}\u{9884}\u{7b97}\u{6700}\u{591a}\u{ff0c}\u{5176}\u{4f59}\u{90e8}\u{95e8}\u{90fd}\u{5728}\u{8303}\u{56f4}\u{5185}\u{3002}",
        ),
    };
    let sheet = upload(
        "Q4 Budget.csv",
        "text/csv",
        b"Department,Q4\nPlatform,168\nAI,138\n",
    );
    go(&mut tour, &format!("file/{sheet}"));
    tour.wait("a file");
    tour.until("one can talk", |cx| shown(cx).hint.map(|_| ()));
    tour.hover(STAR);
    tour.shot("hint");

    // A press is a press.
    tour.click(STAR);
    tour.wait("beside-close");
    tour.click(STAR);
    tour.wait_gone("beside-close");
    assert!(!tour.sees("voice-summon"));
    heard();

    // Held, it listens, and what was said goes when it is let go, wherever that is.
    let mark = stamp();
    says(&format!("{first} {mark}"));
    answers(&mark, [json!({ "text": answer })]);
    tour.take_up(STAR);
    tour.wait("voice-summon");
    tour.pass(Duration::from_millis(1200));
    tour.picture("listens");
    assert_eq!(star(&mut tour), Star::Listening);
    tour.pass(Duration::from_millis(2600));
    tour.picture("words");
    tour.carry_by(-300., 200.);
    tour.let_go();
    tour.wait("copy-answer");
    tour.wait_gone("voice-summon");
    until("the question was asked", || asked(&mark).is_some());
    let run = asked(&mark).unwrap();
    assert_eq!(run["input"], "voice");
    assert!(run["context"].to_string().contains(&sheet), "{run}");
    assert_eq!(heard(), [Cue::VoiceStart, Cue::VoiceSend]);
    assert_eq!(star(&mut tour), Star::Quiet);
    tour.pass(SOON);
    tour.shot("asked");

    // The key does the same. The space bar locks it, and Enter sends. What was said is tidied first.
    let mark = stamp();
    says(&format!("{spoken} {mark}"));
    answers(&mark, [json!({ "text": answer })]);
    let model = model().expect("a stand-in for the model");
    let tidy = json!({ "promptIncludes": mark, "text": format!("{tidied} {mark}") });
    let tidy = json!({ "model": "gpt-4.1-mini", "responses": [tidy] });
    ureq::post(format!("{model}/stub/script"))
        .send_json(tidy)
        .unwrap();
    begins(&mut tour);
    tour.keys("alt-space");
    alt(&mut tour, false);
    tour.pass(Duration::from_millis(2700));
    tour.picture("locked");
    assert!(tour.sees("voice-summon"), "it is locked");
    tour.keys("enter");
    tour.until("the words are sent", |cx| {
        (shown(cx).star == Star::Quiet).then_some(())
    });
    until("the question was asked", || asked(&mark).is_some());
    assert_eq!(asked(&mark).unwrap()["prompt"], format!("{tidied} {mark}"));
    tour.pass(SOON);
    tour.shot("tidied");

    // Nothing of what is cancelled is kept, by the key or by the button.
    let mark = stamp();
    says(&format!("{first} {mark}"));
    begins(&mut tour);
    tour.keys("alt-escape");
    alt(&mut tour, false);
    tour.wait_gone("voice-summon");
    assert_eq!(heard(), [Cue::VoiceCancel]);
    begins(&mut tour);
    tour.click("voice-lock");
    alt(&mut tour, false);
    tour.pass(SOON);
    tour.click("voice-cancel");
    tour.wait_gone("voice-summon");
    assert_eq!(heard(), [Cue::VoiceCancel]);
    assert!(asked(&mark).is_none(), "nothing was sent");

    // What broke off waits in the field, with the reason.
    speech(
        "script",
        json!({ "responses": [{ "realtime": "error", "afterSeconds": 2 }] }),
    );
    begins(&mut tour);
    tour.wait("voice-summon-notice");
    alt(&mut tour, false);
    tour.pass(SOON);
    tour.picture("failed");
    assert_eq!(heard(), [Cue::VoiceCancel]);
    tour.click("voice-dismiss");
    tour.wait_gone("voice-summon-notice");
    tour.wait("send");
    tour.click("field");
    tour.keys("cmd-a backspace");
    trash(&sheet);
    dictates::tidy(&[]);
}

/// A window of its own has the star and a capsule too, and the agent answers beside what that window shows.
fn talks_apart(look: &str, language: Language) {
    if std::env::var("OWS_TOUR_SPEECH").is_err() {
        return eprintln!("skipped: nothing stands in for the speech model");
    }
    speech("reset", json!({}));
    chooses(Value::Null);
    let Some(mut tour) = start_with("copilot-apart", look, language, vec![files()]) else {
        return;
    };
    let sheet = upload(
        "Q4 Budget.csv",
        "text/csv",
        b"Department,Q4\nPlatform,168\n",
    );
    go(&mut tour, "settings");
    tour.until("one can talk", |cx| shown(cx).hint.map(|_| ()));
    let at = Route::of(["file", sheet.as_str()]);
    tour.update(|window, cx| apart::open_app(&files(), Some(at), window, cx));
    tour.turn_to(1);
    tour.update(|window, _| window.activate_window());
    tour.wait("a file");
    tour.hover(STAR);
    tour.shot("hint");
    // A press is a press here too.
    tour.click(STAR);
    tour.wait("beside-close");
    tour.click(STAR);
    tour.wait_gone("beside-close");
    heard();

    let mark = stamp();
    says(&format!("Which department is over its budget {mark}"));
    answers(
        &mark,
        [json!({ "text": "**Platform** is over its budget." })],
    );
    tour.take_up(STAR);
    tour.wait("voice-summon");
    tour.pass(Duration::from_millis(3800));
    tour.picture("listens");
    assert_eq!(star(&mut tour), Star::Listening);
    tour.let_go();
    tour.wait("copy-answer");
    tour.wait_gone("voice-summon");
    until("the question was asked", || asked(&mark).is_some());
    assert!(
        asked(&mark).unwrap()["context"]
            .to_string()
            .contains(&sheet)
    );
    tour.pass(SOON);
    tour.shot("asked");

    // The key as well. What is locked goes on where it began, whichever window comes to the front.
    let mark = stamp();
    says(&format!("And which is the second {mark}"));
    answers(&mark, [json!({ "text": "None is." })]);
    begins(&mut tour);
    tour.click("voice-lock");
    alt(&mut tour, false);
    tour.turn_to(0);
    tour.update(|window, _| window.activate_window());
    tour.pass(SOON);
    assert!(!tour.sees("voice-summon"), "it stands in the other window");
    assert_eq!(star(&mut tour), Star::Listening);
    tour.turn_to(1);
    tour.update(|window, _| window.activate_window());
    tour.wait("voice-summon");
    tour.click("voice-send");
    tour.wait_gone("voice-summon");
    tour.pass(SOON);
    tour.shot("second");
    until("the question was asked", || asked(&mark).is_some());

    // Its window goes, and one talks in the client's.
    tour.keys("secondary-w");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
    tour.update(|window, _| window.activate_window());
    begins(&mut tour);
    tour.keys("alt-escape");
    alt(&mut tour, false);
    tour.wait_gone("voice-summon");
    trash(&sheet);
}

/// The person chooses their key, by a list or by pressing it.
fn chooses_a_key(look: &str, language: Language) {
    chooses(Value::Null);
    let Some(mut tour) = start_with("copilot-shortcut", look, language, vec![files()]) else {
        return;
    };
    go(&mut tour, "agent/voice");
    tour.wait("voice-shortcut");
    tour.pass(SOON);
    tour.shot("settings");
    tour.bring("voice-sounds");
    tour.shot("shortcut");
    tour.click("shortcut");
    tour.pass(SOON);
    tour.shot("choices");
    let shift = Shortcut::of("ShiftRight").unwrap();
    tour.click(&format!(
        "choose {}",
        shift.label(cfg!(target_os = "macos"))
    ));
    until("it is kept", || shortcut() == "ShiftRight");
    let says = shift.label(cfg!(target_os = "macos"));
    tour.until("the star says so", |cx| {
        shown(cx).hint.filter(|hint| hint.contains(&says))
    });
    // Another by pressing it. A letter alone is none, and what is written stays as it is.
    tour.wait("reset-shortcut");
    tour.click("record-shortcut");
    tour.pass(SOON);
    tour.shot("records");
    tour.keys("k");
    tour.pass(SOON);
    tour.shot("refused");
    tour.keys("alt-k");
    until("it is kept", || shortcut() == "Alt+KeyK");
    tour.pass(SOON);
    tour.shot("recorded");
    // Escape ends it with the one before.
    tour.click("record-shortcut");
    tour.pass(SOON);
    tour.keys("escape");
    tour.pass(SOON);
    assert_eq!(shortcut(), "Alt+KeyK");
    tour.click("reset-shortcut");
    until("the first is back", || shortcut() == "AltRight");
    tour.wait_gone("reset-shortcut");
    // The sounds are the computer's own: off is silent, on is heard at once.
    heard();
    tour.click("voice-sounds");
    assert_eq!(heard(), []);
    tour.click("voice-sounds");
    assert_eq!(heard(), [Cue::VoiceStart]);
    // Nothing is left to hold but the star.
    let hint = tour.update(|_, cx| shown(cx).hint);
    tour.click("shortcut");
    let off = tour.update(|_, cx| cx.text("copilot.settings.voice.shortcutOff"));
    tour.click(&format!("choose {off}"));
    until("it is kept", || shortcut() == "off");
    tour.until("the star says so", |cx| {
        shown(cx).hint.filter(|now| Some(now) != hint.as_ref())
    });
    begins_not(&mut tour);
    chooses(Value::Null);
}

const DICTATION: &str = "copilot.dictation";
fn dictation() -> Value {
    let all = call("models.feature.list", json!({}));
    let mut all = all["features"].as_array().unwrap().iter();
    all.find(|one| one["id"] == DICTATION).unwrap().clone()
}
/// Dictation is off until this is dropped.
struct Off(Value);
impl Off {
    fn now() -> Self {
        let before = dictation();
        let version = &before["version"];
        let input = json!({ "feature": DICTATION, "expectedVersion": version });
        call("models.feature.disable", input);
        Self(before)
    }
}
impl Drop for Off {
    fn drop(&mut self) {
        let uses = self.0["uses"].as_array().unwrap().iter();
        let uses = uses.map(|one| match one["followsRole"] == true {
            true => json!({ "use": one["id"], "followsRole": true }),
            false => json!({ "use": one["id"], "model": one["model"] }),
        });
        let uses: Vec<_> = uses.collect();
        let version = &dictation()["version"];
        let input = json!({ "feature": DICTATION, "expectedVersion": version, "uses": uses });
        call("models.feature.enable", input);
    }
}

/// What an administrator decided holds: without dictation the star is the panel's button alone, and the pack that is
/// chosen meanwhile sounds at once.
fn follows(look: &str, language: Language) {
    let off = Off::now();
    let Some(mut tour) = start_with("copilot-follows", look, language, vec![files()]) else {
        return;
    };
    go(&mut tour, "settings");
    tour.wait(STAR);
    tour.pass(SOON);
    let hint = tour.update(|_, cx| shown(cx).hint.clone());
    assert!(hint.is_none(), "it does not say that one can talk");
    tour.take_up(STAR);
    tour.pass(SOON);
    assert!(!tour.sees("voice-summon"), "nobody listens");
    tour.let_go();
    drop(off);

    let sounds = |tour: &mut Tour, name: Value| {
        let now = call("admin.brand.settings.get", json!({}));
        let version = &now["parts"]["sound"]["version"];
        let sound = json!({ "value": name, "expectedVersion": version });
        call(
            "admin.brand.update",
            json!({ "changes": { "sound": sound } }),
        );
        let pack = Pack::named(name.as_str().unwrap_or_default());
        tour.until("it sounds so", |cx| {
            (Cues::of(cx).read(cx).pack() == pack).then_some(())
        });
    };
    let own = call("admin.brand.settings.get", json!({}))["parts"]["sound"]["own"].clone();
    sounds(&mut tour, json!("rhodes"));
    sounds(&mut tour, json!("marimba"));
    sounds(&mut tour, own);
}

macro_rules! walks {
    ($($name:ident: $tour:ident($look:literal, $language:ident);)*) => {$(
        #[test]
        #[ignore = "needs a workspace, two stand-ins and a screen"]
        fn $name() {
            $tour($look, Language::$language);
        }
    )*};
}
walks! {
    talks_light_in_english: talks("slack:light", English);
    talks_dark_in_chinese: talks("slack:dark", Chinese);
    apart_light_in_english: talks_apart("slack:light", English);
    apart_dark_in_chinese: talks_apart("slack:dark", Chinese);
    shortcut_light_in_english: chooses_a_key("slack:light", English);
    shortcut_dark_in_chinese: chooses_a_key("slack:dark", Chinese);
    follows_the_organization: follows("slack:light", English);
}
