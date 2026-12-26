//! A form that is filled in, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-forms --test fill
//! -- --ignored`. `OWS_TOUR_OTHER` holds the session of somebody who only answers. The forms and their tables go to the
//! trash at the end.

#[path = "fill/door.rs"]
mod door;

use door::Door;
use ows_client::Api;
use ows_shell::testing::{tour, tour_at};
use ows_ui::{Language, Route, Words, Workspace, tour::Tour};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

const FORM: &str = include_str!("fill/form.json");
const QUIZ: &str = include_str!("fill/quiz.json");

fn api(tour: &mut Tour) -> Api {
    tour.update(|_, cx| Workspace::of(cx).api.clone())
}
fn call(tour: &mut Tour, id: &str, input: Value) -> Value {
    let answer = api(tour).call_value(id, &input);
    answer.unwrap_or_else(|error| panic!("{id}: {error}"))
}
fn text(tour: &mut Tour, id: &str) -> String {
    tour.update(|_, cx| cx.text(id).to_string())
}
fn now() -> u64 {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    now.as_secs()
}

/// A form that the walk makes, and its table.
struct Made {
    id: String,
    base: String,
}
impl Made {
    fn new(tour: &mut Tour, form: &str, title: &str) -> Self {
        let mut form: Value = serde_json::from_str(form).unwrap();
        form["title"] = title.into();
        // What a workspace allows for everyone is its administrator's to say; the walk is one of its members.
        form["publishing"]["audience"] = json!({ "kind": "organization" });
        let audience = form["publishing"]["audience"].clone();
        let made = call(tour, "forms.form.create", form);
        let made = made.get("form").unwrap_or(&made).clone();
        let own = |name: &str| made[name].as_str().expect(name).to_owned();
        let (id, base) = (own("id"), own("baseFileId"));
        call(
            tour,
            "forms.form.publish",
            json!({ "id": id, "audience": audience }),
        );
        Self { id, base }
    }
    fn go(&self, tour: &mut Tour) {
        let route = Route::of(["forms", &self.id, "respond"]);
        tour.update(|window, cx| ows_ui::open(route, window, cx));
        // A form that was open before stands where it stood.
        tour.wait("leave-place");
        tour.bring("form-title");
    }
    /// The person's own answers as the server has them.
    fn mine(&self, tour: &mut Tour) -> Vec<Value> {
        let mine = call(tour, "forms.response.mine", json!({ "formId": self.id }));
        mine["responses"].as_array().cloned().unwrap_or_default()
    }
    fn away(self, tour: &mut Tour) {
        call(tour, "forms.form.delete", json!({ "id": self.id }));
        call(tour, "drive.file.trash", json!({ "id": self.base }));
    }
}

/// Clicks something of the form that may stand further down.
fn press(tour: &mut Tour, name: &str) {
    tour.bring(name);
    tour.click(name);
}
fn write(tour: &mut Tour, name: &str, words: &str) {
    press(tour, name);
    tour.keys("cmd-a");
    tour.write(words);
}
fn choose(tour: &mut Tour, field: &str, label: &str) {
    press(tour, field);
    tour.click(&format!("choose {label}"));
}
/// Takes a day in the third week of the month that a field shows below itself.
fn some_day(tour: &mut Tour, name: &str) {
    tour.bring(name);
    // High enough in the window for the month to have its place under the field.
    let at = f32::from(tour.wait(name).top());
    tour.scroll(name, at - 300.);
    tour.click(name);
    tour.pass(Duration::from_millis(400));
    let field = tour.wait(name);
    tour.click_at(gpui::point(
        field.left() + gpui::px(83.),
        field.top() + gpui::px(172.),
    ));
    tour.pass(Duration::from_millis(400));
}
/// Goes on, and looks for a question of the section that comes.
fn on_to(tour: &mut Tour, question: &str) {
    press(tour, "next");
    tour.bring(&format!("question {question}"));
}

/// The first section: what is missing is said, and the keyboard goes to the first of it.
fn about(tour: &mut Tour) {
    let email = text(tour, "forms.runner.yourEmail");
    let wrong = format!("wrong {email}");
    press(tour, "next");
    tour.wait(&wrong);
    tour.shot("missing");
    // The focus is in the first field that something is wrong with.
    tour.write("ada");
    assert!(tour.sees(&wrong), "half an address is none");
    tour.write("@example.com");
    tour.wait_gone(&wrong);
    // From there on without the mouse: the name, the first choice, and with an arrow the second.
    tour.keys("tab");
    tour.wait("wrong What is your name?");
    tour.write("Ada Lovelace");
    tour.wait_gone("wrong What is your name?");
    tour.keys("tab");
    tour.wait("wrong How do you take part?");
    tour.keys("space");
    tour.wait_gone("wrong How do you take part?");
    tour.keys("tab tab");
    tour.wait("wrong Which days are you there?");
    tour.keys("space");
    tour.wait_gone("wrong Which days are you there?");
    tour.shot("keyboard");

    // A guest goes to the wishes at once, past the talk.
    on_to(tour, "How likely do you come again?");
    press(tour, "section-back");
    tour.bring("question What is your name?");
    press(tour, "How do you take part?: Speaker");
    press(tour, "Which days are you there?: Wednesday");
    write(tour, "other Which days are you there?", "Sunday");
    write(tour, "answer Phone", "+49 30 1234567");
    tour.shot("about");
    on_to(tour, "What is your talk about?");
}

