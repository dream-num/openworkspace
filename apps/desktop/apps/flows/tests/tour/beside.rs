//! The groups, the flows and the flow that is open beside each other, as wide as they are drawn; the runs and a run the
//! same way; and a flow in a window of its own, with all it takes along.

use crate::{Server, begin, fill, own_name, saved};
use ows_ui::{Language, Route, tour::Tour};
use serde_json::json;
use std::time::Duration;

fn settle(tour: &mut Tour) {
    tour.pass(Duration::from_millis(500));
}
fn left(tour: &mut Tour, name: &str) -> f32 {
    tour.wait(name).left().into()
}
/// Draws an edge to the right by so much.
fn draw(tour: &mut Tour, edge: &str, right: f32) {
    tour.take_up(edge);
    tour.carry_by(right, 0.);
    tour.let_go();
    settle(tour);
}
/// Opens a line of the list.
fn show(tour: &mut Tour, line: &str) {
    tour.wait(line);
    tour.click(line);
}

fn beside(look: &str, language: Language) {
    let Some(mut tour) = begin("flows-beside", look, language) else {
        return;
    };
    let server = Server::new();
    let (first, second) = (own_name("morning"), own_name("evening"));
    let steps = json!([
        { "note": { "set": { "note": 1 } } },
        { "again": { "set": { "note": 2 } } },
    ]);
    let ids = [&first, &second].map(|name| server.flow(name, json!({}), steps.clone()));
    let runs = [server.run(&ids[0]), server.run_again(&ids[0])];
    for run in &runs {
        server.ended(run);
    }
    tour.resize(1280., 800.);
    let (one, two) = (format!("flow {first}"), format!("flow {second}"));

    // One click opens a flow at the right of the list, and the next one in its place. The chart needs the room that the
    // groups had.
    tour.click("place mine");
    tour.bring(&one);
    settle(&mut tour);
    tour.click(&one);
    tour.wait("step note");
    tour.wait("checked");
    tour.wait_gone("place mine");
    settle(&mut tour);
    tour.shot("one");
    show(&mut tour, &two);
    tour.wait("step note");
    tour.wait("checked");

    // What was typed last is saved although the next one is opened at once, and can be undone when coming back.
    let evening = format!("{second} late");
    fill(&mut tour, "flow-name", &evening);
    tour.keys("enter");
    tour.click("step note");
    tour.wait("remove-step");
    tour.click("remove-step");
    tour.wait_gone("step note");
    show(&mut tour, &one);
    tour.wait("step note");
    // Asking the server stands still, and what is saved is so by the client.
    tour.pass(Duration::from_secs(2));
    let changed = json!({ "id": ids[1] });
    let changed = server.until("automation.flow.get", &changed, |flow| {
        flow["definition"]["do"]
            .as_array()
            .is_some_and(|all| all.len() == 1)
    });
    assert_eq!(changed["name"], evening.as_str());
    let two = format!("flow {evening}");
    show(&mut tour, &two);
    tour.wait_gone("step note");
    tour.click("undo");
    tour.wait("step note");
    saved(&mut tour);

    // The list is as wide as it is drawn, between a least and a most, and the panel as well.
    let at = left(&mut tour, "alone-grip");
    draw(&mut tour, "alone-grip", 900.);
    let most = left(&mut tour, "alone-grip");
    assert!(most > at + 40. && most < at + 260., "{at} {most}");
    tour.shot("widest");
    draw(&mut tour, "alone-grip", -900.);
    let least = left(&mut tour, "alone-grip");
    assert!(least < at, "{at} {least}");
    tour.shot("narrowest");
    tour.double_click("alone-grip");
    settle(&mut tour);
    assert!((left(&mut tour, "alone-grip") - at).abs() < 2.);
    let panel = left(&mut tour, "pane-grip");
    draw(&mut tour, "pane-grip", -90.);
    assert!(left(&mut tour, "pane-grip") < panel - 60.);
    tour.shot("panel");
    tour.double_click("pane-grip");
    settle(&mut tour);

    // The groups lie over the list where they have no room. The tabs of the list lead to the runs, while the flow stays.
    tour.click("toggle-groups");
    tour.wait("place mine");
    settle(&mut tour);
    tour.shot("groups");
    tour.click("place mine");
    tour.wait_gone("place mine");
    tour.click("tab activity");
    tour.wait("activity-flow");
    assert!(tour.sees("flow-name"));
    tour.wait(&format!("run {first}"));
    tour.click(&format!("run {first}"));
    tour.wait("open-flow");
    tour.wait("state done");
    settle(&mut tour);
    tour.shot("run");
    tour.click("open-flow");
    tour.wait("flow-name");
    tour.wait("search");
    settle(&mut tour);
    assert!(tour.sees(&one));

    // Much room has all three, and little room the chart over its panel.
    tour.resize(1560., 900.);
    tour.wait("place mine");
    settle(&mut tour);
    tour.shot("wide");
    tour.resize(960., 760.);
    tour.wait_gone("place mine");
    settle(&mut tour);
    tour.shot("small");
    draw(&mut tour, "alone-grip", 200.);
    tour.wait_gone("pane-grip");
    settle(&mut tour);
    tour.shot("smallest");
    tour.double_click("alone-grip");
    tour.resize(1280., 800.);
    settle(&mut tour);

    // A double click takes a flow out with what was just typed and what can be undone. The right side closes.
    tour.click("step again");
    tour.wait("remove-step");
    tour.click("remove-step");
    tour.wait_gone("step again");
    tour.double_click(&one);
    tour.wait_gone("alone-grip");
    // The list out of which the first of them was opened, that of the runs, has the page again.
    tour.wait("activity-flow");
    tour.turn_to(1);
    tour.wait("step note");
    assert!(!tour.sees("step again"));
    settle(&mut tour);
    tour.shot("window");
    tour.click("undo");
    tour.wait("step again");
    // What leads to it goes to its window, which saves before it closes.
    tour.turn_to(0);
    let route = Route::of(["flows", "f", &ids[0]]);
    tour.update(|window, cx| ows_ui::open(route, window, cx));
    settle(&mut tour);
    assert!(!tour.sees("alone-grip"));
    tour.turn_to(1);
    tour.keys("secondary-w");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
    let kept = server.call("automation.flow.get", json!({ "id": ids[0] }));
    let steps = kept["definition"]["do"].as_array().map(Vec::len);
    assert_eq!(steps, Some(2), "{kept}");

    // The way back leads to what was open before, and a flow that is thrown away closes by itself.
    tour.click("place mine");
    tour.bring(&two);
    tour.click(&two);
    tour.wait("checked");
    super::edit::throw_away(&mut tour);
    tour.wait_gone(&two);
    server.remove(&ids[0]);
}

walks!(beside);
