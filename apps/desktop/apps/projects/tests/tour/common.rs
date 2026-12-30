//! What every walk needs: opening the app, scrolling to a control, and answering a dialog.

use ows_client::{Address, Api, Client, testing::Relay};
use ows_shell::testing::{tour, tour_at};
use ows_ui::{Language, Route, tour::Tour};
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};

use crate::seed;

pub const LOOKS: [(&str, Language); 2] = [
    ("clear:light", Language::Chinese),
    ("slack.emerald:dark", Language::English),
];

/// Opens the app in one language and look.
pub fn begin(name: &str, look: &str, language: Language) -> Option<Tour> {
    let mut tour = tour(
        name,
        look,
        language,
        (1360., 860.),
        vec![ows_projects::entry()],
    )?;
    tour.wait("card projects");
    tour.click("card projects");
    tour.wait("scope all");
    Some(tour)
}
/// The same with Calendar, whose days and form a project has then instead of a month of its own.
pub fn begin_with_days(name: &str, look: &str, language: Language) -> Option<Tour> {
    let entries = vec![ows_projects::entry(), ows_calendar::entry()];
    let mut tour = tour(name, look, language, (1360., 900.), entries)?;
    tour.wait("app all");
    go(&mut tour, Route::of(["projects"]));
    tour.wait("scope all");
    settle(&mut tour);
    Some(tour)
}
/// Opens the client on a way to the workspace that the walk cuts and mends, at the card of the app.
pub fn begin_on_a_line(name: &str, look: &str, language: Language) -> Option<(Tour, Relay)> {
    let (address, cookie) = Tour::at()?;
    let relay = Relay::to(address.strip_prefix("http://").expect("without encryption"));
    let entries = vec![ows_projects::entry()];
    let by_relay = relay.address.to_string();
    let mut tour = tour_at(
        &by_relay,
        &cookie,
        name,
        look,
        language,
        (1360., 860.),
        entries,
    );
    tour.wait("card projects");
    Some((tour, relay))
}
pub fn cut(tour: &mut Tour, relay: &Relay) {
    relay.cut();
    tour.wait("offline");
}
/// Takes the picture of a place that got no answer, and presses its own button once the workspace is there again.
pub fn again(tour: &mut Tour, relay: &Relay, shot: &str, shown: &str) {
    tour.wait("retry");
    settle(tour);
    tour.shot(shot);
    relay.mend();
    // Several parts of a page may have got none, and each has its button.
    for _ in 0..8 {
        if !tour.sees("retry") {
            break;
        }
        tour.click("retry");
        settle(tour);
    }
    tour.wait_gone("retry");
    tour.wait(shown);
}
pub fn go(tour: &mut Tour, route: Route) {
    tour.update(|window, cx| ows_ui::open(route, window, cx));
}
pub fn settle(tour: &mut Tour) {
    tour.pass(Duration::from_millis(500));
}

/// A name of its own for what a tour makes.
pub fn of_now(words: &str) -> String {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    format!("{words} {}", now.as_millis())
}
/// Scrolls a pane until something in it can be clicked, clear of the messages in the corner. What is out of sight is
/// not drawn, so it is looked for downwards first and then upwards,
/// and once more for what came meanwhile.
pub fn reach(tour: &mut Tour, pane: &str, name: &str) {
    let within = tour.wait(pane);
    let mut before = None;
    for step in 0..180 {
        if tour.sees(name) {
            let at = tour.wait(name);
            let below = f32::from(at.bottom() - within.bottom()) + 84.;
            let above = f32::from(within.top() - at.top()) + 12.;
            // At an end of the pane nothing moves any more: that is as far as it goes.
            if (below <= 0. && above <= 0.) || before == Some(at) {
                return;
            }
            tour.scroll(pane, if below > 0. { below } else { -above });
            before = Some(at);
        } else {
            tour.scroll(pane, if step % 60 < 20 { 300. } else { -300. });
        }
        tour.pass(Duration::from_millis(40));
    }
    // Not found: this takes a picture of where it was looked for.
    tour.wait(name);
}
/// Everything a pane has from its top to its end. What is out of sight is not drawn, so something that must not be
/// offered is looked for in all of it. It is left at its top.
pub fn all_of(tour: &mut Tour, pane: &str) -> HashSet<String> {
    let mut all = HashSet::new();
    let mut still = 0;
    while still < 3 {
        let before = all.len();
        all.extend(tour.names());
        still = if all.len() == before { still + 1 } else { 0 };
        tour.scroll(pane, 240.);
        tour.pass(Duration::from_millis(60));
    }
    tour.scroll(pane, -20_000.);
    settle(tour);
    all
}
pub fn press(tour: &mut Tour, pane: &str, name: &str) {
    reach(tour, pane, name);
    tour.click(name);
}
/// Presses something in a list that is short itself and stands in a longer page. At its end the page would go on.
pub fn press_in_short(tour: &mut Tour, pane: &str, name: &str) {
    for _ in 0..60 {
        if tour.sees(name) {
            break;
        }
        tour.scroll(pane, 40.);
        tour.pass(Duration::from_millis(40));
    }
    tour.click(name);
}
/// Waits until a dialog stands still: it slides in.
pub fn opens(tour: &mut Tour, name: &str) {
    tour.wait(name);
    settle(tour);
}
/// Presses the button of a dialog that does what it says.
pub fn agree(tour: &mut Tour) {
    opens(tour, "confirm");
    tour.click("confirm");
}
/// Opens a project out of the list.
pub fn project(tour: &mut Tour, title: &str) {
    first(tour, "project ");
    press(tour, "projects-list", &format!("project {title}"));
    tour.wait("section progress");
    settle(tour);
}
/// Opens the project the walks are made in.
pub fn atlas(tour: &mut Tour) {
    seed::atlas();
    project(tour, "Atlas opening");
}
/// Opens the project that has what few projects have: an earlier one with a flow, a task that is talked about in three
/// meetings, a day with more than a month shows, and a chat with news a model may sum up.
pub fn quay(tour: &mut Tour) {
    let news = json!({ "signals": [
        { "index": 1, "kind": "risk", "text": "The permit may come late: the harbor office asks about the crane." },
        { "index": 0, "kind": "progress", "text": "The signs are ready a day early." },
    ] });
    answers("harbor office", [json!({ "text": news.to_string() })]);
    seed::quay();
    project(tour, "Quay opening");
    // What the overview asks for comes piece by piece, and each piece moves what stands below it.
    for _ in 0..10 {
        let before = tour.names();
        tour.pass(Duration::from_secs(1));
        if tour.names() == before {
            break;
        }
    }
}
pub fn section(tour: &mut Tour, name: &str) {
    let wanted = format!("section {name}");
    if !tour.sees(&wanted) {
        tour.click("more-sections");
        settle(tour);
    }
    tour.click(&wanted);
    tour.wait(&format!("project {name}"));
    settle(tour);
    settle(tour);
}

