//! A form that is built, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-forms --test builder
//! -- --ignored`. `OWS_TOUR_MODEL` is the address of the stand-in for a model, `tests/support/model-stub.mjs`; without
//! one nothing is asked of the agent. The forms and their tables go to the trash at the end.

use ows_client::{Address, Api, Client};
use ows_shell::testing::tour;
use ows_ui::{Language, Route, Words, Workspace, tour::Tour};
use serde_json::{Value, json};

const SIZE: (f32, f32) = (1600., 900.);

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
fn go(tour: &mut Tour, id: &str) {
    let route = Route::of(["forms", id]);
    tour.update(|window, cx| ows_ui::open(route, window, cx));
    tour.wait("builder-cards");
}
/// Waits until the server has the form like this.
fn saved(tour: &mut Tour, id: &str, what: &str, holds: impl Fn(&Value) -> bool) -> Value {
    let api = api(tour);
    tour.until(what, |_| {
        let read = api
            .call_value("forms.form.get", &json!({ "id": id }))
            .ok()?;
        holds(&read["form"]).then(|| read["form"].clone())
    })
}
/// Writes a field anew.
fn write(tour: &mut Tour, name: &str, words: &str) {
    tour.bring(name);
    tour.click(name);
    tour.keys("cmd-a");
    tour.write(words);
}
/// Chooses in a menu by the text of a catalog.
fn choose(tour: &mut Tour, field: &str, label: &str) {
    tour.bring(field);
    tour.click(field);
    tour.click(&format!("choose {label}"));
}
/// A question behind the active one, of a kind and with a title.
fn add(tour: &mut Tour, kind: &str, title: &str) {
    tour.click("tool-question");
    // Its title is chosen as a whole, so that what is typed takes its place.
    let untitled = format!("card {}", text(tour, "forms.builder.defaultQuestionTitle"));
    tour.wait(&untitled);
    tour.write(title);
    tour.wait(&format!("card {title}"));
    if kind != "multiple_choice" {
        tour.bring("kind");
        tour.click("kind");
        let entry = format!("kind {kind}");
        // They are more than the window has room for.
        tour.wait("kind paragraph");
        if !tour.sees(&entry) {
            tour.scroll("kind paragraph", 600.);
        }
        tour.click(&entry);
    }
    tour.bring("duplicate");
}
/// Tells the stand-in for a model what to answer about the form.
fn answers(mark: &str, all: &[Value]) -> bool {
    let Ok(model) = std::env::var("OWS_TOUR_MODEL") else {
        return false;
    };
    let all = all
        .iter()
        .map(|answer| json!({ "text": answer.to_string(), "promptIncludes": mark }));
    let script = json!({ "model": "gpt-4.1", "responses": all.collect::<Vec<_>>() });
    let address = Address::parse(&model).expect("OWS_TOUR_MODEL is an address");
    let stub = Api::with_cookie(&Client::default(), address.unencrypted(), "", "en-US");
    stub.post::<Value>("/stub/script", &script)
        .expect("the stand-in takes a script");
    true
}
fn proposed(kind: &str, title: &str, options: Value) -> Value {
    json!({
        "title": title, "type": kind, "sectionTitle": null, "description": null, "required": false,
        "options": options, "gridRows": null, "gridColumns": null, "scaleMin": null, "scaleMax": null,
        "scaleMinLabel": null, "scaleMaxLabel": null, "ratingMax": null, "ratingIcon": null,
        "currencyCode": null, "points": null, "correctAnswers": null,
    })
}
fn titles(form: &Value, section: usize) -> Vec<String> {
    let id = &form["sections"][section]["id"];
    let mut all: Vec<_> = form["questions"].as_array().unwrap().iter().collect();
    all.retain(|one| one["sectionId"] == *id);
    all.sort_by_key(|one| one["order"].as_i64());
    let title = |one: &&Value| one["title"].as_str().unwrap().to_owned();
    all.iter().map(title).collect()
}

struct Walk {
    words: Value,
    id: String,
    base: String,
}
impl Walk {
    fn word(&self, at: &str) -> String {
        let word = self.words.pointer(at).and_then(Value::as_str);
        word.unwrap_or_else(|| panic!("no words at {at}"))
            .to_owned()
    }

