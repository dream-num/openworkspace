//! How a run ends as a person sees it: steps that went well are one line, what could not be finished says what helps,
//! and the empty field proposes how to begin.

use crate::{
    looks,
    support::{answers, call, finds, stamp, start, tool, trash, until},
};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const SOON: Duration = Duration::from_millis(500);

/// A formula that counts itself, which the workspace does not save.
fn round(name: &str) -> Value {
    let input = json!({ "kind": "sheet", "name": name, "rows": [["=SUM(A1:A2)"]] });
    tool("office_document_create", input)
}
fn made(name: &str) -> Vec<Value> {
    let found = call("drive.file.lookup", json!({ "query": name }));
    let found = found["files"].as_array().cloned().unwrap_or_default();
    found
        .into_iter()
        .filter(|file| file["name"] == name)
        .collect()
}

fn finishes(look: &str, language: Language) {
    let Some(mut tour) = start("copilot-finishes", look, language) else {
        return;
    };
    let mark = stamp();
    let ask = |tour: &mut Tour, words: &str, told: Vec<Value>| {
        tour.click("new");
        tour.wait("welcome");
        answers(&mark, told);
        tour.click("field");
        tour.write(&format!("{words} {mark}"));
        tour.keys("enter");
    };
    tour.wait("new");
    // Three calls that went well are one line, with how long the answer took.
    let looks = |query: &str| tool("drive_file_lookup", json!({ "query": query }));
    let told = vec![
        finds("find a file by its name"),
        looks("line 4"),
        looks("roadmap"),
        tool("todos_list_list", json!({})),
        json!({ "text": "Two files name line 4, and one list has open to-dos." }),
    ];
    ask(&mut tour, "What is there about line 4?", told);
    tour.wait("steps");
    tour.wait("took");
    tour.pass(SOON);
    assert!(!tour.sees("step todos.list.list"));
    tour.shot("folded");
    tour.click("steps");
    tour.wait("step todos.list.list");
    tour.pass(SOON);
    tour.shot("opened");
    tour.click("steps");
    tour.wait_gone("step todos.list.list");

    // One file was saved and the other not: what to put right stands over the file. The question names both kinds, since
    // the workspace makes no other.
    let (table, sheet) = (format!("Orders {mark}"), format!("Totals {mark}"));
    let base = json!({ "kind": "base", "name": table });
    let told = vec![
        finds("create an office document"),
        tool("office_document_create", base),
        round(&sheet),
        json!({ "text": "Only the smart table was saved." }),
    ];
    ask(
        &mut tour,
        "Create a smart table of the orders and a spreadsheet of the totals",
        told,
    );
    tour.wait("recovery");
    tour.wait("copy-answer");
    tour.pass(SOON);
    tour.shot("partly");
    assert!(!tour.sees("check-original"), "nothing is unconfirmed");
    assert!(tour.sees("steps"));
    assert!(!tour.sees("step office.document.create"));
    // The model put it right by itself.
    let right = json!({ "kind": "sheet", "name": sheet, "rows": [[1, 2, "=SUM(A1:B1)"]] });
    let told = vec![
        finds("create an office document"),
        round(&sheet),
        tool("office_document_create", right),
        json!({ "text": "The totals are saved." }),
    ];
    ask(&mut tour, "Create the spreadsheet of the totals", told);
    tour.wait("steps");
    tour.wait("copy-answer");
    assert!(!tour.sees("recovery"));
    tour.pass(SOON);
    tour.shot("recovered");
    // Nobody knows whether this one was saved. Asking changes nothing.
    let told = vec![
        finds("create an image"),
        tool("media_image_create", json!({ "shape": "round" })),
        json!({ "text": "I could not draw it." }),
    ];
    ask(&mut tour, "Draw the line", told);
    tour.wait("check-original");
    tour.wait("copy-answer");
    tour.pass(SOON);
    tour.shot("unconfirmed");
    tour.click("check-original");
    tour.pass(SOON * 2);
    tour.shot("checked");
    // The model failed after a step had: the report is behind a line.
    let told = vec![
        finds("create an office document"),
        round(&sheet),
        json!({ "status": 400 }),
    ];
    ask(&mut tour, "Create the spreadsheet again", told);
    tour.wait("run-failed");
    tour.pass(SOON);
    tour.shot("broken");
    tour.click("run-details");
    tour.pass(SOON);
    tour.shot("details");
    for file in made(&table).iter().chain(&made(&sheet)) {
        trash(file["id"].as_str().unwrap());
    }
}

