//! The desk: everything a person does with its widgets, its templates and what it stands on. The widgets of the other
//! apps are not here, as an app names no other. In their places stand some that say what they are.

use super::*;
use gpui::{Context, IntoElement, ParentElement, Render, Window};
use ows_api::workbench::{
    DeskGet, DeskGetInput, DeskGetOutput, DeskRestore, DeskRestoreInput, DeskUpdate,
};
use ows_ui::{
    Words,
    desk::{Act, Frame, Tile, Widget, act, body, does, offer, text, title},
    tile,
};

/// In the place of another app's.
struct Stand(Frame);
impl Tile for Stand {
    fn new(frame: Frame, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self(frame)
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, _: &mut Context<Self>) {
        self.0 = frame;
    }
}
impl Render for Stand {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tints = self.0.tints(cx);
        let words = format!("{} \u{d7} {}", self.0.width.round(), self.0.height.round());
        body(&self.0, &tints, false)
            .child(title(cx.text("workbench.title"), 1, &self.0))
            .child(text(words, 1, &tints))
            .child(does(&self.0).child(act("stand-in", "Press", Act::Tonal, &self.0, &tints)))
    }
}
/// In the place of one that has nothing to show now.
struct Nothing;
impl Tile for Nothing {
    fn new(_: Frame, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
    fn frame(&mut self, _: Frame, _: &mut Window, _: &mut Context<Self>) {}
    fn is_empty(&self) -> bool {
        true
    }
}
impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
    }
}
const PROGRESS: &str = "projects.progress";
const OTHERS: [(&str, &str, u32); 5] = [
    ("notifications.decisions", "notifications", 0xc26401ff),
    ("calendar.agenda", "calendar", 0x4285f4ff),
    ("todos.tasks", "tasks", 0x2684fcff),
    ("chat.messages", "chat", 0x0c9f6eff),
    ("drive.recent", "drive", 0x1967d2ff),
];

const RHYTHM: &str = "workbench.rhythm";
const DECISIONS: &str = "notifications.decisions";
const AGENDA: &str = "calendar.agenda";
const TASKS: &str = "todos.tasks";
const CHAT: &str = "chat.messages";
const FILES: &str = "drive.recent";

fn desk(tour: &mut Tour) -> DeskGetOutput {
    ask::<DeskGet>(tour, &DeskGetInput {})
}
fn widgets(tour: &mut Tour) -> Vec<(String, String)> {
    let kept = desk(tour).widgets;
    kept.into_iter().map(|one| (one.widget, one.size)).collect()
}
/// Waits until the workspace keeps what was done.
fn kept(tour: &mut Tour, what: &str, done: impl Fn(&DeskGetOutput) -> bool) {
    for _ in 0..60 {
        if done(&desk(tour)) {
            return;
        }
        tour.pass(Duration::from_millis(100));
    }
    panic!("not kept: {what}: {:?}", desk(tour).widgets);
}
fn order(widgets: &DeskGetOutput) -> Vec<&str> {
    let shown = widgets.widgets.iter().map(|one| one.widget.as_str());
    shown.collect()
}
fn put(tour: &mut Tour, widgets: &[(&str, &str)]) {
    let input = serde_json::json!({
        "widgets": widgets.iter().map(|(widget, size)| serde_json::json!({ "widget": widget, "size": size })).collect::<Vec<_>>(),
        "expectedVersion": desk(tour).version, "backdrop": "calm", "glass": true,
    });
    let input = serde_json::from_value(input).expect("a desk");
    ask::<DeskUpdate>(tour, &input);
}
fn start(tour: &mut Tour) {
    put(
        tour,
        &[
            (DECISIONS, "small"),
            (AGENDA, "medium"),
            (TASKS, "large"),
            (RHYTHM, "small"),
            (CHAT, "small"),
        ],
    );
    tour.wait(RHYTHM);
    tour.wait(CHAT);
    // Every card is where it belongs.
    tour.pass(Duration::from_millis(500));
}
/// Everyone's desk again, whatever became of the walk.
struct Home(Api);
impl Drop for Home {
    fn drop(&mut self) {
        let Ok(now) = self.0.call::<DeskGet>(&DeskGetInput {}) else {
            return;
        };
        let _ = self.0.call::<DeskRestore>(&DeskRestoreInput {
            version: 0,
            expected_version: now.version,
        });
    }
}

#[test]
#[ignore = "needs a workspace to walk through"]
fn desk_light_in_chinese() {
    walk(LIGHT);
}
#[test]
#[ignore = "needs a workspace to walk through"]
fn desk_dark_in_english() {
    walk(DARK);
}
fn walk(look: (&str, Language)) {
    offer(&OTHERS.map(|(id, app, color)| Widget {
        id,
        app,
        icon: None,
        color,
        label: "workbench.title",
        about: "workbench.widget.rhythm.description",
        view: tile!(Stand),
    }));
    offer(&[Widget {
        id: PROGRESS,
        app: "projects",
        icon: Some("flag"),
        color: 0x1967_d2ff,
        label: "workbench.title",
        about: "workbench.widget.rhythm.description",
        view: tile!(Nothing),
    }]);
    let Some(mut tour) = open("workbench-desk", look) else {
        return;
    };
    let _home = Home(api(&mut tour));
    let tour = &mut tour;
    start(tour);
    tour.shot("desk");
    arrange(tour);
    by_keys(tour);
    menus(tour);
    adds(tour);
    looks(tour);
    elsewhere(tour);
    narrow(tour);
}

