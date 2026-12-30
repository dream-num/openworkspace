//! The assistant with a model that is no stand-in, where one is connected: `OWS_TOUR_REAL=1`. What it says is its own, so
//! the walk waits for an answer and somebody reads the pictures.

use crate::support::{call, stamp, start};
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

/// Until the answer is whole, however many tools it takes. What it asks to be allowed is allowed.
fn answered(tour: &mut Tour, step: &str) {
    for turn in 0..90 {
        tour.pass(Duration::from_secs(1));
        if tour.sees("allow") {
            tour.shot(&format!("{step}-asks"));
            tour.click("allow");
        } else if tour.sees("copy-answer") && !tour.sees("stop") {
            tour.pass(Duration::from_millis(600));
            return tour.shot(step);
        } else if turn == 3 {
            tour.shot(&format!("{step}-begun"));
        }
    }
    tour.shot(&format!("{step}-late"));
    panic!("{step}: no answer in a minute and a half");
}

fn talks(look: &str, language: Language, words: [&str; 3]) {
    if std::env::var_os("OWS_TOUR_REAL").is_none() {
        return;
    }
    let Some(mut tour) = start("copilot-real", look, language) else {
        return;
    };
    let mark = stamp();
    let notes = json!({ "title": format!("Order the moulds {mark}") });
    let task = call("todos.item.create", notes)["id"].clone();
    for (at, words) in words.into_iter().enumerate() {
        tour.wait("new");
        tour.click("new");
        tour.wait("welcome");
        tour.click("field");
        tour.write(&words.replace("{mark}", &mark));
        tour.keys("enter");
        answered(&mut tour, ["tasks", "drawn", "writes"][at]);
    }
    call("todos.item.delete", json!({ "item": task }));
}

#[test]
#[ignore = "needs a workspace with a model"]
fn light_in_chinese() {
    talks(
        "clear:light",
        Language::Chinese,
        [
            "我的待办里名字带 {mark} 的是哪一条？查一下再告诉我。",
            "用折线图画出一周的数据：周一 12、周二 18、周三 9、周四 21、周五 16，再用表格列出来，并给我两个下一步的选项。",
            "帮我新建一条待办：“核对 {mark} 的交货日期”，截止到明天。",
        ],
    );
}
#[test]
#[ignore = "needs a workspace with a model"]
fn dark_in_english() {
    talks(
        "slack.emerald:dark",
        Language::English,
        [
            "Which of my tasks has {mark} in its name? Look it up.",
            "Draw a week as a line chart: Monday 12, Tuesday 18, Wednesday 9, Thursday 21, Friday 16. Then the same as a table, and two choices for what to do next.",
            "Make a new task: \"Check the delivery date of {mark}\", due tomorrow.",
        ],
    );
}
