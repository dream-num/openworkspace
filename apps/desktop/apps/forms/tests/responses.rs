//! The answers to a form and its settings, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_OTHER=…
//! cargo test -p ows-forms --test responses -- --ignored`. `OWS_TOUR_OTHER` holds the session of a second member, and
//! `OWS_TOUR_MODEL` the address of the stand-in for a model, `tests/support/model-stub.mjs`. The form is made anew with a
//! question of every kind, and everything that came of it goes to the trash at the end.

use ows_client::{Address, Api, Client};
use ows_shell::testing::tour;
use ows_ui::{Language, Route, Workspace, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const SIZE: (f32, f32) = (1280., 800.);

fn ask(api: &Api, id: &str, input: &Value) -> Value {
    api.call_value(id, input)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}
/// The other member, by the session they have.
fn other(address: &Address) -> Api {
    let file = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER names a file");
    let cookie = std::fs::read_to_string(file).expect("OWS_TOUR_OTHER can be read");
    Api::with_cookie(&Client::default(), address.clone(), cookie.trim(), "en-US")
}
/// Puts what the workspace knows into the places that the answers keep for it.
fn known(value: &mut Value, all: &[(&str, Value)]) {
    match value {
        Value::String(text) => {
            if let Some((_, known)) = all.iter().find(|(name, _)| name == text) {
                *value = known.clone();
            }
        }
        Value::Array(some) => some.iter_mut().for_each(|one| known(one, all)),
        Value::Object(some) => some.values_mut().for_each(|one| known(one, all)),
        _ => {}
    }
}

/// The form with its answers.
struct Sample {
    ada: Api,
    grace: Api,
    id: String,
    base: String,
    texts: Value,
}
impl Sample {
    fn make(tour: &mut Tour, language: Language, mark: &str) -> Self {
        let ada: Api = tour.update(|_, cx| Workspace::of(cx).api.clone());
        let grace = other(ada.address());
        let mut texts: Value = serde_json::from_str(include_str!("responses.json")).unwrap();
        let mut texts = texts[match language {
            Language::English => "en",
            Language::Chinese => "zh-CN",
        }]
        .take();
        let title = format!("{} {mark}", texts["form"]["title"].as_str().unwrap());
        texts["form"]["title"] = title.into();
        // An answer that is locked stays, and so does its form, for good. The walk locks them only where that is asked for.
        texts["form"]["quizConfig"]["lockRecordsOnGrade"] = locks().into();
        let form = ask(&ada, "forms.form.create", &texts["form"]);
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let id = text(&form["id"]);
        ask(&ada, "forms.form.publish", &json!({ "id": id }));

        Self {
            base: text(&form["baseFileId"]),
            id,
            ada,
            grace,
            texts,
        }
    }
    /// Sends the answers, by turns as one and as the other member.
    fn answer(&mut self) {
        let sent = json!({
            "questionId": "proof",
            "fileName": self.texts["file"],
            "mediaType": "text/plain",
            // "All 214 tests passed.\n"
            "contentBase64": "QWxsIDIxNCB0ZXN0cyBwYXNzZWQuCg==",
        });
        let file = self
            .ada
            .post::<Value>(&format!("/workspace-api/forms/{}/uploads", self.id), &sent);
        let file = file.expect("the file is taken");
        let me = |api: &Api| {
            let session = api
                .get::<Value>("/workspace-api/session")
                .expect("a session");
            let id = session["principal"]["user"]["id"].as_str();
            json!(id.expect("somebody is signed in"))
        };
        let departments = ask(&self.ada, "organization.department.list", &json!({}));
        let all = [
            ("@ada", me(&self.ada)),
            ("@grace", me(&self.grace)),
            ("@department", departments["departments"][0]["id"].clone()),
            ("@file", json!([file])),
        ];
        for one in self.texts["answers"].as_array_mut().unwrap() {
            let who = if one["by"] == "ada" {
                &self.ada
            } else {
                &self.grace
            };
            known(&mut one["answers"], &all);
            let input = json!({ "formId": self.id, "answers": one["answers"] });
            ask(who, "forms.response.submit", &input);
        }
    }
    fn form(&self) -> Value {
        ask(&self.ada, "forms.form.get", &json!({ "id": self.id }))["form"].take()
    }
    fn answers(&self) -> Vec<Value> {
        let all = ask(
            &self.ada,
            "forms.response.list",
            &json!({ "formId": self.id }),
        );
        all["responses"].as_array().unwrap().clone()
    }
    fn text(&self, name: &str) -> &str {
        self.texts[name].as_str().unwrap()
    }
    fn question(&self, id: &str) -> &str {
        let all = self.texts["form"]["questions"].as_array().unwrap();
        let of = all.iter().find(|one| one["id"] == id).unwrap();
        of["title"].as_str().unwrap()
    }
    /// Puts all that the form made in Drive into the trash.
    fn remove(&self) {
        let form = self.form();
        if locks() {
            return println!("the workspace keeps the form {}", self.id);
        }
        ask(&self.ada, "forms.form.delete", &json!({ "id": self.id }));
        let made = [
            json!(self.base),
            form["linkedSheetFileId"].clone(),
            form["uploadFolderId"].clone(),
        ];
        for file in made.iter().filter(|file| file.is_string()) {
            ask(&self.ada, "drive.file.trash", &json!({ "id": file }));
        }
    }
}

/// Whether graded answers are locked, with `OWS_TOUR_LOCKS`: the workspace then keeps the form that the walk made.
fn locks() -> bool {
    std::env::var("OWS_TOUR_LOCKS").is_ok()
}

/// Tells the stand-in for a model what to answer. False where there is none.
fn model_says(answer: &Value) -> bool {
    let Ok(model) = std::env::var("OWS_TOUR_MODEL") else {
        return false;
    };
    let address = Address::parse(&model).expect("OWS_TOUR_MODEL is an address");
    let stub = Api::with_cookie(&Client::default(), address.unencrypted(), "", "en-US");
    let answers = json!([{ "promptIncludes": "untrusted-responses", "text": answer.to_string() }]);
    let script = json!({ "model": "gpt-4.1", "responses": answers });
    stub.post::<Value>("/stub/script", &script)
        .expect("the stand-in takes a script");
    true
}

fn open(tour: &mut Tour, sample: &Sample, tab: &str) {
    let to = Route::of(["forms", &sample.id]).with("tab", tab);
    tour.update(|window, cx| ows_ui::open(to, window, cx));
}
/// Waits until the server has it.
fn until(tour: &mut Tour, sample: &Sample, what: &str, done: impl Fn(&Sample) -> bool) {
    tour.until(what, |_| done(sample).then_some(()));
}

fn walk(look: &str, language: Language, mark: &str) {
    let entries = vec![ows_forms::entry()];
    let Some(mut tour) = tour("responses", look, language, SIZE, entries) else {
        return;
    };
    let tour = &mut tour;
    tour.wait("view all");
    let mut sample = Sample::make(tour, language, mark);
    // Whatever goes wrong on the way, nothing of it stays.
    let walked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        open(tour, &sample, "responses");
        tour.wait("no-answers");
        tour.shot("empty");
        sample.answer();
        let sample = &sample;
        summary(tour, sample);
        by_question(tour, sample);
        one_by_one(tour, sample);
        around(tour, sample);
        narrow(tour, sample);
        settings(tour, sample);
    }));
    sample.remove();
    if let Err(problem) = walked {
        std::panic::resume_unwind(problem);
    }
}

