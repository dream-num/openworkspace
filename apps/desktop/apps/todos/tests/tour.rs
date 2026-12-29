//! The to-dos, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-todos --test tour -- --ignored`.
//! The walk through the rules changes what holds for the person and for the organization, so it wants a workspace of its
//! own, with an administrator and a model: `OWS_TOUR_MODEL`, the address of `tests/support/model-stub.mjs`, says that
//! this is one. `OWS_TOUR_MEETING` is the title of a to-do that waits there from the minutes of a meeting the person
//! organized.

#[path = "tour/meant.rs"]
mod meant;

use jiff::ZonedDateTime;
use ows_shell::testing::{colleague, tour};
use ows_ui::{Language, Route, When, Workspace, open, tour::Tour};
use serde_json::{Value, json};

fn walk(look: &str, language: Language, mark: &str) {
    let entries = vec![ows_todos::entry()];
    let Some(mut tour) = tour("todos", look, language, (1280., 800.), entries) else {
        return;
    };
    tour.wait("card tasks");
    tour.click("card tasks");
    tour.wait("view all");
    // A list of its own, so that the tour finds what it made.
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let list = format!("Tour {mark} {}", now.as_secs());
    tour.click("new-list");
    tour.wait("confirm");
    tour.write(&list);
    tour.shot("new-list");
    tour.keys("enter");
    tour.wait(&format!("list {list}"));
    tour.click(&format!("list {list}"));
    tour.wait("empty");
    tour.shot("empty");
    for title in ["Book the venue", "Send the invitations"] {
        tour.click("add");
        tour.write(title);
        tour.keys("enter");
        tour.wait(&format!("item {title}"));
    }
    // The second half of the walk wants a list by its id, and another one to move things to.
    let id = list_id(&mut tour, &list);
    let other = format!("Other {mark} {}", now.as_secs());
    call(&mut tour, "todos.list.create", json!({"title": other}));
    tour.wait(&format!("list {other}"));
    arrange(&mut tour, &id);
    compose(&mut tour, &id);
    offers(&mut tour, &id, &other);
    tour.click("star Book the venue");
    tour.wait("starred Book the venue");
    tour.click("item Book the venue");
    tour.wait("detail");
    tour.click("add-step");
    tour.write("Ask for prices");
    tour.keys("enter");
    tour.wait("step-tick Ask for prices");
    steps(&mut tour, &id);
    let who = colleague(&mut tour);
    words(&mut tour, &id, &who);
    plan(&mut tour, &id);
    tour.click("due");
    tour.pass(std::time::Duration::from_millis(300));
    tour.shot("due");
    tour.keys("escape");
    tour.click("people");
    tour.write(&who);
    tour.wait(&format!("found {who}"));
    tour.shot("people");
    tour.click(&format!("found {who}"));
    tour.wait(&format!("chosen {who}"));
    tour.shot("detail");
    // Finishing asks about the open step.
    tour.click("finish");
    tour.wait("only-this");
    tour.shot("steps");
    tour.click("confirm");
    // The line of the finished ones moves up when the to-do leaves its place.
    tour.wait("done");
    tour.pass(std::time::Duration::from_millis(400));
    tour.click("done");
    tour.wait("tick Book the venue");
    tour.shot("completed");
    tour.click("tick Book the venue");
    tour.wait_gone("done");
    tour.click("close-detail");
    // What was given to somebody waits for their word under "To confirm", and their card opens from its line.
    let title = format!("Print the signs {mark}");
    let members = call(&mut tour, "organization.member.list", json!({}));
    let to = members.as_array().expect("a list").iter();
    let to = to.clone().find(|one| one["name"] == who.as_str());
    let to = to.expect("the colleague")["userId"].clone();
    let new = json!({"title": title, "list": id});
    let item = call(&mut tour, "todos.item.create", new)["id"].clone();
    let given = json!({"item": item, "to": to});
    call(&mut tour, "todos.item.assign", given);
    tour.click("view pending");
    tour.wait(&format!("item {title}"));
    let whose = format!("who {who}");
    tour.knows(&whose, &who, "find");
    call(&mut tour, "todos.item.delete", json!({"item": item}));
    tour.wait_gone(&format!("item {title}"));
    for view in ["today", "starred", "all"] {
        tour.click(&format!("view {view}"));
        tour.shot(view);
    }
    board(&mut tour, &list);
    mine(&mut tour);
    tour.click(&format!("list {list}"));
    clear(&mut tour, &id);
    delete_list(&mut tour, &list);
    tour.click(&format!("list {other}"));
    delete_list(&mut tour, &other);
}