/// Shows what else can be done with the task that is open: its page, its connections and its meetings.
pub fn actions(tour: &mut Tour) {
    opens(tour, "task-actions");
    press(tour, "details", "task-actions");
    settle(tour);
}
/// Lays the open project's work out in another way.
pub fn layout(tour: &mut Tour, name: &str) {
    if !tour.sees("open-view") {
        reach(tour, "project progress", "open-view");
    }
    tour.click("open-view");
    settle(tour);
    tour.click(&format!("layout {name}"));
    settle(tour);
}
/// Shows the chats and meetings of a project, which fold into one line where there is no room beside the talk.
pub fn show_rooms(tour: &mut Tour) {
    if tour.sees("show-rooms") && !tour.sees("link-chat") {
        tour.click("show-rooms");
        settle(tour);
    }
}
/// Opens the graph as a map, which a narrow one shows as a list first.
pub fn map(tour: &mut Tour) {
    section(tour, "graph");
    tour.wait("graph-map");
    tour.click("graph-map");
    settle(tour);
}
/// Shows the filters of the graph, which a narrow one keeps behind a button.
pub fn filters(tour: &mut Tour) {
    if tour.sees("graph-filters") && !tour.sees("mode-every") && !tour.sees("graph-common") {
        tour.click("graph-filters");
        settle(tour);
    }
}
/// Puts away what is known of a thing in the graph, where it lies over the map for want of room beside it.
pub fn close_evidence(tour: &mut Tour) {
    if tour.sees("evidence-over") {
        tour.keys("escape");
        tour.wait_gone("evidence-over");
        settle(tour);
    }
}
/// Begins a project and waits until it is open.
pub fn fresh(tour: &mut Tour, words: &str) -> String {
    let title = of_now(words);
    tour.click("begin-project");
    opens(tour, "project-name");
    tour.click("project-name");
    tour.write(&title);
    tour.click("confirm");
    tour.wait("section progress");
    tour.wait_gone("confirm");
    settle(tour);
    title
}
/// Chooses an entry of the menu with the actions of a project.
pub fn act(tour: &mut Tour, name: &str) {
    tour.click("project-more");
    settle(tour);
    tour.click(name);
}
/// Chooses an entry that is offered once the server has the project in another state.
pub fn act_then(tour: &mut Tour, name: &str) {
    for _ in 0..12 {
        settle(tour);
        tour.click("project-more");
        settle(tour);
        if tour.sees(name) {
            break;
        }
        tour.keys("escape");
    }
    tour.click(name);
}
/// Archives and deletes the open project, so that a walk leaves nothing behind.
pub fn clear(tour: &mut Tour) {
    act(tour, "archive-project");
    agree(tour);
    tour.wait_gone("confirm");
    act_then(tour, "delete-project");
    agree(tour);
    // The dialog lies over the list until it has slid away.
    tour.wait_gone("confirm");
    tour.wait("begin-project");
    settle(tour);
}
/// The first thing on the screen whose name begins so, for what is named after the data.
pub fn first(tour: &mut Tour, begins: &str) -> String {
    for _ in 0..20 {
        settle(tour);
        let shown = tour.names();
        if let Some(found) = shown.into_iter().find(|name| name.starts_with(begins)) {
            return found;
        }
    }
    panic!("nothing begins with {begins}: {:?}", tour.names());
}
/// The workspace as the person who walks through it.
pub fn workspace() -> Api {
    let (address, cookie) = Tour::at().expect("a workspace that runs");
    let address = Address::parse(&address).expect("OWS_TOUR is an address");
    Api::with_cookie(&Client::default(), address.unencrypted(), &cookie, "en-US")
}
/// Whether the workspace has a model to ask.
pub fn has_model() -> bool {
    let session = workspace().get::<Value>("/workspace-api/session");
    session.expect("the workspace answers")["modelsConfigured"] == true
}
/// Tells the stand-in for a model, `tests/support/model-stub.mjs` at `OWS_TOUR_MODEL`, what to answer the questions
/// that say `mark`, in this order. False where there is none.
pub fn answers(mark: &str, responses: impl IntoIterator<Item = Value>) -> bool {
    let Ok(model) = std::env::var("OWS_TOUR_MODEL") else {
        return false;
    };
    let responses = responses.into_iter().map(|mut response| {
        response["promptIncludes"] = mark.into();
        response
    });
    let script = json!({ "model": "gpt-4.1", "responses": responses.collect::<Vec<_>>() });
    let address = Address::parse(&model).expect("OWS_TOUR_MODEL is an address");
    let stub = Api::with_cookie(&Client::default(), address.unencrypted(), "", "en-US");
    stub.post::<Value>("/stub/script", &script)
        .expect("the stand-in takes a script");
    true
}
/// A provider that asks for two seconds. The workspace waits and asks again, which leaves time to look at the wait.
pub fn busy() -> Value {
    json!({ "status": 429, "retryAfter": 2 })
}
/// Where the last button led. No other app is in these walks, so its place goes to the browser, which only says so.
pub fn led(tour: &mut Tour, to: &str) {
    settle(tour);
    let opened = tour.opened();
    let last = opened.last().expect("a button that leads somewhere");
    assert!(last.contains(to), "{to} is not in {last}");
}
/// What the workspace answers one of its capabilities with.
pub fn call(id: &str, input: &Value) -> Value {
    let answer = workspace().call_value(id, input);
    answer.unwrap_or_else(|error| panic!("{id}: {error:?}"))
}