fn summary(tour: &mut Tour, sample: &Sample) {
    // The answers came in while the page stood open.
    tour.wait("pie");
    tour.shot("summary");
    // The pointer on a value of the legend, and then on a slice, which is the lower half of the first pie.
    let value = sample.texts["form"]["questions"][0]["options"][1]["label"].as_str();
    tour.hover(&format!("value {}", value.unwrap()));
    tour.shot("summary-value");
    let pie = tour.wait("pie");
    for down in [40., 44., 48.] {
        tour.hover_at(gpui::point(pie.center().x, pie.center().y + gpui::px(down)));
    }
    tour.shot("summary-slice");
    for at in 1..=6 {
        tour.scroll("answers", 620.);
        tour.shot(&format!("summary-{at}"));
    }
    tour.scroll("answers", -6000.);
    if model_says(&sample.texts["summary"]) {
        tour.click("sum-up");
        tour.wait("themes");
        tour.shot("themes");
    }
    // Another answer comes in while they are looked at: what the model said is of fewer, and goes.
    let input = json!({ "formId": sample.id, "answers": sample.texts["answers"][3]["answers"] });
    ask(&sample.grace, "forms.response.submit", &input);
    tour.wait_gone("themes");
    tour.shot("summary-live");
    assert_eq!(sample.answers().len(), 6);
}