/// The open list goes, by its menu.
fn delete_list(tour: &mut Tour, list: &str) {
    tour.click("list-menu");
    tour.wait("delete-list");
    tour.shot("list-menu");
    tour.click("delete-list");
    tour.wait("confirm");
    tour.shot("delete-list");
    tour.click("confirm");
    tour.wait_gone(&format!("list {list}"));
}

fn call(tour: &mut Tour, id: &str, input: Value) -> Value {
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error:?}"))
}
fn list_id(tour: &mut Tour, title: &str) -> Value {
    let lists = call(tour, "todos.list.list", json!({}));
    let mut lists = lists.as_array().expect("a list").iter();
    let there = lists.find(|one| one["title"] == title);
    there.expect("the new list")["id"].clone()
}
/// What the server has in a list, in the order of its places.
fn within(tour: &mut Tour, list: &Value) -> Vec<Value> {
    let all = call(tour, "todos.item.list", json!({"list": list}));
    let mut all = all["items"].as_array().expect("to-dos").clone();
    let place = |item: &Value| item["position"].as_f64().expect("a position");
    all.sort_by(|one, other| place(one).total_cmp(&place(other)));
    all
}
/// Waits until the server has what `is` asks of a list.
fn until(tour: &mut Tour, list: &Value, what: &str, is: impl Fn(&[Value]) -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        let all = within(tour, list);
        if is(&all) {
            return;
        }
        assert!(std::time::Instant::now() < until, "{what}: {all:#?}");
        tour.pass(std::time::Duration::from_millis(100));
    }
}
fn titled<'a>(all: &'a [Value], title: &str) -> &'a Value {
    let mut all = all.iter();
    all.find(|one| one["title"] == title)
        .unwrap_or(&Value::Null)
}

/// Another order: a row is carried over another by its grip, and goes back with the keyboard.
fn arrange(tour: &mut Tour, list: &Value) {
    let (venue, guests) = ("item Book the venue", "item Send the invitations");
    let first = |tour: &Tour| tour.first("item ").expect("a row");
    let upper = first(tour);
    let (from, onto) = match upper == venue {
        true => (guests, venue),
        false => (venue, guests),
    };
    tour.drag(from, onto, |tour| tour.shot("carried"));
    let begins = |title: &'static str| {
        let title = title.trim_start_matches("item ");
        move |all: &[Value]| all[0]["title"] == title
    };
    until(tour, list, "carried up", begins(from));
    tour.pass(std::time::Duration::from_millis(300));
    assert_eq!(first(tour), from, "it stands where it was put");
    // The row that was pressed last has the focus: the detail opens with it, and goes again.
    tour.click(from);
    tour.wait("detail");
    tour.click("close-detail");
    tour.wait_gone("detail");
    tour.click(from);
    tour.keys("alt-down");
    until(tour, list, "moved down", begins(onto));
    tour.click("close-detail");
}

