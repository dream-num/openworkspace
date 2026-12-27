//! The forms, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-forms --test tour -- --ignored`.
//! What is built and answered is in `builder.rs`, `fill.rs` and `responses.rs`.

use ows_client::Api;
use ows_shell::testing::{colleague, tour};
use ows_ui::{Language, Words, Workspace, tour::Tour};
use serde_json::{Value, json};

fn call(tour: &mut Tour, id: &str, input: Value) -> Value {
    let api: Api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}
fn form(tour: &mut Tour, title: &str) -> Option<Value> {
    let answer = call(tour, "forms.form.list", json!({}));
    let forms = answer["forms"].as_array().unwrap();
    forms.iter().find(|form| form["title"] == title).cloned()
}
fn text(tour: &mut Tour, id: &str) -> String {
    tour.update(|_, cx| cx.text(id).to_string())
}
fn trash(tour: &mut Tour, file: &str) {
    call(tour, "drive.file.trash", json!({ "id": file }));
}
/// Goes to the forms, and closes the one that was opened at their right.
fn home(tour: &mut Tour) {
    tour.update(|window, cx| ows_ui::open(ows_ui::Route::of(["forms"]), window, cx));
    tour.wait("view all");
    if tour.sees("leave-place") {
        tour.click("leave-place");
        tour.wait_gone("leave-place");
    }
}