/// A project of the walk alone, with a layout and milestones. It is put away when the walk is over, however that
/// ends.
pub struct Own {
    pub id: String,
    pub title: String,
}
impl Own {
    pub fn new(words: &str) -> Self {
        Self::with_fields(
            words,
            json!([{ "id": "size", "name": "Size", "kind": "number", "options": [], "required": true, "defaults": ["3"] }]),
        )
    }
    pub fn with_fields(words: &str, fields: Value) -> Self {
        let title = of_now(words);
        let made = call("projects.project.create", &json!({ "title": title }));
        let id = made["id"].as_str().expect("a project").to_owned();
        let own = Self { id, title };
        let mark = |id: &str, title: &str, date: &str| json!({ "id": id, "title": title, "date": date, "done": true, "taskIds": [] });
        let stage =
            |id: &str, name: &str, color: &str| json!({ "id": id, "name": name, "color": color });
        let plan = json!({
            "dependencies": [],
            "milestones": [
                mark("trial", "Trial run", "2026-02-27"),
                mark("live", "Go live", "2026-03-31"),
            ],
            "work": {
                "stages": [stage("todo", "To do", "slate"), stage("made", "Made", "green")],
                "fields": fields,
                "rows": [], "views": [],
            },
        });
        let input =
            json!({ "projectId": own.id, "plan": plan, "expectedVersion": made["version"] });
        call("projects.project.update", &input);
        own
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        away(&self.id);
    }
}
/// Puts a project away and deletes it. The walk may be ending with a failure already, so this one only tells of its own.
pub fn away(id: &str) {
    // A project with tasks stays.
    let input = json!({ "projectIds": [id], "limit": 100, "offset": 0, "filter": "all" });
    let all = workspace().call_value("projects.work.query", &input);
    let all = all.map_or(vec![], |all| {
        all["items"].as_array().cloned().unwrap_or_default()
    });
    for task in all.iter().rev() {
        let gone = workspace().call_value("todos.item.delete", &json!({ "item": task["taskId"] }));
        if let Err(error) = gone {
            eprintln!("the task {} is still there: {error:?}", task["title"]);
        }
    }
    let gone = workspace()
        .call_value("projects.project.archive", &json!({ "projectId": id }))
        .and_then(|goal| {
            let input = json!({ "projectId": id, "expectedVersion": goal["version"] });
            workspace().call_value("projects.project.remove", &input)
        });
    if let Err(error) = gone {
        eprintln!("the project {id} is still there: {error:?}");
    }
}