/// A to-do with details and a day, and the line that waits for the next one.
fn compose(tour: &mut Tour, list: &Value) {
    tour.click("add");
    tour.wait("add-details");
    tour.shot("composer");
    tour.write("Order the badges");
    tour.click("add-details");
    tour.write("Names in two lines");
    tour.click("due tomorrow");
    tour.wait("new-due");
    tour.shot("composed");
    tour.click("clear-due");
    tour.click("date-time");
    tour.wait("new-time");
    tour.click("new-time");
    tour.wait("time 01:30");
    tour.click("time 01:30");
    tour.wait_gone("time 01:30");
    tour.shot("composed-time");
    tour.click("add-save");
    tour.wait("item Order the badges");
    tour.wait_gone("add-details");
    let all = within(tour, list);
    let made = titled(&all, "Order the badges");
    assert_eq!(made["notes"], "Names in two lines");
    let today = tour.update(|_, cx| cx.clock().now().date()).to_string();
    assert_eq!(
        made["due"]["date"],
        today.as_str(),
        "a time alone is today's"
    );
    assert_eq!(made["due"]["time"], "01:30:00");
    // Finished by mistake: the way back is in what says so.
    tour.click("tick Order the badges");
    tour.wait("toast-action");
    tour.shot("completed-undo");
    let state = |state: &'static str| {
        move |all: &[Value]| titled(all, "Order the badges")["state"] == state
    };
    until(tour, list, "finished", state("done"));
    tour.click("toast-action");
    until(tour, list, "open again", state("open"));
    tour.wait("tick Order the badges");
}

/// The menu of a row: a step under it, and another list.
fn offers(tour: &mut Tour, list: &Value, other: &str) {
    let menu = "options Order the badges";
    tour.hover("item Order the badges");
    tour.click(menu);
    let step = tour.wait("add-step");
    tour.shot("row-menu");
    tour.click("add-step");
    tour.wait("new-step");
    tour.write("Ask for the logo");
    // A press on nothing leaves it as it is, and nothing is made of it.
    let under = tour.wait("new-step");
    tour.click_at(gpui::point(under.center().x, gpui::px(700.)));
    tour.pass(std::time::Duration::from_millis(400));
    assert!(tour.sees("new-step") && !tour.sees("item Ask for the logo"));
    tour.shot("new-step");
    tour.click("new-step");
    tour.keys("enter");
    tour.wait("item Ask for the logo");
    // The lists hang on the line under the first one.
    tour.hover("item Order the badges");
    tour.click(menu);
    tour.wait("add-step");
    let moves = step.center() + gpui::point(gpui::px(0.), step.size.height + gpui::px(4.));
    tour.hover_at(moves);
    let to = format!("to {other}");
    tour.wait(&to);
    tour.shot("move-to-list");
    tour.click(&to);
    tour.wait_gone("item Order the badges");
    until(tour, list, "moved away", |all| {
        titled(all, "Order the badges").is_null()
    });
}

/// The steps in the detail: the day on the line, the order, and one that becomes a to-do of its own.
fn steps(tour: &mut Tour, list: &Value) {
    for title in ["Visit the hall", "Pay the deposit"] {
        tour.click("add-step");
        tour.write(title);
        tour.keys("enter");
        tour.wait(&format!("step {title}"));
    }
    tour.hover("step Visit the hall");
    tour.click("step-due Visit the hall");
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("step-calendar");
    // The calendar keeps clear of the window's edge: the day is one in its third week.
    let field = tour.wait("step-due Visit the hall").center();
    tour.click_at(gpui::point(gpui::px(1135.), field.y + gpui::px(154.)));
    until(tour, list, "a day for the step", |all| {
        titled(all, "Visit the hall")["due"]["date"].is_string()
    });
    tour.hover("step Pay the deposit");
    tour.click("step-menu Pay the deposit");
    tour.wait("step-up");
    tour.shot("step-menu");
    tour.click("step-up");
    until(tour, list, "a step moved up", |all| {
        let place = |title| titled(all, title)["position"].as_f64();
        place("Pay the deposit") < place("Visit the hall")
    });
    tour.pass(std::time::Duration::from_millis(300));
    tour.shot("step-days");
    for title in ["Pay the deposit", "Visit the hall"] {
        tour.hover(&format!("step {title}"));
        tour.click(&format!("step-menu {title}"));
        tour.wait("make-task");
        tour.click("make-task");
        tour.wait_gone(&format!("step {title}"));
        tour.wait(&format!("item {title}"));
    }
    for title in ["Pay the deposit", "Visit the hall"] {
        let all = within(tour, list);
        let one = titled(&all, title);
        assert!(one["parent"].is_null(), "{one}");
        call(tour, "todos.item.delete", json!({"item": one["id"]}));
        tour.wait_gone(&format!("item {title}"));
    }
}

