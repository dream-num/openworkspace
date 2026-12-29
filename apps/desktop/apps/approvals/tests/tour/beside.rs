//! The groups, the requests and the request that is open beside each other, as wide as they are drawn; a file that
//! waits for a decision the same way; and a request in a window of its own.

use crate::common::*;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ows_ui::{
    Named, Page, Route, Workspace,
    apart::{self, Alone, Kind},
    page,
    tour::Tour,
};
use serde_json::json;

/// Stands for the page of a file, which is another app's.
struct Paper;
impl Paper {
    fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}
impl Page for Paper {
    fn go(&mut self, _: &Route, _: &mut Window, _: &mut Context<Self>) {}
}
impl Render for Paper {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let file = div().size_full().named("a file");
        div().relative().size_full().child(file)
    }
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
/// The titles, the ids and the links of a kind of thing in one of the lists.
pub fn listed(tour: &mut Tour, view: &str, kind: &str) -> Vec<(String, String)> {
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    let all = api.call_value("approvals.hub.list", &json!({ "view": view, "limit": 50 }));
    let all = all.expect("the list")["items"].clone();
    let all = all.as_array().expect("its lines").iter();
    let all = all.filter(|item| item["kind"] == kind);
    let word = |item: &serde_json::Value, name: &str| item[name].as_str().unwrap().to_owned();
    all.map(|item| (word(item, "title"), word(item, "id")))
        .collect()
}
fn show(tour: &mut Tour, title: &str) {
    tour.wait(&format!("request {title}"));
    tour.click(&format!("request {title}"));
    tour.wait(&format!("open {title}"));
    settle(tour);
}

/// Walked where several requests wait for the person. It decides none of them.
#[test]
#[ignore = "needs a workspace that runs"]
fn stands_beside_the_requests() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-beside", look, language) else {
            return;
        };
        beside(&mut tour);
    }
}
fn beside(tour: &mut Tour) {
    tour.resize(1280., 800.);
    let waits = listed(tour, "awaiting_me", "template");
    let [(one, id), (two, _), ..] = waits.as_slice() else {
        panic!("too few wait: {waits:?}");
    };
    // One click opens a request at the right of the list, and the next one in its place.
    settle(tour);
    tour.shot("all");
    show(tour, one);
    assert!(tour.sees("sent") && tour.sees("toggle-groups") && tour.sees("leave-place"));
    tour.shot("one");
    show(tour, two);
    assert!(!tour.sees(&format!("open {one}")));
    // The arrows go on from it.
    tour.keys("up");
    tour.wait(&format!("open {one}"));
    settle(tour);

    // The list is as wide as it is drawn, between a least and a most.
    let at = left(tour, "alone-grip");
    draw(tour, "alone-grip", 900.);
    let most = left(tour, "alone-grip");
    assert!(most > at + 40. && most < at + 260., "{at} {most}");
    tour.shot("widest");
    draw(tour, "alone-grip", -900.);
    let least = left(tour, "alone-grip");
    assert!(least < at, "{at} {least}");
    tour.shot("narrowest");
    tour.double_click("alone-grip");
    settle(tour);
    assert!((left(tour, "alone-grip") - at).abs() < 2.);

    // The groups can be put away, and one that is chosen shows its list while the request stays.
    tour.click("toggle-groups");
    tour.wait_gone("sent");
    settle(tour);
    tour.shot("away");
    tour.click("toggle-groups");
    tour.wait("sent");
    tour.click("sent");
    settle(tour);
    assert!(tour.sees(&format!("open {one}")));
    tour.shot("sent");
    // It narrows down here as in the whole list.
    tour.click("filters");
    tour.wait("filter-person");
    settle(tour);
    tour.shot("filters");
    tour.click("filters");
    tour.wait_gone("filter-person");

    // Little room has the groups over the list, and the request in one column.
    tour.click("awaiting_me");
    tour.wait(&format!("request {one}"));
    tour.resize(960., 760.);
    tour.wait_gone("sent");
    settle(tour);
    tour.shot("small");
    tour.click("toggle-groups");
    tour.wait("sent");
    settle(tour);
    tour.shot("groups");
    tour.click("all");
    tour.wait_gone("sent");
    settle(tour);
    tour.shot("every");
    tour.resize(1280., 800.);

    // A file that waits for a decision, or has got it, is a line as well, which stays lit beside the file.
    if let Some((file, _)) = listed(tour, "all", "file").first() {
        apart::alone(Alone {
            under: &ows_ui::review::UNDER,
            module: "drive",
            kind: Kind::FILE,
            page: page!(Paper),
        });
        press(tour, "requests", &format!("request {file}"));
        tour.wait("a file");
        settle(tour);
        tour.shot("file");
        assert!(tour.sees("alone-grip") && tour.sees(&format!("request {file}")));
    }
    tour.click("awaiting_me");
    show(tour, two);

    // A double click takes a request out, and the right side closes.
    tour.double_click(&format!("request {one}"));
    tour.wait_gone("alone-grip");
    tour.wait("begin-request");
    tour.turn_to(1);
    tour.wait(&format!("open {one}"));
    settle(tour);
    tour.shot("window");
    tour.turn_to(0);
    let to = Route::of(["approvals", id]);
    go(tour, to.clone());
    settle(tour);
    assert!(!tour.sees("alone-grip"), "it is in its window");
    tour.turn_to(1);
    tour.keys("secondary-w");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));

    // What leads to it from elsewhere has the list at the left as well, and closing it leaves the list alone.
    go(tour, to);
    tour.wait(&format!("open {one}"));
    tour.wait(&format!("request {one}"));
    tour.click("leave-place");
    tour.wait_gone("alone-grip");
    tour.wait("begin-request");
    // A new request stands over them, and leaving it is back at the one that was open.
    show(tour, one);
    tour.click("new-request");
    tour.wait("find-template");
    settle(tour);
    tour.shot("new");
    tour.keys("escape");
    tour.wait_gone("find-template");
    assert!(tour.sees("alone-grip") && tour.sees(&format!("open {one}")));
}
