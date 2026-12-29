//! A flow made from nothing, changed in every way the chart and the panel have, and thrown away again.

use crate::{Server, begin, choose, fill, find, named, own_name, saved};
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

/// Begins a flow from nothing and names it.
pub fn make(tour: &mut Tour, what: &str) -> String {
    tour.wait("scratch");
    tour.click("scratch");
    let name = own_name(what);
    fill(tour, "flow-name", &name);
    tour.keys("enter");
    name
}
/// Puts a step in at a place of the chart, found by the words typed.
pub fn add(tour: &mut Tour, place: &str, words: &str, entry: &str) {
    let place = format!("place {place}");
    tour.bring(&place);
    tour.click(&place);
    tour.wait("search-steps");
    tour.write(if words.is_empty() { entry } else { words });
    let entry = format!("entry {entry}");
    tour.wait(&entry);
    tour.click(&entry);
    tour.wait_gone("add-step");
}
pub fn throw_away(tour: &mut Tour) {
    tour.click("more");
    tour.wait("trash");
    tour.click("trash");
    tour.wait_gone("leave-place");
}

fn edit(look: &str, language: Language) {
    let Some(mut tour) = begin("flows-edit", look, language) else {
        return;
    };
    let server = Server::new();
    let name = make(&mut tour, "editing");
    tour.shot("empty");
    tour.click("place /do#0");
    tour.wait("search-steps");
    tour.shot("library");
    tour.keys("escape");
    tour.wait_gone("add-step");
    // A value the flow asks for, for the steps to read.
    tour.wait("add-value");
    tour.click("add-value");
    fill(&mut tour, "value 0", "amount");
    tour.wait("kind 0");
    choose(&mut tour, "kind 0", &language.text("flows.type.number"));
    tour.shot("values");
    add(&mut tour, "/do#0", "todos.item.create", "todos.item.create");
    tour.pass(Duration::from_millis(900));
    tour.shot("step");
    let title = tour
        .names()
        .into_iter()
        .find(|name| name.ends_with("/with/title"));
    let title = title.expect("a title");
    fill(&mut tour, &title, "Check the sum of ");
    tour.click(&format!("variable {title}"));
    tour.pass(Duration::from_millis(500));
    tour.shot("variables");
    tour.write("amount");
    tour.keys("enter");
    saved(&mut tour);
    tour.shot("filled");
    // A choice, with a condition on the value and a step on its first path.
    add(&mut tour, "/do#1", "", "checkIf");
    tour.pass(Duration::from_millis(500));
    tour.shot("choice");
    let left = named(&tour, "variable left ");
    find(&mut tour, &left, "amount", "$workflow.input.amount");
    let operator = named(&tour, "operator ");
    choose(&mut tour, &operator, &language.text("flows.operator.more"));
    let right = named(&tour, "right ");
    fill(&mut tour, &right, "100");
    let rule = named(&tour, "add-rule ");
    tour.click(&rule);
    tour.pass(Duration::from_millis(300));
    tour.shot("condition");
    let names = tour.names();
    let drop = names.iter().rfind(|name| name.starts_with("drop "));
    let drop = drop.expect("a second rule").clone();
    tour.click(&drop);
    saved(&mut tour);
    tour.shot("branches");
    // Order, another place, and what is undone.
    add(&mut tour, "/do#2", "todos.item.create", "todos.item.create");
    tour.wait("step itemCreate2");
    tour.click("move-up");
    saved(&mut tour);
    tour.shot("moved");
    let order = || {
        let steps = server.definition(&name).2["do"].clone();
        let steps = steps.as_array().into_iter().flatten();
        let names = steps.filter_map(|step| step.as_object()?.keys().next().cloned());
        names.collect::<Vec<_>>()
    };
    assert_eq!(order(), ["itemCreate", "itemCreate2", "checkIf"]);
    tour.click("move-to");
    tour.wait("to /do#0");
    tour.pass(Duration::from_millis(400));
    tour.shot("move-to");
    tour.click("to /do#0");
    tour.wait_gone("to /do#0");
    saved(&mut tour);
    assert_eq!(order(), ["itemCreate2", "itemCreate", "checkIf"]);
    tour.click("remove-step");
    tour.wait_gone("step itemCreate2");
    tour.click("undo");
    tour.bring("step itemCreate2");
    tour.click("redo");
    tour.wait_gone("step itemCreate2");
    saved(&mut tour);
    let (id, revision, definition) = server.definition(&name);
    let choice = definition["do"][1].to_string();
    assert!(choice.contains("$workflow.input.amount > 100"), "{choice}");
    let checked = server.call(
        "automation.flow.verify",
        json!({ "id": id, "revision": revision }),
    );
    assert_eq!(checked["findings"], json!([]), "{checked}");
    // What the flow keeps of itself.
    tour.click("more");
    tour.wait("versions");
    tour.shot("more");
    tour.click("versions");
    tour.pass(Duration::from_millis(700));
    tour.shot("versions");
    tour.click("more");
    tour.wait("export");
    tour.click("export");
    tour.wait("json");
    tour.pass(Duration::from_millis(500));
    tour.shot("export");
    let place = std::env::temp_dir().join(format!("{name}.yaml"));
    tour.answer([place.clone()]);
    tour.wait("document");
    tour.click("save-document");
    tour.wait_gone("save-document");
    let kept = std::fs::read_to_string(&place).expect("the document is saved");
    assert!(kept.contains("amount"), "{kept}");
    let _ = std::fs::remove_file(&place);
    tour.click("zoom-out");
    tour.click("zoom-out");
    tour.shot("zoomed");
    tour.click("fit");
    throw_away(&mut tour);
    // To the trash at once, as on the page: the message that says so takes it back.
    tour.wait("toast");
    tour.shot("trashed");
    let is_there = |there: bool| {
        let all = json!({ "format": "document" });
        server.until("automation.flow.list", &all, |flows| {
            let mut flows = flows.as_array().into_iter().flatten();
            flows.any(|flow| flow["id"] == *id) == there
        });
    };
    is_there(false);
    tour.click("toast-action");
    tour.bring(&format!("flow {name}"));
    is_there(true);
    tour.shot("back");
    server.remove(&id);
}

walks!(edit);