/// What is written about it: somebody named with @ belongs to it, until Undo, and a file that is linked has a line.
fn words(tour: &mut Tour, list: &Value, who: &str) {
    let files = call(tour, "drive.file.list", json!({}));
    let mut files = files.as_array().expect("files").iter();
    let file =
        files.find(|one| !["folder", "project"].contains(&one["kind"].as_str().unwrap_or("")));
    let file = file.expect("a file of the demo").clone();
    let (id, name) = (file["id"].as_str().unwrap(), file["name"].as_str().unwrap());
    let link = tour.update(|_, cx| ows_ui::share::link(id, cx));
    tour.click("notes");
    tour.write(&format!("Forty people, near the station. {link} "));
    tour.wait(&format!("open-file {name}"));
    let begins: String = who.chars().take(3).collect();
    tour.write(&format!("Ask @{begins}"));
    tour.wait(&format!("mention {who}"));
    assert!(tour.sees(&format!("open-file {name}")));
    tour.shot("mention");
    tour.keys("enter");
    tour.wait_gone(&format!("mention {who}"));
    tour.click("title");
    let named = |all: &[Value]| {
        let one = titled(all, "Book the venue");
        one["related"][0]["name"] == who
    };
    until(tour, list, "named", named);
    tour.wait(&format!("chosen {who}"));
    tour.wait("toast-action");
    tour.shot("named");
    tour.click("toast-action");
    until(tour, list, "not named after all", |all| {
        titled(all, "Book the venue")["related"] == json!([])
    });
    tour.wait_gone(&format!("chosen {who}"));
    let notes = within(tour, list);
    let notes = titled(&notes, "Book the venue")["notes"].clone();
    assert!(notes.as_str().unwrap().ends_with(who), "{notes}");
}

/// A time over two days that does not count as taken.
fn plan(tour: &mut Tour, list: &Value) {
    tour.some_day("plan");
    tour.wait("plan-until");
    tour.wait("show-as");
    tour.click("show-as");
    tour.wait("show-free");
    tour.click("show-free");
    until(tour, list, "free", |all| {
        titled(all, "Book the venue")["busy"] == false
    });
    // An end before the start is refused, and what was planned stays.
    tour.click("plan-end");
    tour.scroll("time 10:30", -2000.);
    tour.wait("time 01:00");
    tour.click("time 01:00");
    tour.wait("toast");
    tour.shot("time-error");
    let block = |tour: &mut Tour| {
        let all = within(tour, list);
        titled(&all, "Book the venue")["planned"].clone()
    };
    let planned = block(tour);
    assert!(
        planned["end"].as_str().unwrap().contains("T10:00"),
        "{planned}"
    );
    let first: jiff::civil::Date = planned["start"].as_str().unwrap()[..10].parse().unwrap();
    let last = first.saturating_add(jiff::Span::new().days(2));
    let item = titled(&within(tour, list), "Book the venue")["id"].clone();
    let zone = planned["timeZone"].clone();
    let over = json!({"item": item, "start": format!("{first}T14:00"), "end": format!("{last}T12:00"), "timeZone": zone});
    call(tour, "todos.item.schedule", over);
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("several-days");
}

/// All lists side by side, one of them left out, and the same in a narrow window.
fn board(tour: &mut Tour, list: &str) {
    tour.click("view all");
    let card = format!("card {list}");
    tour.wait(&format!("hide {list}"));
    tour.pass(std::time::Duration::from_millis(300));
    tour.shot("board");
    tour.click(&format!("hide {list}"));
    tour.wait_gone(&card);
    tour.click(&format!("unhide {list}"));
    tour.wait(&card);
    tour.resize(620., 760.);
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("board-narrow");
    tour.resize(1280., 800.);
    tour.wait(&card);
}