fn by_question(tour: &mut Tour, sample: &Sample) {
    tour.click("view question");
    tour.wait("answer 1");
    tour.shot("question");
    tour.click("after");
    tour.wait("answer 1");
    tour.shot("question-next");
    let titles = sample.texts["form"]["questions"].as_array().unwrap().iter();
    let titles = titles.enumerate().map(|(at, one)| {
        let title = one["title"].as_str().unwrap();
        format!("choose {}. {title}", at + 1)
    });
    let titles: Vec<_> = titles.collect();
    for id in ["costs", "tools", "proof", "mentor", "stars"] {
        let all = sample.texts["form"]["questions"].as_array().unwrap();
        let choice = &titles[all.iter().position(|one| one["id"] == id).unwrap()];
        tour.click("question");
        tour.pass(Duration::from_millis(200));
        // The menu is long: it is scrolled where the pointer is on one of its lines.
        for turn in 0..12 {
            if tour.sees(choice) {
                break;
            }
            let line = titles.iter().find(|line| tour.sees(line)).unwrap().clone();
            tour.scroll(&line, if turn < 6 { 180. } else { -180. });
        }
        if id == "costs" {
            tour.shot("question-choose");
        }
        tour.click(choice);
        tour.wait_gone(choice);
        tour.wait("answer 1");
        tour.shot(&format!("question-{id}"));
    }
}

fn one_by_one(tour: &mut Tour, sample: &Sample) {
    tour.click("view individual");
    tour.wait("who");
    tour.shot("individual");
    tour.click("after");
    tour.click("before");
    for at in 1..=5 {
        tour.scroll("answers", 620.);
        tour.shot(&format!("individual-{at}"));
    }
    tour.scroll("answers", -9000.);
    let why = sample.question("why").to_owned();
    tour.bring(&format!("asked {why}"));
    let place = tour.wait(&format!("points {why}"));
    tour.click_at(gpui::point(place.center().x, place.top() + gpui::px(40.)));
    tour.keys("cmd-a");
    tour.write("4");
    let place = tour.wait(&format!("feedback {why}"));
    tour.click_at(gpui::point(place.center().x, place.top() + gpui::px(40.)));
    tour.write(sample.text("feedback"));
    tour.shot("grade");
    // Whoever looks at somebody else finds what was typed again.
    tour.bring("after");
    tour.click("after");
    tour.click("before");
    tour.bring("save-grades");
    tour.click("save-grades");
    let graded = |sample: &Sample, status: &str| {
        let all = sample.answers();
        let of = all.iter().find(|one| !one["manualGrades"]["why"].is_null());
        of.is_some_and(|one| {
            assert_eq!(one["manualGrades"]["why"]["points"], 4);
            assert_eq!(
                one["manualGrades"]["why"]["feedback"],
                sample.text("feedback")
            );
            one["gradeStatus"] == status
        })
    };
    until(tour, sample, "the grades are saved", |sample| {
        graded(sample, "graded")
    });
    tour.shot("graded");
    tour.wait("release-grades");
    tour.click("release-grades");
    until(tour, sample, "the grades are released", |sample| {
        graded(sample, "released")
    });
    tour.scroll("answers", -9000.);
    tour.wait("who");
    if locks() {
        tour.hover("delete-response");
        tour.shot("locked");
    }

    // An answer that is not locked can be deleted, once that is said twice.
    tour.click("after");
    let count = sample.answers().len();
    tour.wait("delete-response");
    tour.click("delete-response");
    tour.wait("confirm");
    tour.shot("delete");
    tour.click("confirm");
    until(tour, sample, "the answer is gone", |sample| {
        sample.answers().len() == count - 1
    });
    tour.shot("deleted");
}

fn around(tour: &mut Tour, sample: &Sample) {
    tour.click("release-all");
    until(tour, sample, "all grades are released", |sample| {
        let all = sample.answers();
        all.iter().all(|one| one["gradeStatus"] == "released")
    });
    tour.click("view summary");
    tour.click("link-sheet");
    until(tour, sample, "the sheet is there", |sample| {
        sample.form()["linkedSheetFileId"].is_string()
    });
    tour.wait("open-sheet");
    tour.click("accepting");
    until(tour, sample, "no more answers", |sample| {
        sample.form()["publishing"]["acceptingResponses"] == false
    });
    tour.shot("around");
    tour.click("accepting");
    until(tour, sample, "answers again", |sample| {
        sample.form()["publishing"]["acceptingResponses"] == true
    });
}

fn narrow(tour: &mut Tour, sample: &Sample) {
    tour.resize(480., 800.);
    tour.wait("answers");
    tour.shot("narrow-summary");
    for at in 1..=3 {
        tour.scroll("answers", 620.);
        tour.shot(&format!("narrow-summary-{at}"));
    }
    tour.scroll("answers", -9000.);
    tour.click("view individual");
    tour.wait("who");
    tour.shot("narrow-individual");
    for at in 1..=2 {
        tour.scroll("answers", 620.);
        tour.shot(&format!("narrow-individual-{at}"));
    }
    open(tour, sample, "settings");
    tour.click("tab settings");
    tour.wait("settings-page");
    tour.shot("narrow-settings");
    tour.scroll("settings-page", 700.);
    tour.shot("narrow-settings-end");
    tour.scroll("settings-page", -3000.);
    tour.resize(SIZE.0, SIZE.1);
}