fn talk(tour: &mut Tour, folder: &Path) {
    write(
        tour,
        "answer What is your talk about?",
        "Engines that weave",
    );
    choose(tour, "answer How long is it?", "30 minutes");
    write(tour, "answer Seats you expect", "many");
    // A picture is none of the kinds that are asked for, and stays here.
    tour.answer([folder.join("mark.png")]);
    press(tour, "answer Your slides");
    tour.wait("wrong Your slides");
    tour.shot("wrong-kind");
    tour.answer([folder.join("weaving.txt"), folder.join("looms.txt")]);
    press(tour, "answer Your slides");
    tour.wait("file weaving.txt");
    tour.wait("file looms.txt");
    tour.click("remove looms.txt");
    tour.wait_gone("file looms.txt");
    write(tour, "answer Your fee", "120.5");
    some_day(tour, "answer When do you arrive?");
    write(tour, "answer When can you begin?", "1430");
    press(tour, "Your costs: add");
    tour.write("Train");
    write(tour, "Your costs 1: Quantity", "2");
    write(tour, "Your costs 1: Each", "49.9");
    press(tour, "Your costs: add");
    tour.write("Bus");
    press(tour, "Your costs 2: remove");
    tour.wait_gone("Your costs 2: What for");
    tour.shot("costs");
    // Half a moment and words for a number hold the section open.
    press(tour, "next");
    tour.wait("wrong Seats you expect");
    tour.shot("talk-wrong");
    write(tour, "answer Seats you expect", "40");
    tour.wait_gone("wrong Seats you expect");
    tour.bring("wrong When do you arrive?");
    write(tour, "time When do you arrive?", "9:05");
    tour.wait_gone("wrong When do you arrive?");
    tour.bring("question What is your talk about?");
    tour.shot("talk");
    on_to(tour, "How likely do you come again?");
}

fn wishes(tour: &mut Tour) {
    tour.shot("wishes");
    press(tour, "How likely do you come again?: 6");
    press(tour, "How do you like the place?: 3");
    // The arrows go on from there.
    tour.keys("right");
    press(tour, "What would you like to eat?: Noon: Fish");
    press(tour, "What would you like to eat?: Evening: Vegetables");
    press(tour, "Which topics interest you?: Design: Talk");
    press(tour, "Which topics interest you?: Design: Workshop");
    press(tour, "Which topics interest you?: Engineering: Talk");
    press(tour, "Which topics interest you?: Engineering: Talk");
    tour.shot("grids");
    press(tour, "Which mark is the round one?: The first");
    some_day(tour, "answer When is your birthday?");
    let host = ows_shell::testing::colleague(tour);
    press(tour, "answer Whom do you visit?");
    tour.write(&host);
    tour.wait(&format!("found {host}"));
    tour.click(&format!("found {host}"));
    tour.wait(&format!("chosen {host}"));
    let teams = call(tour, "organization.department.list", json!({}));
    if let Some(team) = teams["departments"][0]["name"].as_str() {
        choose(tour, "answer Which department?", team);
    }
    tour.bring("submit");
    tour.shot("wishes-end");
}

/// What the server has has to be what was given.
fn compare(answers: &Value) {
    let are = |id: &str, value: Value| assert_eq!(answers[id], value, "{id}");
    are("name", json!("Ada Lovelace"));
    are("role", json!("Speaker"));
    are("days", json!(["Monday", "Wednesday", "Sunday"]));
    are("phone", json!("+49 30 1234567"));
    are("mail", Value::Null);
    are("talk", json!("Engines that weave"));
    are("length", json!("30 minutes"));
    are("room", json!(40));
    are("fee", json!({ "amount": 120.5, "currency": "EUR" }));
    are("begin", json!("14:30"));
    are("likely", json!(6));
    are("place", json!(4));
    are("picture", json!("The first"));
    are("meals", json!({ "Noon": "Fish", "Evening": "Vegetables" }));
    are("topics", json!({ "Design": ["Talk", "Workshop"] }));
    let arrives = answers["arrive"].as_str().unwrap();
    assert!(
        arrives.ends_with("T09:05") && arrives.len() == 16,
        "{arrives}"
    );
    assert_eq!(answers["birthday"].as_str().map(str::len), Some(10));
    assert!(answers["host"].is_string());
    let slides = answers["slides"].as_array().unwrap();
    assert_eq!(slides.len(), 1);
    assert_eq!(slides[0]["fileName"], "weaving.txt");
    let costs = &answers["costs"];
    assert_eq!(costs["total"], 99.8);
    assert_eq!(costs["rows"].as_array().map(Vec::len), Some(1));
    assert_eq!(costs["rows"][0]["description"], "Train");
}

