//! What a model does with the file that is open in an editor, from the assistant's panel: shown first, and put into the
//! file when the person says so.

use crate::{
    looks,
    seen::files,
    support::{call, fill, go, script, stamp, start_with, trash, until},
};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const SOON: Duration = Duration::from_millis(700);

/// What the model answers next.
fn answers(words: Value) {
    script(json!([{ "text": words.to_string() }]));
}

/// Opens a form for a file from the assistant's page, where the file was open before.
fn open(tour: &mut Tour, file: &str, part: &str) {
    go(tour, &format!("file/{file}"));
    tour.wait("a file");
    go(tour, "copilot?new=1");
    tour.click(&format!("suggest {part}"));
    tour.wait("title");
    tour.pass(SOON);
}

fn sheets(look: &str, language: Language) {
    let Some(mut tour) = start_with("copilot-sheets", look, language, vec![files()]) else {
        return;
    };
    let input = json!({ "kind": "sheet", "name": format!("Costs of line 4 {}", stamp()) });
    let made = call("office.document.create", input);
    let id = made["id"].as_str().expect("a sheet").to_owned();
    let read = |range: &str| {
        call("office.sheet.read", json!({ "id": id, "range": range }))["values"].clone()
    };

    go(&mut tour, &format!("file/{id}"));
    tour.wait("a file");
    go(&mut tour, "copilot?new=1");
    tour.wait("suggest canvas");
    tour.pass(SOON);
    tour.shot("offered");

    // A table out of words.
    tour.click("suggest table");
    tour.wait("ask-table");
    fill(
        &mut tour,
        "about",
        "What line 4 cost in December, with a total",
    );
    answers(json!({
        "title": "Costs of line 4 in December", "sheetName": "Sheet1",
        "summary": "Material, repair and hours, with a **total**.",
        "headers": ["Item", "Cost", "Who pays"],
        "rows": [["Hinges", 600, "Assembly"], ["Thermostat", 450, "Moulding"], ["Total", "=SUM(B2:B3)", null]],
    }));
    tour.click("ask-table");
    tour.wait("made");
    tour.pass(SOON);
    tour.shot("table");
    assert!(
        !read("A1:A2").to_string().contains("Hinges"),
        "nothing goes in by itself"
    );
    tour.click("put-table");
    tour.wait("became");
    tour.pass(SOON);
    tour.shot("table-in");
    assert_eq!(
        read("A2:B4"),
        json!([["Hinges", 600], ["Thermostat", 450], ["Total", 1050]])
    );

    // A change of what is there.
    open(&mut tour, &id, "revise");
    fill(&mut tour, "range", "A1:C4");
    fill(&mut tour, "about", "Add a column with ten percent on top");
    answers(json!({
        "summary": "A column with ten percent on top.",
        "edits": [{ "cell": "D1", "rows": [["With reserve"], ["=B2*1.1"], ["=B3*1.1"], ["=SUM(D2:D3)"]] }],
    }));
    tour.click("ask-change");
    tour.wait("made");
    tour.pass(SOON);
    tour.shot("change");
    tour.click("put-change");
    tour.wait("became");
    assert_eq!(read("D1:D1"), json!([["With reserve"]]));

    // Cells that a model fills.
    open(&mut tour, &id, "cells");
    fill(&mut tour, "into", "E2:E3");
    fill(&mut tour, "about", "Is this cost expected?");
    fill(&mut tour, "context", "A2:B3");
    answers(
        json!({ "results": [{ "cell": "E2", "value": "No" }, { "cell": "E3", "value": "Yes" }] }),
    );
    tour.click("put-cells");
    tour.wait("became");
    tour.pass(SOON);
    tour.shot("cells");
    assert_eq!(read("E2:E3"), json!([["No"], ["Yes"]]));

    // A whole sheet, which is changed before it goes in.
    open(&mut tour, &id, "canvas");
    fill(
        &mut tour,
        "about",
        "An overview of the costs for the weekly meeting",
    );
    answers(json!({
        "title": "Line 4 in December", "sheetName": "Overview", "summary": "Costs by month",
        "kpis": [{ "label": "Total", "formula": "=SUM(B9:B10)" }, { "label": "Orders late", "value": "2" }],
        "tables": [{ "title": "Months", "headers": ["Month", "Cost"], "rows": [["November", 800], ["December", 1050]] }],
        "accentColor": "#1A73E8",
    }));
    tour.click("make-canvas");
    tour.wait("made");
    tour.pass(SOON);
    tour.shot("canvas");
    fill(&mut tour, "cell 0 0 1", "900");
    tour.click("put-canvas");
    tour.wait("became");
    tour.pass(SOON);
    tour.shot("canvas-in");
    let all = call(
        "office.sheet.read",
        json!({ "id": id, "sheet": "Overview" }),
    )
    .to_string();
    assert!(all.contains("900") && !all.contains("800"), "{all}");

    // What goes wrong is said in the form.
    open(&mut tour, &id, "table");
    fill(&mut tour, "about", "Anything");
    script(json!([{ "status": 500 }, { "status": 500 }, { "status": 500 }]));
    tour.click("ask-table");
    tour.wait("problem");
    tour.pass(SOON);
    tour.shot("failed");
    trash(&id);
}