fn arrange(tour: &mut Tour) {
    tour.click("edit-layout");
    tour.wait("board-editing");
    tour.pass(Duration::from_millis(400));
    tour.shot("editing");
    // The first goes behind the second: the others make room while it is held.
    tour.take_up(DECISIONS);
    tour.carry_by(500., 40.);
    tour.carry_by(20., 10.);
    tour.pass(Duration::from_millis(400));
    // One dashed place says where it will stand.
    tour.wait("landing");
    tour.picture("held");
    tour.let_go();
    tour.wait_gone("landing");
    kept(tour, "a widget that was moved", |desk| {
        order(desk)[..2] == [AGENDA, DECISIONS]
    });
    // Escape puts back what is held, and the desk is still arranged.
    let before = widgets(tour);
    tour.take_up(AGENDA);
    tour.carry_by(300., 400.);
    tour.keys("escape");
    tour.let_go();
    tour.wait("board-editing");
    assert_eq!(widgets(tour), before);
    // Its menu makes it smaller, and the head says when that is kept.
    chosen(tour, AGENDA, "size small", "sizes");
    kept(tour, "a size", |desk| {
        desk.widgets[0].widget == AGENDA && desk.widgets[0].size == "small"
    });
    tour.wait("saved");
    // What is removed can be put back.
    let before = widgets(tour);
    chosen(tour, CHAT, "remove", "");
    kept(tour, "a removal", |desk| !order(desk).contains(&CHAT));
    tour.wait_gone(CHAT);
    tour.shot("removed");
    tour.click("toast-action");
    kept(tour, "the desk before it", |desk| {
        order(desk).contains(&CHAT)
    });
    assert_eq!(widgets(tour), before);
}
/// Opens the menu of a widget and takes a line of it, with a picture of the menu where it has a name.
fn chosen(tour: &mut Tour, widget: &str, line: &str, picture: &str) {
    tour.hover(widget);
    tour.click(&format!("options {widget}"));
    tour.wait(line);
    if !picture.is_empty() {
        tour.shot(picture);
    }
    tour.click(line);
}

fn by_keys(tour: &mut Tour) {
    // The menu closes and gives the focus back to nothing: a click on a widget gives it the keys.
    tour.click(TASKS);
    let before = widgets(tour);
    let at = before.iter().position(|(id, _)| id == TASKS).unwrap();
    tour.keys("left");
    kept(tour, "one place earlier", |desk| {
        order(desk)[at - 1] == TASKS
    });
    tour.keys("right");
    kept(tour, "one place later", |desk| order(desk)[at] == TASKS);
    tour.shot("keys");
    tour.keys("escape");
    tour.wait("board");
}