/// The field proposes how to begin, and names the files that can be made.
fn begins(look: &str, language: Language) {
    let Some(mut tour) = start("copilot-examples", look, language) else {
        return;
    };
    let mark = stamp();
    let example = |id: &str| {
        let words = language.text(&format!("copilot.composer.example.{id}"));
        words.to_string()
    };
    let asked = || {
        let sessions = call("copilot.session.list", json!({}));
        let kept = call("copilot.session.read", json!({ "id": sessions[0]["id"] }));
        kept["turns"][0]["run"]["prompt"]
            .as_str()
            .or(kept["turns"][0]["prompt"].as_str())
            .unwrap_or_default()
            .to_owned()
    };
    tour.wait("new");
    tour.click("new");
    tour.wait("welcome");
    tour.click("field");
    tour.pass(SOON);
    tour.shot("example");
    tour.keys("right");
    tour.pass(SOON);
    tour.shot("taken");
    answers(&mark, [json!({ "text": "Nothing overlaps." })]);
    tour.write(&format!(" {mark}"));
    // Behind other words the key goes to the right, and nothing else.
    tour.keys("right");
    tour.keys("enter");
    tour.wait("copy-answer");
    until("the example was asked", || {
        asked() == format!("{} {mark}", example("default"))
    });

    // An editor by its name. Alone it asks for nothing.
    tour.click("new");
    tour.wait("welcome");
    let name = language.text("copilot.fileKind.base");
    tour.click("field");
    tour.write("@");
    tour.wait(&format!("offer {name}"));
    tour.pass(SOON);
    tour.shot("offered");
    let letters: String = name.chars().take(3).collect();
    tour.write(&letters);
    tour.wait(&format!("offer {name}"));
    tour.click(&format!("offer {name}"));
    tour.pass(SOON);
    tour.shot("named");
    tour.keys("enter");
    tour.pass(SOON);
    assert!(tour.sees("welcome"), "nothing was asked yet");
    tour.keys("right");
    tour.pass(SOON);
    tour.shot("proposed");
    answers(&mark, [json!({ "text": "Which columns do you need?" })]);
    tour.write(&format!(" {mark}"));
    tour.keys("enter");
    tour.wait("copy-answer");
    until("the name is a word like the others", || {
        asked() == format!("{name} {} {mark}", example("base"))
    });

    // The same from the menu of the button, over the apps.
    tour.click("new");
    tour.wait("welcome");
    tour.click("add");
    tour.click("add-apps");
    tour.wait("make sheet");
    tour.pass(SOON);
    tour.shot("menu");
    tour.keys("down");
    tour.keys("down");
    tour.keys("enter");
    tour.wait_gone("make sheet");
    tour.pass(SOON);
    tour.shot("chosen");
    // With one named there is no second, and with an app the proposal is about that app.
    tour.click("add");
    tour.click("add-apps");
    tour.wait(&format!(
        "choose {}",
        language.text("copilot.source.calendar")
    ));
    assert!(!tour.sees("make sheet"));
    for _ in 0..2 {
        tour.keys("escape");
    }
    // What was written stays in a new conversation: it is taken out, and the name with it.
    tour.click("field");
    tour.keys("cmd-a");
    tour.keys("backspace");
    tour.click("add");
    tour.click("add-apps");
    tour.click(&format!(
        "choose {}",
        language.text("copilot.source.calendar")
    ));
    tour.keys("escape");
    tour.keys("escape");
    tour.pass(SOON);
    tour.shot("source");
}
looks! {
    ends: finishes;
    proposals: begins;
}