fn documents(look: &str, language: Language) {
    let Some(mut tour) = start_with("copilot-documents", look, language, vec![files()]) else {
        return;
    };
    let text = "The hinge of line 4 brake twice in December. We changes the thermostat on Monday and measure for a \
        week. If the hinge holds, order 1042 leaves on Friday.";
    let name = format!(
        "Hinge review and maintenance schedule for the December shift {}",
        stamp()
    );
    let made = call(
        "office.document.create",
        json!({ "kind": "doc", "name": name, "text": text }),
    );
    let id = made["id"].as_str().expect("a document").to_owned();
    let read = || call("office.doc.read", json!({ "id": id })).to_string();

    go(&mut tour, &format!("file/{id}"));
    tour.wait("a file");
    go(&mut tour, "copilot?new=1");
    tour.wait("suggest listen");
    tour.pass(SOON);
    tour.shot("offered");

    // Corrections, one of which is left out.
    tour.click("suggest proofread");
    tour.wait("ask-check");
    answers(json!({ "suggestions": [
        { "category": "grammar", "original": "brake twice", "replacement": "broke twice", "explanation": "The past of \u{201c}break\u{201d}." },
        { "category": "grammar", "original": "We changes", "replacement": "We change", "explanation": "Plural." },
    ] }));
    tour.click("ask-check");
    tour.wait("correct We changes");
    tour.click("correct We changes");
    tour.pass(SOON);
    tour.shot("corrections");
    tour.click("put-corrections");
    tour.wait("became");
    assert!(read().contains("broke twice") && read().contains("We changes"));

    // A shorter version, put into the document.
    open(&mut tour, &id, "condense");
    answers(json!({ "blocks": [
        { "kind": "heading", "level": 2, "text": "In short" },
        { "kind": "paragraph", "text": "The mould was too warm. Order 1042 leaves on Friday if the hinge holds." },
    ] }));
    tour.click("ask-short");
    tour.wait("made");
    tour.pass(SOON);
    tour.shot("condensed");
    tour.click("insert");
    tour.wait("became");
    assert!(read().contains("In short"));

    // A document out of words, in the place of what is there.
    open(&mut tour, &id, "draft");
    fill(
        &mut tour,
        "about",
        "A note to the shift about the new thermostat",
    );
    fill(&mut tour, "style", "Plain, no more than a page");
    tour.pass(SOON);
    tour.shot("asked");
    answers(json!({ "blocks": [
        { "kind": "heading", "level": 1, "text": "The new thermostat" },
        { "kind": "paragraph", "text": "It is changed on Monday at six. Line 4 stands for two hours." },
        { "kind": "heading", "level": 2, "text": "What to watch" },
        { "kind": "paragraph", "text": "Write down the temperature of the mould every hour." },
    ] }));
    tour.click("ask-draft");
    tour.wait("made");
    tour.pass(SOON);
    tour.shot("draft");
    tour.click("replace");
    tour.wait("became");
    tour.pass(SOON);
    tour.shot("replaced");
    let now = read();
    assert!(
        now.contains("What to watch") && !now.contains("In short"),
        "{now}"
    );

    // A picture.
    open(&mut tour, &id, "image");
    fill(
        &mut tour,
        "about",
        "A thermostat on a mould, as a flat drawing",
    );
    tour.click("ask-picture");
    tour.wait("put-picture");
    tour.pass(SOON);
    tour.bring("put-picture");
    tour.pass(SOON);
    tour.shot("picture");
    tour.click("put-picture");
    tour.wait("became");

    // The document read aloud.
    open(&mut tour, &id, "listen");
    tour.click("speak");
    let card = tour.wait("spoken");
    tour.pass(SOON);
    tour.shot("spoken");
    let spoken = call("office.doc.spoken.get", json!({ "id": id }));
    let name = spoken["spoken"]["file"]["name"].as_str().unwrap();
    let link = tour.wait(&format!("open {name}"));
    assert!(
        link.left() > card.left() && link.right() < card.right(),
        "{link:?} in {card:?}"
    );
    let audio = spoken["spoken"]["file"]["id"]
        .as_str()
        .expect("a recording")
        .to_owned();
    trash(&audio);
    trash(&id);
}