/// The person's own list has what is theirs in the lists of projects and spaces, and counts it.
fn mine(tour: &mut Tour) {
    let me = tour.update(|_, cx| Workspace::of(cx).me.user.id.clone());
    let own = format!("primary:{me}");
    let all = call(tour, "todos.item.list", json!({}));
    let all = all["items"].as_array().expect("to-dos").clone();
    let theirs = |one: &&Value| {
        let list = one["list"].as_str().unwrap_or_default();
        let shared = list.starts_with("project:") || list.starts_with("space:");
        let mine = one["owner"]["id"] == me.as_str() || one["following"] == true;
        one["parent"].is_null() && one["state"] == "open" && (list == own || shared && mine)
    };
    let open: Vec<_> = all.iter().filter(theirs).collect();
    let elsewhere = open.iter().find(|one| one["list"] != own.as_str());
    let title = elsewhere.expect("one in a project")["title"]
        .as_str()
        .unwrap();
    // The list has its name in the language of the walk.
    let name = tour.update(|_, cx| ows_ui::Words::text(cx, "todos.mine").to_string());
    tour.wait(&format!("left {name} {}", open.len()));
    tour.click("list My tasks");
    tour.pass(std::time::Duration::from_millis(300));
    tour.shot("mine");
    tour.bring(&format!("item {title}"));
}
/// Another order for the eye alone, and what is finished goes at once, after a question.
fn clear(tour: &mut Tour, list: &Value) {
    tour.click("list-menu");
    tour.wait("sort title");
    tour.click("sort title");
    tour.pass(std::time::Duration::from_millis(300));
    let first = tour.first("item ").expect("a row");
    assert_eq!(first, "item Book the venue");
    tour.click("list-menu");
    tour.wait("sort order");
    tour.shot("sorted");
    tour.click("sort order");
    tour.click("tick Send the invitations");
    until(tour, list, "finished", |all| {
        titled(all, "Send the invitations")["state"] == "done"
    });
    tour.wait("done");
    tour.click("list-menu");
    tour.wait("delete-completed");
    tour.click("delete-completed");
    tour.wait("confirm");
    tour.shot("delete-completed");
    tour.click("confirm");
    until(tour, list, "deleted", |all| {
        titled(all, "Send the invitations").is_null()
    });
    tour.wait_gone("done");
}

/// From a task to the project whose list it is in, and a task of the person's own that is linked with a project.
fn projects(look: &str, language: Language, mark: &str) {
    let entries = vec![ows_todos::entry()];
    let Some(mut tour) = tour("todos-projects", look, language, (1280., 800.), entries) else {
        return;
    };
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let name = |what: &str| format!("{what} {mark} {}", now.as_secs());
    let title = name("Harbor office");
    let made = call(
        &mut tour,
        "projects.project.create",
        json!({"title": title}),
    );
    let project = made["id"].as_str().expect("an id").to_owned();
    let (own, there) = (name("Compare the offers"), name("Sign the lease"));
    let list = json!(format!("project:{project}"));
    let mut make = |title: &str, list: Option<&Value>| {
        let mut input = json!({"title": title});
        if let Some(list) = list {
            input["list"] = list.clone();
        }
        call(&mut tour, "todos.item.create", input)["id"].clone()
    };
    let (offers, lease) = (make(&own, None), make(&there, Some(&list)));

    tour.wait("card tasks");
    tour.click("card tasks");
    tour.wait("view all");
    let show = |tour: &mut Tour, list: &str| {
        let route = Route::of(["tasks", "list", list]);
        tour.update(|window, cx| open(route, window, cx));
        tour.pass(std::time::Duration::from_millis(400));
    };
    let menu = |tour: &mut Tour, title: &str| {
        tour.bring(&format!("item {title}"));
        tour.hover(&format!("item {title}"));
        tour.click(&format!("options {title}"));
        tour.wait("add-to-project");
        tour.pass(std::time::Duration::from_millis(300));
    };
    let me = tour.update(|_, cx| Workspace::of(cx).me.user.id.clone());
    show(&mut tour, &format!("primary:{me}"));
    menu(&mut tour, &own);
    assert!(!tour.sees("open-project"), "it is in no project's list");
    tour.shot("own");
    tour.click("add-to-project");
    tour.wait("collect-into");
    tour.click("collect-into");
    let choice = format!("choose {title}");
    tour.wait(&choice);
    tour.click(&choice);
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("link");
    tour.click("confirm");
    tour.wait_gone("collect-into");
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("linked");
    let read = json!({"projectId": project});
    let now = call(&mut tour, "projects.project.get", read.clone());
    let mut bindings = now["bindings"].as_array().expect("bindings").iter();
    let linked = bindings.find(|one| one["resource"]["id"] == offers);
    assert_eq!(linked.expect("the task")["resource"]["type"], "todos.item");
    let leads = |tour: &mut Tour, press: &str, to: &str| {
        tour.opened();
        tour.click(press);
        let opened = tour.opened();
        assert!(opened.iter().any(|link| link.contains(to)), "{opened:?}");
    };
    let progress = format!("#/projects/p/{project}?section=progress");
    leads(&mut tour, "toast-action", &progress);

    show(&mut tour, list.as_str().unwrap());
    menu(&mut tour, &there);
    tour.shot("project");
    let task = lease.as_str().unwrap();
    leads(
        &mut tour,
        "open-project",
        &format!("{progress}&task={task}"),
    );

    for item in [&offers, &lease] {
        call(&mut tour, "todos.item.delete", json!({"item": item}));
    }
    let archive = json!({"projectId": project, "note": "The walk is over"});
    call(&mut tour, "projects.project.archive", archive);
    let version = call(&mut tour, "projects.project.get", read)["version"].clone();
    let remove = json!({"projectId": project, "expectedVersion": version});
    call(&mut tour, "projects.project.remove", remove);
}

