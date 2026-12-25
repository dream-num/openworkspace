//! The to-dos' widget of the Workbench's desk, in every size, on a real workspace. See `apps/desktop/AGENTS.md`.

use jiff::{Timestamp, ToSpan, civil::Date};
use ows_shell::testing::desk;
use ows_ui::{Language, When, Workspace, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

const TASKS: &str = "todos.tasks";
const SIZES: [(&str, Size); 4] = [
    (TASKS, Size::Icon),
    (TASKS, Size::Small),
    (TASKS, Size::Medium),
    (TASKS, Size::Large),
];
const LOOKS: [(&str, &str, Language); 2] = [
    ("light", "clear:light", Language::English),
    ("dark", "clear:dark", Language::Chinese),
];

/// Every size on a desk of six columns, of four, and of the small square places.
#[test]
#[ignore = "needs a workspace that runs"]
fn every_size() {
    for (name, look, language) in LOOKS {
        for (width, columns) in [(1160., "wide"), (800., "four"), (366., "small")] {
            let title = format!("{name}-{columns}");
            let apps = vec![ows_todos::entry()];
            let Some(mut tour) = desk(&title, look, language, width, apps, &SIZES) else {
                return;
            };
            tour.wait("lane 1");
            tour.pass(Duration::from_millis(900));
            tour.shot("sizes");
        }
    }
}

/// One walk at a time: they share the to-dos of one person.
static ALONE: Mutex<()> = Mutex::new(());
thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

fn one(name: &str, size: Size) -> Option<Tour> {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.with_borrow_mut(|held| *held = Some(alone));
    let (apps, size) = (vec![ows_todos::entry()], [(TASKS, size)]);
    desk(name, "clear:light", Language::English, 1160., apps, &size)
}
fn named(what: &str) -> String {
    format!("{what} {}", Timestamp::now().as_millisecond())
}
fn call(tour: &mut Tour, id: &str, input: &Value) -> Value {
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    api.call_value(id, input).expect(id)
}
/// A to-do that is gone when the walk is over, however that ends.
struct Made {
    id: String,
    gone: Box<dyn Fn()>,
}
impl Drop for Made {
    fn drop(&mut self) {
        (self.gone)();
    }
}
fn made(tour: &mut Tour, id: String) -> Made {
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    let input = json!({ "item": id });
    let gone = move || {
        let gone = api.call_value("todos.item.delete", &input);
        let _ = gone.map_err(|error| eprintln!("the to-do is still there: {error:?}"));
    };
    Made {
        id,
        gone: Box::new(gone),
    }
}
fn make(tour: &mut Tour, title: &str, due: Date) -> Made {
    let input = json!({ "title": title, "due": due.to_string() });
    let new = call(tour, "todos.item.create", &input);
    made(tour, new["id"].as_str().expect("a to-do").to_owned())
}
fn today(tour: &mut Tour) -> Date {
    tour.update(|_, cx| cx.clock().now().date())
}
/// Waits until the workspace has a to-do as it is said to be.
fn becomes(tour: &mut Tour, item: &str, what: &str, is: impl Fn(&Value) -> bool) {
    let input = json!({ "item": item });
    for _ in 0..40 {
        if is(&call(tour, "todos.item.get", &input)) {
            return;
        }
        tour.pass(Duration::from_millis(150));
    }
    tour.picture("lost");
    panic!("{what} did not come");
}
/// What was added on the desk, once the workspace has it.
fn find(tour: &mut Tour, title: &str) -> Value {
    for _ in 0..40 {
        let list = call(tour, "todos.item.list", &json!({ "view": "open" }));
        let items = list["items"].as_array().cloned().unwrap_or_default();
        if let Some(item) = items.into_iter().find(|item| item["title"] == *title) {
            return item;
        }
        tour.pass(Duration::from_millis(150));
    }
    tour.picture("lost");
    panic!("{title} did not come");
}
fn undo(tour: &mut Tour) {
    tour.click("toast-action");
    tour.pass(Duration::from_millis(400));
}
/// Long ago, so that it is the first of all there are.
fn first() -> Date {
    Date::constant(2020, 1, 2)
}

#[test]
#[ignore = "needs a workspace that runs"]
fn one_thing_to_do() {
    let Some(mut tour) = one("small", Size::Small) else {
        return;
    };
    let title = named("Check the figures");
    let task = make(&mut tour, &title, first());
    let id = task.id.as_str();
    let check = format!("check {title}");
    tour.wait(&check);
    tour.pass(Duration::from_millis(500));
    tour.shot("late");
    tour.hover(&check);
    tour.pass(Duration::from_millis(200));
    tour.shot("hover");
    tour.click(&check);
    becomes(&mut tour, id, "done", |item| item["state"] == "done");
    tour.wait_gone(&check);
    tour.pass(Duration::from_millis(400));
    tour.shot("done");
    undo(&mut tour);
    becomes(&mut tour, id, "open again", |item| item["state"] == "open");
    tour.wait(&check);

    let tomorrow = today(&mut tour).saturating_add(1.day()).to_string();
    tour.click("tomorrow");
    becomes(&mut tour, id, "tomorrow", |item| {
        item["due"]["date"] == *tomorrow
    });
    undo(&mut tour);
    let was = first().to_string();
    becomes(&mut tour, id, "the old day", |item| {
        item["due"]["date"] == *was
    });
    tour.wait(&check);
    // Its name leads to the to-do itself.
    tour.click(&format!("task {title}"));
    tour.wait("detail");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_list_worked_through() {
    let Some(mut tour) = one("large", Size::Large) else {
        return;
    };
    let title = named("Check figures");
    let task = make(&mut tour, &title, first());
    let id = task.id.as_str();
    let check = format!("check {title}");
    tour.click(&check);
    becomes(&mut tour, id, "done", |item| item["state"] == "done");
    tour.pass(Duration::from_millis(400));
    tour.shot("ticked");
    undo(&mut tour);
    becomes(&mut tour, id, "open again", |item| item["state"] == "open");

    let when = format!("when {title}");
    let today = today(&mut tour);
    tour.click(&when);
    tour.wait("no-date");
    tour.pass(Duration::from_millis(300));
    tour.shot("menu");
    let tomorrow = today.saturating_add(1.day());
    tour.click(&format!("day {tomorrow}"));
    becomes(&mut tour, id, "tomorrow", |item| {
        item["due"]["date"] == *tomorrow.to_string()
    });
    undo(&mut tour);
    let was = first().to_string();
    becomes(&mut tour, id, "the old day", |item| {
        item["due"]["date"] == *was
    });
    tour.click(&when);
    tour.click("no-date");
    becomes(&mut tour, id, "no day", |item| item["due"].is_null());
    undo(&mut tour);
    becomes(&mut tour, id, "the old day", |item| {
        item["due"]["date"] == *was
    });

    tour.click(&when);
    tour.click("change-title");
    tour.pass(Duration::from_millis(400));
    tour.shot("title");
    let better = format!("{title} again");
    tour.keys("end");
    tour.write(" again");
    tour.keys("enter");
    becomes(&mut tour, id, "a better title", |item| {
        item["title"] == *better
    });
    tour.wait(&format!("task {better}"));
    undo(&mut tour);
    becomes(&mut tour, id, "the old title", |item| {
        item["title"] == *title
    });
    // Escape leaves the title as it is.
    tour.click(&when);
    tour.click("change-title");
    tour.pass(Duration::from_millis(400));
    tour.keys("escape");
    tour.wait(&check);

    // The line under the list stays open for the next one.
    let more = named("Water the plants");
    tour.click("write");
    tour.write(&more);
    tour.keys("enter");
    let new = find(&mut tour, &more);
    let _more = made(&mut tour, new["id"].as_str().expect("a to-do").to_owned());
    tour.pass(Duration::from_millis(500));
    tour.shot("more");
    assert!(tour.sees("write"));
}

#[test]
#[ignore = "needs a workspace that runs"]
fn something_new_in_its_span_of_time() {
    let Some(mut tour) = one("medium", Size::Medium) else {
        return;
    };
    tour.wait("lane 2");
    tour.pass(Duration::from_millis(400));
    tour.click("add 1");
    tour.pass(Duration::from_millis(300));
    tour.shot("adding");
    let title = named("Call the printer");
    tour.write(&title);
    tour.keys("enter");
    // It is due on the next Monday.
    let mut monday = today(&mut tour).saturating_add(1.day());
    while monday.weekday().to_monday_zero_offset() != 0 {
        monday = monday.saturating_add(1.day());
    }
    let new = find(&mut tour, &title);
    let _made = made(&mut tour, new["id"].as_str().expect("a to-do").to_owned());
    tour.pass(Duration::from_millis(500));
    tour.shot("added");
    assert_eq!(new["due"]["date"], *monday.to_string());
    assert!(!tour.sees("write"), "the line closes when it was taken");
    // What stands in a lane shows its date where the pointer is.
    let row = tour.first("task ").expect("a to-do");
    tour.hover(&row);
    tour.pass(Duration::from_millis(200));
    tour.shot("hover");
}