    /// The head of the form, and its first question with the tools of a text.
    fn head(&self, tour: &mut Tour, name: &str) {
        tour.wait("title");
        tour.shot("new");
        write(tour, "form-title", name);
        tour.wait("format-tools");
        write(tour, "form-text", &self.word("/about"));
        tour.keys("cmd-a");
        tour.click("bold");
        tour.shot("head");
        write(tour, "title", &self.word("/name"));
        tour.click("required");
        tour.wait("form-title");
        let name = name.to_owned();
        saved(tour, &self.id, "the head is saved", |form| {
            let first = &form["questions"][0];
            form["title"] == name.as_str()
                && form["descriptionFormat"].is_array() | form["theme"]["header"].is_object()
                && first["required"] == true
        });
    }

    /// Choices: written, pasted, taken from what the agent proposes, with an "Other".
    fn lunch(&self, tour: &mut Tour, has_model: bool) {
        let lunch = self.word("/lunch");
        add(tour, "multiple_choice", &lunch);
        for at in 0..3 {
            if at > 0 {
                tour.click("add-option");
            }
            let field = format!("option {}", at + 1);
            write(tour, &field, &self.word(&format!("/dishes/{at}")));
        }
        tour.click("add-other");
        tour.wait("remove-other");
        if has_model {
            tour.bring("suggest-options");
            tour.click("suggest-options");
            tour.wait("propose 2");
            tour.shot("choices-proposed");
            tour.click("propose 1");
            tour.wait_gone("propose 2");
            tour.click("propose 1");
            tour.wait_gone("proposed-options");
            tour.wait("option 5");
        }
        tour.shot("choices");
        saved(tour, &self.id, "the choices are saved", |form| {
            let lunch = form["questions"].as_array().unwrap().iter();
            let mut lunch = lunch.filter(|one| one["type"] == "multiple_choice");
            lunch.next().is_some_and(|one| {
                let count = one["options"].as_array().map_or(0, Vec::len);
                one["allowOther"] == true && count == if has_model { 5 } else { 3 }
            })
        });
    }