fn settings(tour: &mut Tour, sample: &Sample) {
    tour.wait("make-quiz");
    tour.shot("settings");
    let choose = |tour: &mut Tour, field: &str, language: usize| {
        tour.click(field);
        let texts = [
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
        ];
        let texts: Value = serde_json::from_str(texts[language]).unwrap();
        let id = match field {
            "release-mode" => "forms.settings.releaseImmediately",
            _ => "forms.settings.identityInput",
        };
        let choice = format!("choose {}", texts[id].as_str().unwrap());
        tour.wait(&choice);
        tour.shot(&format!("settings-{field}"));
        tour.click(&choice);
        tour.wait_gone(&choice);
    };
    let language = tour.update(|_, cx| match ows_ui::Words::language(cx) {
        Language::English => 0,
        Language::Chinese => 1,
    });
    choose(tour, "release-mode", language);
    for turn in ["show-points", "show-correct"] {
        tour.click(turn);
    }
    choose(tour, "identity", language);
    for turn in ["limit-one", "allow-edit", "shuffle", "notify-owners"] {
        tour.bring(turn);
        tour.click(turn);
    }
    tour.bring("most");
    tour.click("most");
    tour.write("250");
    tour.click("closing");
    tour.pass(Duration::from_millis(400));
    tour.shot("settings-closing");
    // The days stand over the field. The last of them is in this month's last week or behind it.
    let field = tour.wait("closing");
    tour.click_at(gpui::point(
        field.left() + gpui::px(194.),
        field.top() - gpui::px(66.),
    ));
    tour.keys("escape");
    tour.shot("settings-closes");
    tour.bring("message");
    tour.click("message");
    tour.keys("cmd-a");
    tour.write(sample.text("thanks"));
    tour.bring("send-copy");
    tour.click("send-copy");
    tour.shot("settings-end");
    let before = sample.form();
    tour.bring("save-settings");
    tour.click("save-settings");
    until(tour, sample, "the settings are saved", |sample| {
        sample.form()["version"] != before["version"]
    });
    tour.shot("settings-saved");
    let after = sample.form();
    let was = |of: &Value, path: &str| of.pointer(path).cloned().unwrap_or(Value::Null);
    for (path, now) in [
        ("/quizConfig/releaseMode", json!("immediately")),
        ("/quizConfig/showPointValues", json!(false)),
        ("/quizConfig/showCorrectAnswers", json!(false)),
        ("/publishing/collectIdentity", json!("respondent_input")),
        ("/publishing/limitOneResponse", json!(true)),
        ("/publishing/allowEditAfterSubmit", json!(true)),
        ("/publishing/shuffleQuestions", json!(true)),
        ("/publishing/notifyOwners", json!(true)),
        ("/publishing/maxResponses", json!(250)),
        (
            "/postSubmit/confirmationMessage",
            json!(sample.text("thanks")),
        ),
    ] {
        assert_eq!(was(&after, path), now, "{path}");
        assert_ne!(was(&before, path), now, "{path} was so before");
    }
    let closing = was(&after, "/publishing/closingAt");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.unwrap().as_millis() as f64;
    assert!(closing.as_f64().is_some_and(|at| at > now), "{closing}");
    let copy = "/postSubmit/sendCopyToRespondent";
    assert_ne!(was(&before, copy), was(&after, copy));
    let audience = "/publishing/audience";
    assert_eq!(was(&before, audience), was(&after, audience));

    // The most answers are cleared again, and the quiz with what belongs to it.
    tour.bring("most");
    tour.click("most");
    tour.keys("cmd-a backspace");
    tour.scroll("settings-page", -3000.);
    tour.wait("make-quiz");
    tour.click("make-quiz");
    tour.wait_gone("release-mode");
    tour.shot("settings-no-quiz");
    // Whose answers are anonymous is asked for no address: the server says so, and the page shows it.
    tour.bring("anonymous");
    tour.click("anonymous");
    tour.bring("save-settings");
    tour.click("save-settings");
    until(tour, sample, "the quiz is none", |sample| {
        sample.form()["quizConfig"]["enabled"] == false
    });
    let last = sample.form();
    assert_eq!(was(&last, "/publishing/maxResponses"), Value::Null);
    assert_eq!(was(&last, "/publishing/anonymousInternal"), true);
    let identity = was(&last, "/publishing/collectIdentity");
    assert_eq!(identity, "do_not_collect");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_chinese() {
    walk("clear:light", Language::Chinese, "1");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_english() {
    walk("google:dark", Language::English, "2");
}