fn menus(tour: &mut Tour) {
    // Only a desk that is arranged offers it.
    tour.hover(RHYTHM);
    assert!(!tour.sees(&format!("options {RHYTHM}")));
    tour.shot("rests");
    tour.click("edit-layout");
    chosen(tour, RHYTHM, "size medium", "menu");
    kept(tour, "a size from the menu", |desk| {
        let one = desk.widgets.iter().find(|one| one.widget == RHYTHM);
        one.is_some_and(|one| one.size == "medium")
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("rhythm");
    chosen(tour, RHYTHM, "earlier", "");
    kept(tour, "a move from the menu", |desk| {
        order(desk).iter().position(|id| *id == RHYTHM) < Some(3)
    });
    // Its sizes with made-up content, before one is taken.
    chosen(tour, RHYTHM, "preview", "");
    tour.wait("stage");
    assert!(!tour.sees(&format!("widget {RHYTHM}")));
    tour.click("size small");
    tour.shot("preview");
    tour.keys("escape");
    tour.wait_gone("stage");
    tour.click("edit-layout");
    tour.wait("board");
}

fn adds(tour: &mut Tour) {
    tour.click("edit-layout");
    tour.click("desk-add");
    tour.wait("stage");
    // The first that is not on the desk is offered.
    tour.shot("add");
    tour.click(&format!("widget {FILES}"));
    tour.click("size large");
    tour.click("put");
    kept(tour, "a widget that was added", |desk| {
        desk.widgets
            .last()
            .is_some_and(|one| one.widget == FILES && one.size == "large")
    });
    tour.wait_gone("stage");
    tour.wait(FILES);
    tour.shot("added");
    // One that is there takes another size.
    tour.scroll("desk", -2000.);
    tour.click("desk-add");
    tour.click(&format!("widget {FILES}"));
    tour.click("size small");
    tour.click("put");
    kept(tour, "its other size", |desk| {
        desk.widgets
            .last()
            .is_some_and(|one| one.widget == FILES && one.size == "small")
    });
    tour.wait_gone("stage");
    // The desk goes to what was changed, and the cards to their places.
    tour.pass(Duration::from_millis(500));
    // One without anything to show is there and takes no room: the word about it says so, and it is taken off again
    // where it was added.
    tour.scroll("desk", -2000.);
    tour.click("desk-add");
    tour.click(&format!("widget {PROGRESS}"));
    tour.click("put");
    kept(tour, "one with nothing to show", |desk| {
        order(desk).contains(&PROGRESS)
    });
    tour.pass(Duration::from_millis(500));
    assert!(!tour.sees(PROGRESS));
    tour.shot("waits");
    tour.click("desk-add");
    tour.click(&format!("widget {PROGRESS}"));
    tour.wait("waits");
    tour.shot("waits-add");
    tour.click("take-off");
    kept(tour, "the one that waits is taken off", |desk| {
        !order(desk).contains(&PROGRESS)
    });
    tour.wait_gone("stage");
}

fn looks(tour: &mut Tour) {
    tour.bring("desk-looks");
    tour.click("desk-looks");
    tour.wait("scene");
    tour.shot("looks");
    tour.click("backdrop fjord");
    tour.pass(Duration::from_secs(1));
    tour.shot("looks-picture");
    tour.click("template week");
    tour.wait("replaces");
    tour.shot("looks-week");
    tour.click("template mine");
    tour.click("use");
    kept(tour, "a backdrop", |desk| {
        desk.backdrop == "fjord" && desk.glass
    });
    tour.wait("board");
    tour.pass(Duration::from_secs(1));
    tour.shot("picture");
    tour.scroll("desk", 200.);
    tour.shot("picture-further");
    tour.scroll("desk", -400.);
    // Without the glass the cards let nothing through.
    tour.click("edit-layout");
    tour.shot("picture-editing");
    tour.click("desk-looks");
    tour.click("glass");
    tour.click("use");
    kept(tour, "cards without glass", |desk| !desk.glass);
    tour.shot("no-glass");
    // Back to what it was.
    tour.click("toast-action");
    kept(tour, "the glass again", |desk| desk.glass);
    // A picture of the person's own, from this computer.
    let picture = std::env::temp_dir().join(format!("desk-{}.png", std::process::id()));
    let image = image::RgbImage::from_fn(1200, 800, |x, y| {
        image::Rgb([(x / 5) as u8, (y / 4) as u8, 120])
    });
    image.save(&picture).expect("a picture");
    tour.click("edit-layout");
    tour.click("desk-looks");
    tour.click("pick");
    tour.wait("picture-upload");
    tour.shot("pick");
    tour.answer([picture.clone()]);
    tour.click("picture-upload");
    tour.wait("backdrop own");
    tour.pass(Duration::from_millis(300));
    // It is sent, and then read from Drive.
    tour.wait_gone("waiting");
    tour.pass(Duration::from_millis(300));
    tour.shot("looks-own");
    tour.click("use");
    kept(tour, "the person's picture", |desk| {
        desk.backdrop == "own" && desk.picture_version.is_some()
    });
    tour.pass(Duration::from_secs(1));
    tour.shot("own");
    let _ = std::fs::remove_file(&picture);
    // A template takes the place of the whole arrangement.
    tour.click("edit-layout");
    tour.click("desk-looks");
    tour.scroll("template everyday", 900.);
    tour.click("template quiet");
    tour.click("backdrop calm");
    tour.click("use");
    kept(tour, "a template", |desk| {
        desk.backdrop == "calm" && order(desk)[0] == TASKS
    });
    tour.shot("template");
    let own = desk(tour).picture;
    if let Some(own) = own {
        let api = api(tour);
        let _ = api.call::<ows_api::drive::FileTrash>(&ows_api::drive::FileTrashInput { id: own });
    }
}

/// Another window or the person's agent changes the desk.
fn elsewhere(tour: &mut Tour) {
    start(tour);
    tour.wait_gone(FILES);
    assert_eq!(widgets(tour).len(), 5);
    // Empty, and what is offered then.
    put(tour, &[]);
    tour.wait("no-widgets");
    tour.shot("empty");
    tour.click("empty-add");
    tour.wait("stage");
    tour.keys("escape");
    tour.wait_gone("stage");
}

fn narrow(tour: &mut Tour) {
    start(tour);
    for (width, name) in [(1720., "wide"), (900., "narrow"), (1280., "usual")] {
        tour.resize(width, 860.);
        tour.pass(Duration::from_millis(500));
        tour.shot(name);
        tour.click("edit-layout");
        tour.pass(Duration::from_millis(400));
        tour.shot(&format!("{name}-editing"));
        tour.click("edit-layout");
    }
}