fn presentations(look: &str, language: Language) {
    let Some(mut tour) = start_with("copilot-slides", look, language, vec![files()]) else {
        return;
    };
    let name = format!("Line 4 for the board {}", stamp());
    let made = call(
        "office.document.create",
        json!({ "kind": "slide", "name": name }),
    );
    let id = made["id"].as_str().expect("a presentation").to_owned();
    let read = || call("office.slide.read", json!({ "id": id }));

    go(&mut tour, &format!("file/{id}"));
    tour.wait("a file");
    go(&mut tour, "copilot?new=1");
    tour.wait("suggest narrate");
    tour.pass(SOON);
    tour.shot("offered");

    // A plan, changed and approved.
    tour.click("suggest deck");
    tour.wait("ask-plan");
    fill(&mut tour, "about", "Three slides on line 4 for the board");
    answers(json!({ "title": "Line 4", "slides": [
        { "title": "What happened", "points": ["Two stops", "One late order"] },
        { "title": "Why", "points": ["The mould was too warm"] },
        { "title": "What we do", "points": ["A new thermostat on Monday"] },
    ] }));
    tour.click("ask-plan");
    tour.wait("step 2");
    tour.click("step-off 1");
    tour.wait_gone("step 2");
    tour.click("step-down 0");
    tour.pass(SOON);
    tour.shot("plan");
    let many = || read()["slides"].as_array().map_or(0, Vec::len);
    answers(json!({ "slides": [
        { "body": ["A new thermostat on Monday"], "notes": "We change it at six." },
        { "body": ["Two stops", "One late order"], "notes": "Both in December." },
    ] }));
    tour.click("approve-plan");
    tour.wait("became");
    tour.pass(SOON);
    tour.shot("made");
    // They take the place of the blank slide that a new presentation has.
    assert_eq!(many(), 2);
    let first = read()["slides"][0].to_string();
    assert!(
        first.contains("What we do"),
        "in the order the person gave them: {first}"
    );

    // One slide more, after the one that is chosen.
    open(&mut tour, &id, "slide");
    tour.wait("which-slide");
    fill(&mut tour, "about", "The costs so far");
    answers(
        json!({ "layout": "title_and_body", "title": "Costs", "body": ["Hinges 600", "Thermostat 450"], "notes": "Within the budget." }),
    );
    tour.click("ask-slide");
    tour.wait("made");
    tour.pass(SOON);
    tour.shot("slide");
    tour.click("insert");
    tour.wait("became");
    assert_eq!(many(), 3);

    // What is said to each slide.
    open(&mut tour, &id, "narrate");
    tour.click("narrate");
    tour.wait("told 1");
    tour.pass(SOON);
    tour.shot("told");

    // A picture on a slide.
    open(&mut tour, &id, "illustrate");
    tour.wait("which-slide");
    fill(&mut tour, "about", "A mould with a thermostat");
    tour.click("ask-picture");
    tour.wait("put-picture");
    tour.bring("put-picture");
    tour.pass(SOON);
    tour.shot("picture");
    tour.click("put-picture");
    tour.wait("became");
    until("the picture is on a slide", || {
        read().to_string().contains("\"image\"")
    });
    trash(&id);
}

looks! {
    office_sheets: sheets;
    office_documents: documents;
    office_slides: presentations;
}