    /// A question of every other kind.
    fn kinds(&self, tour: &mut Tour) {
        let kinds = self.words["kinds"].as_object().unwrap().clone();
        for (kind, title) in &kinds {
            add(tour, kind, title.as_str().unwrap());
            match kind.as_str() {
                "checkboxes" => {
                    let lines = ["/pasted/0", "/pasted/1", "/pasted/2"].map(|at| self.word(at));
                    let lines = gpui::ClipboardItem::new_string(lines.join("\n"));
                    tour.update(|_, cx| cx.write_to_clipboard(lines));
                    tour.click("option 1");
                    tour.keys("cmd-a cmd-v");
                    tour.wait("option 3");
                }
                "linear_scale" => {
                    write(tour, "scale-max", "7");
                    write(tour, "low", &self.word("/walking/0"));
                    write(tour, "high", &self.word("/walking/1"));
                }
                "rating" => {
                    let heart = text(tour, "forms.builder.ratingIconHeart");
                    choose(tour, "rating-icon", &heart);
                }
                "multiple_choice_grid" => {
                    write(tour, "row 1", &self.word("/sessions/0"));
                    tour.click("add-row");
                    write(tour, "row 2", &self.word("/sessions/1"));
                    tour.click("add-column");
                    tour.wait("column 3");
                    tour.click("each-row");
                }
                "file_upload" => {
                    tour.click("specific");
                    tour.wait("files pdf");
                    tour.click("files pdf");
                    choose(tour, "most-files", "5");
                }
                "date" => {
                    tour.click("more");
                    tour.wait("question-menu");
                    tour.click("include-time");
                    tour.shot("menu");
                    tour.keys("escape");
                    tour.wait_gone("question-menu");
                }
                "number" => {
                    tour.click("more");
                    tour.click("show-rules");
                    tour.click("show-text");
                    tour.keys("escape");
                    tour.wait_gone("question-menu");
                    write(tour, "min", "0");
                    write(tour, "max", "4");
                }
                _ => {}
            }
            tour.bring("duplicate");
            tour.shot(&format!("kind-{kind}"));
        }
        let form = saved(tour, &self.id, "every kind is saved", |form| {
            let all = form["questions"].as_array().unwrap();
            all.len() == kinds.len() + 2
                && all.iter().any(|one| one["validation"]["max"] == 4)
                && all.iter().all(|one| one["title"] != "")
        });
        let of = |kind: &str| {
            let all = form["questions"].as_array().unwrap();
            let one = all.iter().find(|one| one["type"] == kind);
            one.unwrap_or_else(|| panic!("no {kind}")).clone()
        };
        for (kind, title) in &kinds {
            assert_eq!(of(kind)["title"], *title, "{kind}");
        }
        assert_eq!(of("checkboxes")["options"].as_array().unwrap().len(), 3);
        assert_eq!(of("linear_scale")["scaleMax"], 7);
        assert_eq!(of("rating")["ratingIcon"], "heart");
        assert_eq!(
            of("multiple_choice_grid")["gridColumns"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            of("multiple_choice_grid")["validation"]["requireOnePerRow"],
            true
        );
        assert_eq!(of("date")["includeTime"], true);
        assert_eq!(of("file_upload")["validation"]["maxFiles"], 5);
        let files = of("file_upload")["validation"]["allowedExtensions"].clone();
        assert!(files.as_array().unwrap().contains(&json!("pdf")), "{files}");
        assert_eq!(of("number")["validation"]["min"], 0);
        assert!(of("currency")["currencyCode"].is_string());
    }

    /// A second section with a text and a picture, and an answer that leads to it.
    fn section(&self, tour: &mut Tour) {
        tour.click("tool-section");
        tour.wait("section 2");
        tour.write(&self.word("/tour"));
        tour.click("tool-text");
        tour.wait("text");
        tour.write(&self.word("/other"));
        write(tour, "text", &self.word("/note"));
        tour.click("tool-image");
        tour.wait("media-url");
        tour.shot("picture-dialog");
        let picture = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/covers/event-registration.jpg"
        ));
        tour.answer([picture]);
        tour.click("upload");
        tour.wait("media-preview");
        write(tour, "media-alt", &self.word("/picture"));
        tour.shot("picture-chosen");
        tour.click("confirm");
        tour.wait_gone("media-url");
        tour.write(&self.word("/picture"));
        tour.wait(&format!("card {}", self.word("/picture")));
        tour.click("tool-question");
        tour.shot("section");
        saved(tour, &self.id, "the section is saved", |form| {
            let section = &form["sections"][1];
            let blocks = section["layoutBlocks"].as_array().map_or(0, Vec::len);
            blocks == 2 && form["questions"].as_array().unwrap().len() == 20
        });
    }
    /// "Go to section based on answer", and where a section leads.
    fn leads(&self, tour: &mut Tour) {
        let form = self.read(tour);
        let lunch = self.question(&form, "multiple_choice");
        self.stand(tour, &lunch);
        tour.bring("more");
        tour.click("more");
        tour.click("show-branches");
        tour.keys("escape");
        tour.wait_gone("question-menu");
        let target = tour.update(|_, cx| {
            let section = &[("section", self.word("/tour").into())];
            cx.text_with("forms.builder.actionGoTo", section)
                .to_string()
        });
        choose(tour, "leads 1", &target);
        tour.shot("leads");
        let submit = text(tour, "forms.builder.actionSubmit");
        tour.bring("section 1");
        let first = form["sections"][0]["id"].as_str().unwrap();
        choose(tour, &format!("after of {first}"), &submit);
        tour.shot("after-section");
        let to = form["sections"][1]["id"].clone();
        saved(tour, &self.id, "the ways are saved", |form| {
            let mut all = form["questions"].as_array().unwrap().iter();
            let lunch = all.find(|one| one["type"] == "multiple_choice").unwrap();
            let action = &lunch["options"][0]["branch"];
            action["sectionId"] == to && form["sections"][0]["nextAction"]["kind"] == "submit"
        });
        // One press is enough in a card that is not the active one.
        let first = self.at(&form, 0);
        tour.bring(&format!("required of {first}"));
        tour.click(&format!("required of {first}"));
        saved(tour, &self.id, "it is not required", |form| {
            form["questions"][0]["required"] == false
        });
        tour.click("required");
    }

    /// The order: dragged, with the keyboard, by the menu, into another section. Escape leaves it.
    fn order(&self, tour: &mut Tour) {
        let before = titles(&self.read(tour), 0);
        let form = self.read(tour);
        let (first, second) = (self.at(&form, 0), self.at(&form, 1));
        self.stand(tour, &second);
        tour.bring("grip");
        tour.take_up("grip");
        tour.carry_to(&format!("card {}", before[0]));
        tour.carry_by(0., -40.);
        tour.wait("drop-here");
        tour.shot("dragged");
        tour.keys("escape");
        tour.wait_gone("drop-here");
        tour.let_go();
        assert_eq!(
            titles(&self.read(tour), 0),
            before,
            "Escape leaves it where it was"
        );
        tour.take_up("grip");
        tour.carry_to(&format!("card {}", before[0]));
        tour.carry_by(0., -40.);
        tour.wait("drop-here");
        tour.let_go();
        tour.wait_gone("drop-here");
        let turned = before[1].clone();
        saved(tour, &self.id, "it stands first", |form| {
            titles(form, 0)[0] == turned
        });
        tour.bring("more");
        tour.click("more");
        tour.click("move-down");
        saved(tour, &self.id, "it is back", |form| {
            titles(form, 0) == before
        });
        let _ = first;
        // The last one goes on into the next section.
        let last = self.at(&form, before.len() - 1);
        self.stand(tour, &last);
        tour.bring("more");
        tour.click("more");
        tour.click("move-down");
        let last = before.last().unwrap().clone();
        saved(tour, &self.id, "it is in the next section", |form| {
            titles(form, 1)[0] == last
        });
        tour.bring("more");
        tour.click("more");
        tour.click("move-up");
        saved(tour, &self.id, "it is back in its section", |form| {
            titles(form, 0) == before
        });
    }

    /// A copy, and what is deleted and comes back.
    fn copies(&self, tour: &mut Tour) {
        let form = self.read(tour);
        let count = titles(&form, 0).len();
        self.stand(tour, &self.at(&form, 0));
        tour.bring("duplicate");
        tour.click("duplicate");
        saved(tour, &self.id, "the copy is there", |form| {
            titles(form, 0).len() == count + 1
        });
        tour.bring("delete");
        tour.click("delete");
        saved(tour, &self.id, "the copy is gone", |form| {
            titles(form, 0).len() == count
        });
        // The offer to take that back goes by itself. The next one is the only one then.
        tour.wait_gone("toast-action");
        let before = titles(&form, 0);
        self.stand(tour, &self.at(&form, 1));
        tour.bring("delete");
        tour.click("delete");
        tour.wait("toast-action");
        tour.shot("deleted");
        tour.click("toast-action");
        saved(tour, &self.id, "the question is back", |form| {
            titles(form, 0) == before
        });
    }

    /// Colors, letters and the picture over the form.
    fn theme(&self, tour: &mut Tour) {
        self.top(tour);
        tour.click("theme");
        tour.wait("theme-panel");
        tour.click("color #00897b");
        let formal = text(tour, "forms.builder.fontFormal");
        choose(tour, "font header", &formal);
        choose(tour, "size header", "32");
        tour.click("header-setting");
        tour.wait("art travel-signup");
        tour.shot("header-dialog");
        tour.click("art travel-signup");
        tour.shot("header-chosen");
        tour.click("confirm");
        tour.wait("change-header");
        tour.shot("theme");
        saved(tour, &self.id, "the theme is saved", |form| {
            let theme = &form["theme"];
            theme["accentColor"] == "#00897b"
                && theme["headerArtwork"] == "travel-signup"
                && theme["typography"]["header"]["font"] == "formal"
                && theme["typography"]["header"]["size"] == 32
        });
        // A picture of one's own, of which a part is seen.
        tour.click("change-header");
        let art = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tall.png");
        tour.wait("upload");
        // It slides to its place first.
        tour.pass(std::time::Duration::from_millis(400));
        tour.answer([std::path::PathBuf::from(art)]);
        tour.click("upload");
        tour.wait("down");
        tour.shot("header-own");
        tour.click("cancel");
        tour.wait_gone("down");
        tour.click("close-theme");
        tour.wait_gone("theme-panel");
        tour.shot("themed");
    }

    /// Questions that the agent proposes. One of them is left out.
    fn agent(&self, tour: &mut Tour) {
        let before = titles(&self.read(tour), 1).len();
        tour.bring("suggest-questions");
        tour.click("suggest-questions");
        tour.wait("take 2");
        tour.shot("proposed");
        tour.click("take 1");
        tour.click("insert-proposed");
        tour.wait_gone("assistant");
        let idea = self.word("/ideas/1");
        let form = saved(tour, &self.id, "what was proposed is there", |form| {
            titles(form, 1).len() == before + 1
        });
        assert!(titles(&form, 1).contains(&idea));
        tour.click("write-questions");
        tour.wait("goal");
        tour.write(&self.word("/goal"));
        tour.shot("agent");
        tour.keys("escape");
        tour.wait_gone("assistant");
    }

    /// What answers of a quiz give, which is turned on elsewhere while the form is open.
    fn quiz(&self, tour: &mut Tour) {
        let form = self.read(tour);
        let mut quiz = form["quizConfig"].clone();
        quiz["enabled"] = true.into();
        call(
            tour,
            "forms.form.update",
            json!({ "id": self.id, "quizConfig": quiz }),
        );
        // Somebody else made it a quiz: the open form follows.
        self.stand(tour, &self.question(&form, "multiple_choice"));
        tour.bring("points");
        write(tour, "points", "3");
        write(tour, "key", &self.word("/dishes/1"));
        write(tour, "praise", "+");
        tour.shot("quiz");
        let dish = self.word("/dishes/1");
        saved(tour, &self.id, "the key is saved", |form| {
            let mut all = form["questions"].as_array().unwrap().iter();
            let one = all.find(|one| one["type"] == "multiple_choice").unwrap();
            one["quiz"]["points"] == 3 && one["quiz"]["correctAnswers"] == json!([dish])
        });
    }

    /// In a narrow place, and with the keyboard alone.
    fn narrow(&self, tour: &mut Tour) {
        tour.resize(1070., 860.);
        tour.pass(std::time::Duration::from_millis(300));
        self.top(tour);
        tour.shot("narrow");
        let form = self.read(tour);
        self.stand(tour, &self.at(&form, 2));
        self.stand(tour, &self.question(&form, "multiple_choice"));
        tour.shot("narrow-question");
        tour.resize(SIZE.0, SIZE.1);
        tour.pass(std::time::Duration::from_millis(300));
        write(tour, "title", &self.word("/lunch"));
        tour.keys("cmd-s");
        self.top(tour);
        tour.wait("form-saved");
        tour.shot("saved");
    }

    /// Published from the form itself, for everyone here, and closed again.
    fn publish(&self, tour: &mut Tour) {
        tour.click("publish");
        tour.wait("audience");
        tour.shot("publish");
        tour.click("confirm");
        tour.wait_gone("audience");
        saved(tour, &self.id, "the form is published", |form| {
            form["status"] == "published"
        });
        tour.shot("published");
        tour.click("publish");
        tour.wait("close-form");
        // The form is read again before it can be closed.
        tour.pass(std::time::Duration::from_millis(600));
        tour.click("close-form");
        saved(tour, &self.id, "the form is closed", |form| {
            form["status"] == "closed"
        });
        tour.shot("closed");
        tour.click("share");
        tour.shot("share");
        tour.keys("escape");
    }

    /// Questions of this form in another one, and fields of its table in one that shares it.
    fn elsewhere(&self, tour: &mut Tour, name: &str) -> [String; 2] {
        let other = json!({ "title": format!("{name} 2"), "baseFileId": self.base });
        let other = call(tour, "forms.form.create", other);
        let id = other["id"].as_str().unwrap().to_owned();
        go(tour, &id);
        tour.wait("title");
        tour.click("tool-import");
        tour.wait("source-form");
        choose(tour, "source-form", name);
        tour.wait("import 2");
        tour.click("import 1");
        tour.click("import 2");
        tour.shot("import");
        tour.click("confirm");
        let first = self.word("/name");
        saved(tour, &id, "the questions are copied", |form| {
            let all = form["questions"].as_array().unwrap();
            all.iter().any(|one| one["title"] == first.as_str())
        });
        tour.bring("add-fields 1");
        tour.click("add-fields 1");
        tour.wait("every");
        tour.shot("fields");
        tour.click("every");
        tour.shot("fields-chosen");
        tour.click("confirm");
        let form = saved(tour, &id, "the fields are questions", |form| {
            let all = form["questions"].as_array().unwrap();
            all.iter().any(|one| one["linkedField"] == true)
        });
        tour.shot("linked");
        [id, form["baseFileId"].as_str().unwrap().to_owned()]
    }

    fn read(&self, tour: &mut Tour) -> Value {
        call(tour, "forms.form.get", json!({ "id": self.id }))["form"].clone()
    }
    fn question(&self, form: &Value, kind: &str) -> String {
        let mut all = form["questions"].as_array().unwrap().iter();
        let one = all.find(|one| one["type"] == kind).unwrap();
        one["id"].as_str().unwrap().to_owned()
    }
    /// The question that stands there in the first section.
    fn at(&self, form: &Value, place: usize) -> String {
        let title = &titles(form, 0)[place];
        let mut all = form["questions"].as_array().unwrap().iter();
        let one = all.find(|one| one["title"] == title.as_str()).unwrap();
        one["id"].as_str().unwrap().to_owned()
    }
    /// Makes a question the active one, by a press on what it is taken by.
    fn stand(&self, tour: &mut Tour, question: &str) {
        self.top(tour);
        let grip = format!("grip of {question}");
        for _ in 0..80 {
            if tour.sees(&grip) {
                tour.bring(&grip);
                tour.click(&grip);
                return tour.wait_gone(&grip);
            }
            if tour.sees("grip") && tour.sees("duplicate") {
                // It may be the active one already.
                let form = self.read(tour);
                let all = form["questions"].as_array().unwrap();
                if all
                    .iter()
                    .all(|one| !tour.sees(&format!("grip of {}", one["id"].as_str().unwrap())))
                {
                    return;
                }
            }
            tour.scroll("builder-cards", 300.);
            tour.pass(std::time::Duration::from_millis(60));
        }
    }
    fn top(&self, tour: &mut Tour) {
        for _ in 0..40 {
            if tour.sees("form-title") {
                return;
            }
            tour.scroll("builder-cards", -900.);
            tour.pass(std::time::Duration::from_millis(40));
        }
        tour.wait("form-title");
    }
}
fn away(tour: &mut Tour) {
    tour.update(|window, cx| ows_ui::open(Route::of(["forms"]), window, cx));
    tour.wait("view all");
    if tour.sees("leave-place") {
        tour.click("leave-place");
        tour.wait_gone("leave-place");
    }
}