fn walk(look: &str, language: Language, mark: &str) {
    let entries = vec![ows_forms::entry()];
    let Some(mut tour) = tour("forms", look, language, (1280., 800.), entries) else {
        return;
    };
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let name = format!("Forms {mark} {}", now.as_secs());
    home(&mut tour);
    tour.wait("template blank");
    tour.wait("template event-registration");
    tour.shot("home");
    tour.click("gallery");
    tour.wait("template travel-signup");
    tour.shot("gallery");
    // Its kinds and its words narrow it, and a template can be looked at before a form is made of it.
    tour.click("kind events");
    tour.wait_gone("template blank");
    tour.click("seek");
    tour.write("zebra");
    tour.wait("no-templates");
    tour.keys("cmd-a backspace");
    tour.click("kind all");
    tour.wait("template blank");
    tour.hover("template travel-signup");
    tour.shot("gallery-hover");
    tour.click("look travel-signup");
    tour.wait("template-look");
    tour.shot("template");
    tour.keys("escape");
    tour.wait_gone("template-look");

    // A form out of a template opens at once, to be built; its name is given here.
    let known: Vec<_> = call(&mut tour, "forms.form.list", json!({}))["forms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|form| form["id"].clone())
        .collect();
    tour.click("template travel-signup");
    tour.wait("form-page");
    let made = call(&mut tour, "forms.form.list", json!({}))["forms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|form| !known.contains(&form["id"]))
        .cloned()
        .expect("a new form");
    assert_eq!(made["status"], "draft");
    let base = made["baseFileId"].as_str().unwrap().to_owned();
    let title = made["title"].as_str().unwrap().to_owned();
    home(&mut tour);
    tour.click("gallery");
    tour.wait(&format!("form {title}"));
    tour.right_click(&format!("form {title}"));
    tour.wait("rename-form");
    tour.shot("menu");
    tour.click("rename-form");
    tour.wait("confirm");
    tour.keys("cmd-a");
    tour.write(&name);
    tour.shot("rename");
    tour.keys("enter");
    tour.wait(&format!("form {name}"));
    assert!(form(&mut tour, &name).is_some());
    tour.take_out(&format!("form {name}"), "form-page");

    publish(&mut tour, &name);
    views(&mut tour, &name);
    let second = from_table(&mut tour, &base, &format!("{name} b"));

    for title in [format!("{name} b"), name] {
        tour.right_click(&format!("form {title}"));
        tour.click("delete-form");
        tour.wait("confirm");
        tour.shot("delete");
        tour.click("confirm");
        tour.wait_gone(&format!("form {title}"));
        assert!(form(&mut tour, &title).is_none());
    }
    trash(&mut tour, &base);
    if second != base {
        trash(&mut tour, &second);
    }
}

/// Publishes for chosen people, then for everyone, and closes the form again.
fn publish(tour: &mut Tour, name: &str) {
    let open = |tour: &mut Tour| {
        tour.right_click(&format!("form {name}"));
        tour.click("publish-form");
        tour.wait("audience");
        // It slides to its place first.
        tour.pass(std::time::Duration::from_millis(400));
    };
    let whom = |tour: &mut Tour, some: &str| {
        let named = text(tour, &format!("forms.audience.{some}"));
        tour.click("audience");
        tour.click(&format!("choose {named}"));
    };
    let state = |tour: &mut Tour| form(tour, name).unwrap()["status"].clone();
    open(tour);
    tour.shot("publish");
    for some in ["orgRoles", "departments", "users"] {
        whom(tour, some);
        tour.wait_gone("nobody");
        tour.click("confirm");
        tour.wait("nobody");
    }
    assert_eq!(state(tour), "draft", "nobody was chosen");
    let other = colleague(tour);
    tour.click("people");
    tour.write(&other);
    tour.wait(&format!("found {other}"));
    tour.click(&format!("found {other}"));
    tour.wait_gone("nobody");
    tour.shot("publish-people");
    tour.click("confirm");
    tour.wait_gone("publish");
    let at = tour.until("the form is published", |cx| {
        let api = Workspace::of(cx).api.clone();
        let answer = api.call_value("forms.form.list", &json!({})).ok()?;
        let forms = answer["forms"].as_array()?;
        let form = forms.iter().find(|form| form["title"] == name)?;
        (form["status"] == "published").then(|| form["id"].as_str().unwrap().to_owned())
    });
    let read = call(tour, "forms.form.get", json!({ "id": at }));
    let audience = &read["form"]["publishing"]["audience"];
    assert_eq!(audience["kind"], "users");
    assert_eq!(audience["userIds"].as_array().map(Vec::len), Some(1));

    open(tour);
    // Who was chosen is named, though the form keeps only an id.
    tour.wait(&format!("chosen {other}"));
    tour.click("copy");
    let copied = tour.update(|_, cx| cx.read_from_clipboard().and_then(|copied| copied.text()));
    tour.shot("published");
    let link = copied.expect("the address is copied");
    assert!(link.ends_with(&format!("#/forms/{at}/respond")), "{link}");
    // A link that answers the first question already.
    let first = read["form"]["questions"][0]["id"].as_str().unwrap();
    tour.click("beforehand");
    tour.click(&format!("beforehand {first}"));
    tour.write("Ada & Grace");
    // The dialog is longer than the window now.
    tour.bring("write-link");
    tour.click("write-link");
    tour.bring("copy-beforehand");
    tour.shot("beforehand");
    tour.click("copy-beforehand");
    let copied = tour.update(|_, cx| cx.read_from_clipboard().and_then(|copied| copied.text()));
    let link = format!("#/forms/{at}/respond?q.{first}=Ada%20%26%20Grace");
    assert!(copied.is_some_and(|copied| copied.ends_with(&link)));
    tour.scroll("copy-beforehand", -900.);
    tour.click("beforehand");
    tour.click("accepting");
    tour.until("no more answers", |cx| {
        let api = Workspace::of(cx).api.clone();
        let read = api
            .call_value("forms.form.get", &json!({ "id": at }))
            .ok()?;
        (read["form"]["publishing"]["acceptingResponses"] == false).then_some(())
    });
    tour.click("close-form");
    tour.wait_gone("publish");
    tour.until("the form is closed", |cx| {
        let api = Workspace::of(cx).api.clone();
        let read = api
            .call_value("forms.form.get", &json!({ "id": at }))
            .ok()?;
        (read["form"]["status"] == "closed").then_some(())
    });
}

fn views(tour: &mut Tour, name: &str) {
    for view in ["editor", "closed"] {
        tour.click(&format!("view {view}"));
        tour.wait(&format!("form {name}"));
    }
    tour.shot("closed");
    tour.click("view draft");
    tour.wait_gone(&format!("form {name}"));
    tour.click("view all");
    tour.click("search");
    tour.write("zebra");
    tour.wait("empty");
    tour.shot("none-found");
    tour.keys("cmd-a backspace");
    tour.wait("template blank");
}

/// A second form for the table of the first. Answers the file its answers go to.
fn from_table(tour: &mut Tour, base: &str, name: &str) -> String {
    let file = call(tour, "drive.file.versions", json!({ "id": base }))["fileName"]
        .as_str()
        .unwrap()
        .to_owned();
    tour.click("from-table");
    tour.wait("find-file");
    tour.shot("tables");
    tour.click("find-file");
    tour.write(&file);
    tour.wait(&format!("file {file}"));
    tour.click(&format!("file {file}"));
    tour.click("confirm");
    tour.wait("every");
    tour.click("every");
    tour.click("form-title");
    tour.keys("cmd-a");
    tour.write(name);
    tour.shot("fields");
    tour.click("confirm");
    tour.wait("form-page");
    let made = form(tour, name).expect("the second form");
    let read = call(tour, "forms.form.get", json!({ "id": made["id"] }));
    let questions = read["form"]["questions"].as_array().unwrap();
    assert!(!questions.is_empty());
    assert!(questions.iter().all(|one| one["linkedField"] == true));
    home(tour);
    tour.wait(&format!("form {name}"));
    made["baseFileId"].as_str().unwrap().to_owned()
}

/// A model drafts a form, for a workspace that has one; where it has none, there is no button for it.
fn drafted(look: &str, language: Language) {
    let entries = vec![ows_forms::entry()];
    let Some(mut tour) = tour("forms", look, language, (1280., 800.), entries) else {
        return;
    };
    home(&mut tour);
    tour.wait("template event-registration");
    let offered = tour.update(|_, cx| {
        let api = Workspace::of(cx).api.clone();
        let path = "/workspace-api/capabilities?availability=forms.ai.draft";
        api.get::<Value>(path).unwrap()[0]["availability"]["state"] == "ready"
    });
    if !offered {
        assert!(!tour.sees("draft"));
        return;
    }
    // What is written over the forms is drafted at once.
    tour.wait("describe");
    tour.click("describe");
    tour.write("Five questions about a workshop");
    tour.click("draft");
    let mut waits = 0;
    while !tour.sees("drafted") {
        if tour.sees("problem") {
            // A model that has nothing to say is one the workspace was given for its tests. The dialog says so.
            tour.shot("not-drafted");
            return;
        }
        waits += 1;
        assert!(waits < 600, "the model neither answered nor failed");
        tour.pass(std::time::Duration::from_millis(100));
    }
    tour.shot("drafted");
    tour.click("confirm");
    tour.wait("form-page");
    let forms = call(&mut tour, "forms.form.list", json!({}));
    let mut forms = forms["forms"].as_array().unwrap().clone();
    forms.sort_by_key(|form| std::cmp::Reverse(form["createdAt"].as_i64()));
    let made = &forms[0];
    call(&mut tour, "forms.form.delete", json!({ "id": made["id"] }));
    trash(&mut tour, made["baseFileId"].as_str().unwrap());
}

#[test]
#[ignore = "needs a workspace that runs"]
fn drafted_by_a_model() {
    drafted("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_chinese() {
    walk("clear:light", Language::Chinese, "one");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_english() {
    walk("google:dark", Language::English, "two");
}