fn folder() -> PathBuf {
    let folder = env::temp_dir().join(format!("ows-fill-{}", now()));
    fs::create_dir_all(&folder).unwrap();
    for (name, text) in [
        ("weaving.txt", "How it weaves"),
        ("looms.txt", "Looms"),
        ("mark.png", "no picture"),
    ] {
        fs::write(folder.join(name), text).unwrap();
    }
    folder
}

fn walk(name: &str, look: &str, language: Language, size: (f32, f32)) {
    let Some(mut tour) = tour(name, look, language, size, vec![ows_forms::entry()]) else {
        return;
    };
    let tour = &mut tour;
    let folder = folder();
    let form = Made::new(tour, FORM, &format!("Autumn meeting {}", now()));
    form.go(tour);
    tour.shot("top");
    about(tour);
    talk(tour, &folder);
    wishes(tour);
    press(tour, "submit");
    tour.wait("sent");
    tour.shot("sent");
    let mine = form.mine(tour);
    assert_eq!(mine.len(), 1);
    let id = mine[0]["id"].as_str().unwrap().to_owned();
    let read = call(tour, "forms.response.get", json!({ "id": id }));
    compare(&read["answers"]);
    assert_eq!(read["respondentInputEmail"], "ada@example.com");

    // The same answers are changed, not given once more. As a guest there is no talk any more.
    tour.click("edit-answers");
    tour.bring("question What is your name?");
    write(
        tour,
        "answer What is your name?",
        "Ada, Countess of Lovelace",
    );
    press(tour, "How do you take part?: Guest");
    on_to(tour, "How likely do you come again?");
    press(tour, "submit");
    tour.wait("sent");
    let read = call(tour, "forms.response.get", json!({ "id": id }));
    assert_eq!(read["answers"]["name"], "Ada, Countess of Lovelace");
    assert_eq!(read["answers"]["talk"], Value::Null);
    assert_eq!(read["answers"]["likely"], 6);
    assert_eq!(form.mine(tour).len(), 1);

    // Who opens it again finds what they gave, and what is typed waits while they are elsewhere.
    tour.click("another");
    tour.bring("question What is your name?");
    write(tour, "answer What is your name?", "Somebody else");
    apart(tour, &form);
    form.go(tour);
    tour.bring("clear");
    tour.click("clear");
    tour.wait("confirm");
    tour.shot("clear");
    tour.click("confirm");
    tour.wait_gone("confirm");
    press(tour, "next");
    tour.bring("wrong What is your name?");
    closed(tour, &form);
    form.away(tour);
    fs::remove_dir_all(&folder).unwrap();
}
/// In a window of its own something typed is not lost by closing it: that is asked first.
fn apart(tour: &mut Tour, form: &Made) {
    let route = Route::of(["forms", &form.id, "respond"]);
    tour.update(|window, cx| assert!(ows_ui::apart::opens(&route, window, cx)));
    tour.turn_to(1);
    write(tour, "answer What is your name?", "Somebody in a window");
    tour.keys("secondary-w");
    tour.wait("confirm");
    tour.shot("leave");
    tour.keys("escape");
    tour.wait_gone("confirm");
    tour.bring("question What is your name?");
    tour.keys("secondary-w");
    tour.click("confirm");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
    assert_eq!(form.mine(tour).len(), 1, "nothing was sent");
}
/// It takes no more answers: whoever has it open reads so.
fn closed(tour: &mut Tour, form: &Made) {
    let input = json!({ "id": form.id, "publishing": { "acceptingResponses": false } });
    call(tour, "forms.form.update", input);
    form.go(tour);
    tour.bring("form-closed");
    tour.shot("closed");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_form_is_filled_in() {
    walk("fill", "google:light", Language::Chinese, (1280., 860.));
}
#[test]
#[ignore = "needs a workspace that runs"]
fn in_a_narrow_window() {
    walk(
        "fill-narrow",
        "google:dark",
        Language::English,
        (480., 860.),
    );
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_quiz_says_how_it_went() {
    let entries = || vec![ows_forms::entry()];
    let Some(mut tour) = tour(
        "quiz",
        "google:light",
        Language::English,
        (1100., 860.),
        entries(),
    ) else {
        return;
    };
    let tour = &mut tour;
    let quiz = Made::new(tour, QUIZ, &format!("A small quiz {}", now()));
    quiz.go(tour);
    tour.wait("question The capital of France?");
    tour.shot("quiz");
    write(tour, "answer The capital of France?", "Paris");
    press(tour, "Two and two?: Three");
    press(tour, "submit");
    tour.wait("score");
    tour.shot("score");

    // Somebody who only answers it, in the dark.
    if let Ok(other) = env::var("OWS_TOUR_OTHER") {
        let cookie = fs::read_to_string(other).expect("OWS_TOUR_OTHER can be read");
        let (address, _) = Tour::at().unwrap();
        let mut other = tour_at(
            &address,
            cookie.trim(),
            "quiz-other",
            "slack.plum:dark",
            Language::Chinese,
            (900., 760.),
            entries(),
        );
        quiz.go(&mut other);
        other.wait("question Two and two?");
        assert!(!other.sees("edit"), "only its builders change it");
        other.shot("other");
    }
    quiz.away(tour);
}

/// The link that anyone may use. The workspace of a walk may not allow one, so what the server answers there is made up:
/// everything else goes through to it.
#[test]
#[ignore = "needs a workspace that runs"]
fn anyone_answers_with_the_link() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let door = Door::before(&address);
    let mut form: Value = serde_json::from_str(QUIZ).unwrap();
    form["id"] = "open".into();
    form["status"] = "published".into();
    form["acceptingResponses"] = true.into();
    form["requiresSignIn"] = false.into();
    form["collectIdentity"] = "respondent_input".into();
    form["quizConfig"] = Value::Null;
    let riddle = |nonce: &str, prompt: &str| json!({ "nonce": nonce, "prompt": prompt, "token": format!("token {nonce}"), "expiresAt": 0 });
    form["challengeRequired"] = true.into();
    form["challenge"] = riddle("one", "Which word is written here: blue");
    door.answers("GET /workspace-api/forms/public/open", 200, form.clone());

    let entries = vec![ows_forms::entry()];
    let mut tour = tour_at(
        door.address(),
        &cookie,
        "public",
        "google:light",
        Language::English,
        (1100., 860.),
        entries,
    );
    let tour = &mut tour;
    let go = |tour: &mut Tour, token: &str| {
        let route = Route::of(["public-forms", token]);
        tour.update(|window, cx| ows_ui::open(route, window, cx));
    };
    go(tour, "open");
    tour.wait("challenge");
    let email = text(tour, "forms.runner.yourEmail");
    write(tour, &format!("answer {email}"), "somebody@example.com");
    write(tour, "answer The capital of France?", "Paris");
    press(tour, "Two and two?: Four");
    write(tour, "challenge", "green");
    tour.shot("public");
    let refused = json!({
        "code": "forbidden", "message": "That was not the word.", "retryable": false,
        "detail": { "challenge": riddle("two", "Which word is written here: red") },
    });
    let to = "POST /workspace-api/forms/public/open/responses";
    door.answers(to, 403, refused);
    press(tour, "submit");
    tour.wait("form-problem");
    tour.shot("public-refused");
    let asked = door.asked(to);
    assert_eq!(asked["challenge"]["nonce"], "one");
    assert_eq!(asked["challenge"]["answer"], "green");
    assert_eq!(asked["respondentInputEmail"], "somebody@example.com");
    assert_eq!(asked["answers"], json!({ "city": "Paris", "sum": "Four" }));
    // The next question stands there with an empty field, and the answers are still there.
    let sent = json!({
        "response": {
            "id": "r", "formId": "open", "baseRecordId": "b", "answers": {}, "gradeStatus": "not_graded",
            "recordLocked": false, "version": 1, "createdAt": 0, "updatedAt": 0,
        },
        "confirmationMessage": "Thank you.", "showSubmitAnother": true, "allowEditAfterSubmit": true,
    });
    door.answers(to, 200, sent);
    // The keyboard is in it.
    tour.write("red");
    press(tour, "submit");
    tour.wait("sent");
    assert_eq!(door.asked(to)["challenge"]["token"], "token two");
    assert!(
        !tour.sees("edit-answers"),
        "nobody knows whose answers they are"
    );
    tour.shot("public-sent");

    let locked = json!({
        "code": "unauthorized", "message": "This form is for members of the workspace.", "retryable": false,
        "detail": { "reason": "sign_in_required" },
    });
    door.answers("GET /workspace-api/forms/public/locked", 403, locked);
    go(tour, "locked");
    tour.wait("sign-in");
    tour.shot("public-sign-in");
    let gone =
        json!({ "code": "not_found", "message": "This form is closed.", "retryable": false });
    door.answers("GET /workspace-api/forms/public/gone", 404, gone);
    go(tour, "gone");
    tour.wait("form-none");
    assert!(!tour.sees("sign-in"));
    tour.shot("public-gone");
}