fn walk(look: &str, language: Language) {
    let entries = vec![ows_forms::entry()];
    let Some(mut tour) = tour("builder", look, language, SIZE, entries) else {
        return;
    };
    let mut words: Value = serde_json::from_str(include_str!("builder.json")).unwrap();
    let words = words[match language {
        Language::English => "en",
        Language::Chinese => "zh-CN",
    }]
    .take();
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let name = format!("{} {}", words["form"].as_str().unwrap(), now.as_secs());
    let made = call(
        &mut tour,
        "forms.form.create",
        json!({ "title": "Builder" }),
    );
    let part = |at: &str| made[at].as_str().unwrap().to_owned();
    let walk = Walk {
        words,
        id: part("id"),
        base: part("baseFileId"),
    };
    let choices = json!({ "options": walk.words["choices"] });
    let ideas = [walk.word("/ideas/0"), walk.word("/ideas/1")];
    let ideas = ideas.map(|idea| proposed("paragraph", &idea, Value::Null));
    let has_model = answers(&name, &[choices]);
    go(&mut tour, &walk.id);
    walk.head(&mut tour, &name);
    walk.lunch(&mut tour, has_model);
    walk.kinds(&mut tour);
    walk.section(&mut tour);
    walk.leads(&mut tour);
    walk.order(&mut tour);
    walk.copies(&mut tour);
    // The stand-in is told right before: another walk may have told it something else meanwhile.
    if answers(&name, &[json!({ "questions": ideas })]) {
        walk.agent(&mut tour);
    }
    walk.theme(&mut tour);
    walk.quiz(&mut tour);
    walk.narrow(&mut tour);
    walk.publish(&mut tour);
    let [other, _] = walk.elsewhere(&mut tour, &name);
    away(&mut tour);
    for id in [&other, &walk.id] {
        call(&mut tour, "forms.form.delete", json!({ "id": id }));
    }
    call(&mut tour, "drive.file.trash", json!({ "id": walk.base }));
}

#[test]
#[ignore = "needs a workspace that runs: OWS_TOUR and OWS_TOUR_COOKIE"]
fn a_form_is_built_in_chinese() {
    walk("clear:light", Language::Chinese);
}
#[test]
#[ignore = "needs a workspace that runs: OWS_TOUR and OWS_TOUR_COOKIE"]
fn a_form_is_built_in_the_dark() {
    walk("google:dark", Language::English);
}