fn go(tour: &mut Tour, link: &str) {
    let route = Route::of([link]);
    tour.update(|window, cx| open(route, window, cx));
}

/// A to-do that a meeting the person organized gave them: confirmed by the rule, and put back.
fn meeting(tour: &mut Tour, title: &str) {
    tour.click("view pending");
    tour.wait(&format!("item {title}"));
    tour.click(&format!("item {title}"));
    tour.wait("suggest");
    tour.click("suggest");
    tour.wait("offer");
    tour.shot("meeting");
    tour.click("accept-offer");
    tour.wait("by organizedMeeting");
    tour.shot("confirmed");
    tour.click("undo organizedMeeting");
    tour.wait_gone("by organizedMeeting");
    tour.wait(&format!("item {title}"));
}

/// The rules by which the person's agent plans: chosen, asked for one to-do, taken and taken back.
fn rules(look: &str, language: Language) {
    if std::env::var("OWS_TOUR_MODEL").is_err() {
        return;
    }
    let entries = vec![ows_todos::entry()];
    let Some(mut tour) = tour("todos-rules", look, language, (1280., 800.), entries) else {
        return;
    };
    tour.wait("bell");
    // Every hour of every day, so that there is an opening whenever the walk is taken.
    let mine = tour.update(|_, cx| {
        let here = Workspace::of(cx);
        let mine = json!({"id": format!("person:{}", here.me.user.id)});
        let kept = here.api.call_value("calendar.businesscalendar.get", &mine);
        kept.map_or(json!(0), |kept| kept["version"].clone())
    });
    // The server counts the days in the zone it knows for her, where it may be another day already.
    let known = call(&mut tour, "localization.preferences.get", json!({}));
    let zone = known["context"]["timeZone"].as_str().unwrap_or("UTC");
    let now: ZonedDateTime = tour.update(|_, cx| cx.clock().now());
    let now = now.in_tz(zone).expect("a time zone");
    let hours = json!({
        "expectedVersion": mine,
        "rules": {
            "timeZone": zone, "workingDays": [1, 2, 3, 4, 5, 6, 7],
            "hours": [{"start": "00:00", "end": "23:59"}], "holidays": [], "exceptions": [],
        },
    });
    call(&mut tour, "calendar.workinghours.save", hours);
    let kept = call(&mut tour, "todos.rules.settings", json!({}));
    let none = json!({"enabled": [], "expectedVersion": kept["version"]});
    call(&mut tour, "todos.rules.configure", none);
    let stamp = now.timestamp().as_second();
    let (soon, later) = (
        format!("Prepare the launch notes {stamp}"),
        format!("Water the plants {stamp}"),
    );
    let month = jiff::Span::new().days(30);
    let far = now.date().saturating_add(month).to_string();
    let today = now.date().to_string();
    let mut make = |title: &str, due: &str| {
        let made = json!({"title": title, "due": due});
        call(&mut tour, "todos.item.create", made)["id"].clone()
    };
    let (item, other) = (make(&soon, &today), make(&later, &far));

    go(&mut tour, "tasks");
    tour.wait("rules");
    tour.click("rules");
    tour.wait("rule weeklyPlan off");
    tour.click("rule organizedMeeting off");
    tour.wait("rule organizedMeeting on");
    let kept = call(&mut tour, "todos.rules.settings", json!({}));
    assert_eq!(kept["enabled"], json!(["organizedMeeting"]));
    tour.shot("chosen");

    tour.click(&format!("item {soon}"));
    tour.wait("suggest");
    tour.shot("assistant");
    tour.click("suggest");
    tour.wait("offer");
    tour.shot("offer");
    let read = |tour: &mut Tour| call(tour, "todos.item.get", json!({"item": item}));
    assert!(read(&mut tour)["planned"].is_null(), "only offered");
    tour.click("accept-offer");
    tour.wait("by weeklyPlan");
    let planned = read(&mut tour);
    assert!(planned["planned"]["start"].is_string(), "{planned}");
    assert_eq!(planned["ruleChanges"][0]["rule"], "weeklyPlan");
    tour.wait(&format!("plan {soon}"));
    tour.shot("planned");
    tour.click("undo weeklyPlan");
    tour.wait_gone("by weeklyPlan");
    assert!(read(&mut tour)["planned"].is_null(), "taken back");
    tour.shot("undone");

    // What is due in a month is not planned this week.
    let there = Route::of(["tasks", "item", other.as_str().unwrap_or_default()]);
    tour.update(|window, cx| open(there, window, cx));
    tour.wait_gone("undo weeklyPlan");
    tour.wait("suggest");
    tour.click("suggest");
    tour.wait("no-offer");
    tour.shot("no-offer");

    if let Ok(title) = std::env::var("OWS_TOUR_MEETING") {
        meeting(&mut tour, &title);
    }

    // An administrator rules one out: it can be given up, and not be chosen again.
    let limit = "todos.allowPersonalTaskRules";
    let allow = |tour: &mut Tour, rules: Value| {
        let past = call(tour, "admin.setting.history", json!({"key": limit}));
        let past = past.as_array().into_iter().flatten();
        let version = past.filter_map(|one| one["version"].as_i64()).max();
        let version = version.unwrap_or(0);
        let change = json!({"key": limit, "expectedVersion": version, "value": rules});
        call(tour, "admin.setting.change", change);
    };
    allow(&mut tour, json!(["weeklyPlan"]));
    // What was said of the to-do lies over the foot of the lists for a moment.
    tour.wait_gone("toast");
    tour.click("rule organizedMeeting on");
    // The reason stands under it now, which may take it out of sight.
    tour.pass(std::time::Duration::from_millis(500));
    tour.scroll("rules", 900.);
    tour.wait("rule organizedMeeting off");
    let kept = call(&mut tour, "todos.rules.settings", json!({}));
    assert_eq!(kept["allowed"], json!(["weeklyPlan"]));
    assert_eq!(kept["enabled"], json!([]));
    tour.shot("limited");
    allow(&mut tour, json!(["weeklyPlan", "organizedMeeting"]));
    for item in [item.clone(), other] {
        call(&mut tour, "todos.item.delete", json!({"item": item}));
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn rules_light_in_chinese() {
    rules("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn rules_dark_in_english() {
    rules("slack.emerald:dark", Language::English);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn projects_light_in_chinese() {
    projects("clear:light", Language::Chinese, "one");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn projects_dark_in_english() {
    projects("slack.emerald:dark", Language::English, "two");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_chinese() {
    walk("clear:light", Language::Chinese, "one");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_english() {
    walk("slack.emerald:dark", Language::English, "two");
}
