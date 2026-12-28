//! The whole client, looked at: every app of the rail in one window, and the ways from one to another.
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-desktop --test tour -- --ignored`.

#[path = "../src/apps.rs"]
mod apps;

use ows_shell::testing::tour;
use ows_ui::{Language, Workspace, tour::Tour};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};

fn all(look: &str, language: Language, size: (f32, f32)) -> Option<Tour> {
    let mut tour = tour("client", look, language, size, apps::all())?;
    tour.wait("online");
    Some(tour)
}

/// What an app reads when it opens is there.
fn read(tour: &mut Tour) {
    tour.pass(Duration::from_millis(400));
    tour.wait_gone("waiting");
    tour.pass(Duration::from_millis(200));
}

/// Opens every app of "All apps". They are many, so each of the `of` tests takes its part of them.
fn every_app(look: &str, language: Language, part: usize, of: usize) {
    let Some(mut tour) = all(look, language, (1320., 860.)) else {
        return;
    };
    tour.click("app all");
    if part == 0 {
        tour.shot("all");
    }
    for id in cards(&mut tour).into_iter().skip(part).step_by(of) {
        tour.click("app all");
        tour.click(&format!("card {id}"));
        read(&mut tour);
        tour.shot(&id);
    }
}

/// The apps of "All apps".
fn cards(tour: &mut Tour) -> Vec<String> {
    let names = tour.names();
    let ids = names.iter().filter_map(|name| name.strip_prefix("card "));
    // It is the page's alone, and opens there.
    ids.filter(|id| *id != "admin").map(str::to_owned).collect()
}

/// Every app in a window of its own, beside the client's. What it leads to within itself stays in that window.
fn every_app_apart(look: &str, language: Language, part: usize, of: usize) {
    let Some(mut tour) = all(look, language, (1320., 860.)) else {
        return;
    };
    tour.click("app all");
    let ids = cards(&mut tour);
    for id in ids.into_iter().skip(part).step_by(of) {
        tour.right_click(&format!("card {id}"));
        tour.click("rail-apart");
        tour.turn_to(1);
        read(&mut tour);
        assert!(!tour.sees("app all"), "{id} has a rail in its window");
        tour.shot(&format!("apart-{id}"));
        tour.keys("secondary-w");
        tour.turn_to(0);
        tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
    }
}

/// The ways from one app to another.
fn ways(look: &str, language: Language) {
    let Some(mut tour) = all(look, language, (1320., 860.)) else {
        return;
    };
    tour.click("app all");
    tour.click("card tasks");
    read(&mut tour);
    tour.click("back");
    read(&mut tour);
    tour.shot("back");
    tour.click("forward");
    read(&mut tour);

    // A search result and a notice lead into the app that has the thing.
    for word in ["Globex renewal", "Team handbook", "Grace"] {
        tour.click("find");
        tour.wait("search-all");
        tour.write(word);
        let found = first(&mut tour, "found ", word);
        tour.click(&found);
        tour.wait_gone("search-all");
        read(&mut tour);
        tour.shot(&format!("found-{}", word.to_lowercase().replace(' ', "-")));
    }
    tour.click("bell");
    tour.wait("notices");
    let notice = first(&mut tour, "notice ", "");
    tour.click(&notice);
    tour.wait_gone("notices");
    read(&mut tour);
    tour.shot("noticed");
}

/// The assistant beside an app says what it can do there, and answers a question of that app from it alone.
fn helps(look: &str, language: Language) {
    let Some(mut tour) = all(look, language, (1320., 860.)) else {
        return;
    };
    for (app, own) in [
        ("tasks", "openTasks"),
        ("calendar", "todayEvents"),
        ("approvals", "waitingApprovals"),
        ("projects", "projectOverview"),
        ("drive", "recentFiles"),
        ("contacts", "appHelp"),
        ("workbench", "priorities"),
    ] {
        tour.click("app all");
        tour.click(&format!("card {app}"));
        read(&mut tour);
        if !tour.sees("beside-close") {
            tour.click("beside copilot");
        }
        tour.wait(&format!("suggest {own}"));
        read(&mut tour);
        tour.shot(&format!("helps-{app}"));
    }
    tour.click("suggest recentFiles");
    tour.wait("copy-answer");
    read(&mut tour);
    tour.shot("helps-answer");
    // A question in the person's own words says which app it comes from: in Groups their groups are what is looked up.
    tour.click("app all");
    tour.click("card groups");
    read(&mut tour);
    tour.click("beside-new");
    tour.click("field");
    tour.write(if language == Language::Chinese {
        "\u{5217}\u{51fa}\u{6211}\u{7684}\u{7fa4}\u{7ec4}"
    } else {
        "List my groups"
    });
    tour.click("send");
    tour.wait("copy-answer");
    read(&mut tour);
    tour.shot("helps-groups");
}

/// Studio beside a conversation: what a flow could do, the person's own, and what one did that was started there.
fn studio(look: &str, language: Language) {
    let Some(mut tour) = all(look, language, (1320., 860.)) else {
        return;
    };
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    let ask = |id: &str, input: Value| {
        let answer = api.call_value(id, &input);
        answer.unwrap_or_else(|error| panic!("{id}: {error:?}"))
    };
    let now = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let name = format!("Weekly figures {now}");
    let definition = json!({
        "document": {
            "dsl": "1.0.0", "namespace": "default", "name": "tour", "version": "1.0.0", "title": name,
        },
        "do": [{ "note": { "set": { "note": 1 } } }],
    });
    let flow = json!({ "name": name, "definition": definition });
    let flow = ask("automation.flow.create", flow)["id"].clone();
    let made = ask("automation.flow.get", json!({ "id": flow }));
    let on = json!({ "id": flow, "revision": made["draftRevision"] });
    ask("automation.flow.turnon", on);

    tour.click("app mail");
    read(&mut tour);
    assert!(
        !tour.sees("beside flows"),
        "it is beside a conversation only"
    );
    tour.click("app chat");
    read(&mut tour);
    tour.click("beside flows");
    tour.wait("panel discover");
    read(&mut tour);
    tour.shot("studio-discover");
    tour.click("panel mine");
    let run = format!("run {name}");
    tour.bring(&run);
    read(&mut tour);
    tour.shot("studio-mine");
    // What was started here goes on here: the conversation stays open beside it.
    tour.click(&run);
    tour.click("confirm");
    tour.wait_gone("confirm");
    let ran = first(&mut tour, "run ", &name);
    read(&mut tour);
    tour.shot("studio-activity");
    tour.click(&ran);
    read(&mut tour);
    tour.shot("studio-run");
    tour.click("back");
    read(&mut tour);
    if !tour.sees("beside-close") {
        tour.click("beside flows");
    }
    tour.click("panel mine");
    tour.bring("panel-open");
    tour.click("panel-open");
    read(&mut tour);
    // The app itself has no panel of it.
    assert!(!tour.sees("beside-close"));
    tour.shot("studio-whole");
    ask("automation.flow.turnoff", json!({ "id": flow }));
    ask("automation.flow.delete", json!({ "id": flow }));
}

/// The rail as wide as the person wants it: icons alone, a name under each, a name beside each. And the agents' star,
/// which opens the assistant beside any app and takes its whole page back to the side.
fn rail(look: &str, language: Language) {
    let Some(mut tour) = all(look, language, (1320., 860.)) else {
        return;
    };
    read(&mut tour);
    let wide = |tour: &mut Tour| f32::from(tour.wait("app chat").size.width);
    assert_eq!(wide(&mut tour), 66.);
    tour.shot("rail-under");
    let draw = |tour: &mut Tour, by: f32| {
        tour.take_up("rail-edge");
        tour.carry_by(by, 0.);
        tour.let_go();
        tour.hover("find");
    };
    draw(&mut tour, 110.);
    assert!(wide(&mut tour) > 150., "{}", wide(&mut tour));
    tour.shot("rail-beside");
    draw(&mut tour, 900.);
    assert_eq!(wide(&mut tour), 224.);
    tour.click("me");
    tour.wait("account-leave");
    tour.shot("rail-widest-account");
    tour.keys("escape");
    draw(&mut tour, -600.);
    assert_eq!(wide(&mut tour), 36.);
    tour.hover("app calendar");
    tour.pass(Duration::from_millis(900));
    tour.shot("rail-icons");
    // The arrows move it too, and two clicks take it back.
    tour.click("rail-edge");
    tour.keys("right");
    assert!(wide(&mut tour) > 50.);
    tour.double_click("rail-edge");
    assert_eq!(wide(&mut tour), 66.);

    // An app is put on the rail, carried to the head of it, and all is as it was at first.
    tour.click("app all");
    tour.right_click("card tasks");
    tour.click("rail-put");
    tour.wait("app tasks");
    tour.hover("card tasks");
    tour.shot("rail-pin");
    tour.take_up("app tasks");
    let up = tour.wait("app chat").origin.y - tour.wait("app tasks").origin.y;
    tour.carry_by(0., f32::from(up));
    tour.shot("rail-carried");
    tour.let_go();
    assert!(tour.wait("app tasks").origin.y < tour.wait("app chat").origin.y);
    tour.right_click("app tasks");
    tour.wait("rail-reset");
    tour.shot("rail-menu");
    tour.click("rail-reset");
    tour.wait_gone("app tasks");

    // The star is there on every page.
    for place in ["app calendar", "app settings", "app all"] {
        tour.click(place);
        tour.wait("beside copilot");
    }
    tour.click("app calendar");
    read(&mut tour);
    tour.click("beside copilot");
    read(&mut tour);
    tour.shot("star-open");
    tour.click("app all");
    tour.click("card copilot");
    read(&mut tour);
    // The page of the assistant shows the same as the panel, and more: its own button makes it small again.
    assert!(!tour.sees("beside copilot"));
    tour.shot("star-whole");
    tour.click("dock");
    tour.wait("beside copilot");
    read(&mut tour);
    tour.shot("star-back");
}

/// The first thing on the screen whose name begins like this and holds the word, once there is one.
fn first(tour: &mut Tour, begin: &str, word: &str) -> String {
    let mut names = Vec::new();
    for _ in 0..100 {
        names = tour.names();
        if let Some(name) = names
            .iter()
            .find(|name| name.starts_with(begin) && name.contains(word))
        {
            return name.clone();
        }
        tour.pass(Duration::from_millis(80));
    }
    panic!("no {begin}… is on the screen; there are {names:?}");
}

/// The Workbench with the widgets of every app: the person's own desk, each widget in each of its sizes, and each
/// template. Nothing is kept.
fn whole_desk(look: &str, language: Language) {
    let Some(mut tour) = all(look, language, (1320., 1000.)) else {
        return;
    };
    tour.click("app workbench");
    tour.wait("edit-layout");
    tour.pass(Duration::from_secs(3));
    tour.shot("desk");
    tour.scroll("desk", 4000.);
    tour.shot("desk-further");
    tour.scroll("desk", -4000.);
    tour.click("edit-layout");
    tour.click("desk-add");
    tour.wait("stage");
    let names = tour.names();
    let widgets: Vec<_> = names
        .iter()
        .filter(|name| name.starts_with("widget "))
        .collect();
    assert!(widgets.len() > 9, "every app brings its own: {widgets:?}");
    for widget in widgets {
        tour.click(widget);
        let names = tour.names();
        for size in names.iter().filter(|name| name.starts_with("size ")) {
            tour.click(size);
            tour.pass(Duration::from_millis(500));
            let widget = widget.trim_start_matches("widget ").replace('.', "-");
            tour.shot(&format!("{widget}-{}", size.trim_start_matches("size ")));
        }
    }
    tour.keys("escape");
    tour.wait_gone("stage");
    tour.click("desk-looks");
    tour.wait("scene");
    tour.click("backdrop fjord");
    for template in [
        "everyday", "lead", "project", "people", "week", "maker", "quiet",
    ] {
        let name = format!("template {template}");
        if !tour.names().contains(&name) {
            tour.scroll("template week", 900.);
        }
        tour.click(&name);
        tour.pass(Duration::from_millis(700));
        tour.shot(&format!("template-{template}"));
    }
    tour.keys("escape");
    tour.wait_gone("scene");
    tour.click("edit-layout");
    for (name, width) in [("narrow", 900.), ("wide", 1720.)] {
        tour.resize(width, 1000.);
        tour.pass(Duration::from_secs(1));
        tour.shot(&format!("desk-{name}"));
    }
}

const LIGHT: (&str, Language) = ("clear:light", Language::Chinese);
const DARK: (&str, Language) = ("slack.emerald:dark", Language::English);

macro_rules! tours {
    ($($name:ident: $act:expr;)*) => {$(
        #[test]
        #[ignore = "needs a workspace that runs"]
        fn $name() {
            $act
        }
    )*};
}
tours! {
    apps_light_1: every_app(LIGHT.0, LIGHT.1, 0, 3);
    apps_light_2: every_app(LIGHT.0, LIGHT.1, 1, 3);
    apps_light_3: every_app(LIGHT.0, LIGHT.1, 2, 3);
    apps_dark_1: every_app(DARK.0, DARK.1, 0, 3);
    apps_dark_2: every_app(DARK.0, DARK.1, 1, 3);
    apps_dark_3: every_app(DARK.0, DARK.1, 2, 3);
    apart_light_1: every_app_apart(LIGHT.0, LIGHT.1, 0, 2);
    apart_light_2: every_app_apart(LIGHT.0, LIGHT.1, 1, 2);
    apart_dark_1: every_app_apart(DARK.0, DARK.1, 0, 2);
    apart_dark_2: every_app_apart(DARK.0, DARK.1, 1, 2);
    ways_light: ways(LIGHT.0, LIGHT.1);
    ways_dark: ways(DARK.0, DARK.1);
    helps_light: helps(LIGHT.0, LIGHT.1);
    helps_dark: helps(DARK.0, DARK.1);
    desk_light: whole_desk(LIGHT.0, LIGHT.1);
    desk_dark: whole_desk(DARK.0, DARK.1);
    desk_as_the_page: whole_desk("slack:light", Language::English);
    studio_light: studio(LIGHT.0, LIGHT.1);
    studio_dark: studio(DARK.0, DARK.1);
    rail_light: rail(LIGHT.0, LIGHT.1);
    rail_dark: rail("slack.plum:dark", DARK.1);
}
