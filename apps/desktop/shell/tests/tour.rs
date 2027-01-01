//! The shell, looked at: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-shell --test tour -- --ignored`.

#[path = "tour/feedback.rs"]
mod feedback;
#[path = "tour/organization.rs"]
mod organization;

use gpui::{App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use ows_client::gate;
use ows_shell::{
    testing::{
        shell,
        system::{Allowed, with_system},
        tour,
    },
    updates::{State, Updates},
};
use ows_ui::{
    Entry, Language, Named, Page, Route, Words, Workspace,
    beside::{self, Beside},
    inside::{self, Inside},
    said::{Kind, Said},
    tour::Tour,
    workspace::UNSENT,
};
use serde_json::{Value, json};

/// A place that says its name and the last address it was led to, as an app and as a panel.
struct Plain(&'static str, String);
impl Page for Plain {
    fn create(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.1.insert_str(0, "new ");
        cx.notify();
    }

    fn go(&mut self, route: &Route, _: &mut Window, cx: &mut Context<Self>) {
        self.1 = route.path.join("/");
        cx.notify();
    }
}
impl Render for Plain {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = format!("{} {}", self.0, self.1);
        div()
            .relative()
            .size_full()
            .p(px(16.))
            .child(name.clone())
            .named(name)
    }
}
fn plain() -> Entry {
    Entry {
        id: "plain",
        name: "shell.settings",
        module: "chat",
        routes: &["plain"],
        pinned: true,
        page: |_, cx| Box::new(cx.new(|_| Plain("app", String::new()))),
    }
}

#[test]
fn the_shell_offers_only_running_services_enabled_for_the_organization() {
    use ows_shell::testing::{Says, tour_at};

    let missing = ows_client::testing::answer("404 Not Found", "", "");
    let (address, _requests) = ows_client::testing::workspace(vec![missing; 32]);
    let says = Says::to(&address.unencrypted().to_string(), "session=modules");
    says.say(
        "/workspace-api/session",
        Some(json!({"principal":{"user":{"id":"person"}}})),
    );
    says.answer("localization.preferences.get", json!({}));
    says.answer("notifications.notification.count", json!({"unread": 0}));
    says.answer(
        "workspace.module.list",
        json!([
            {"id":"todos","state":"running","on":true},
            {"id":"chat","state":"not_loaded","on":true},
            {"id":"meet","state":"planned","on":true},
            {"id":"notifications","state":"running","on":false}
        ]),
    );
    let app = |id, module, routes| Entry {
        id,
        module,
        routes,
        pinned: false,
        ..plain()
    };
    let mut tour = tour_at(
        &says.address,
        "session=modules",
        "modules",
        "google:light",
        Language::English,
        (1040., 760.),
        vec![
            plain(),
            app("tasks", "todos", &["tasks"]),
            app("meet", "meet", &["meet"]),
        ],
    );
    tour.wait("card tasks");
    assert!(!tour.sees("card plain"));
    assert!(!tour.sees("card meet"));
    assert!(!tour.sees("bell"));
    tour.click("card tasks");
    tour.wait("app tasks");
    tour.update(|window, cx| {
        ows_ui::open(Route::of(["calendar", "tasks", "item", "one"]), window, cx);
    });
    tour.wait("app tasks/item/one");
    assert!(says.heard("notifications.notification.count").is_empty());

    let change = |tour: &mut Tour, modules: Value| {
        says.answer("workspace.module.list", modules);
        tour.update(|_, cx| {
            Workspace::hub(cx).update(cx, |_, cx| cx.emit(ows_ui::workspace::ServicesChanged));
        });
    };
    let reads = || says.heard("workspace.module.list").len();
    let before = reads();
    change(&mut tour, json!({"unreadable":true}));
    tour.until("the retry", |_| (reads() >= before + 2).then_some(()));
    assert!(tour.sees("app tasks/item/one"));
    // Adding an earlier entry must not move the current page to the wrong app.
    change(
        &mut tour,
        json!([
            {"id":"chat","state":"running"},
            {"id":"todos","state":"running"},
            {"id":"notifications","state":"running"}
        ]),
    );
    tour.wait("bell");
    assert!(tour.sees("app tasks/item/one"));
    change(
        &mut tour,
        json!([
            {"id":"chat","state":"running"},
            {"id":"todos","state":"running","on":false}
        ]),
    );
    tour.wait_gone("bell");
    tour.wait("card plain");
    assert!(!tour.sees("card tasks"));
    change(&mut tour, json!([{"id":"todos","state":"running"}]));
    tour.wait_gone("card plain");
    tour.wait("card tasks");
    tour.click("card tasks");
    tour.wait("app tasks");
}

/// The panel stays beside whatever is open, is drawn wider, gives way where there is no room, and closes.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_panel_beside_the_apps() {
    beside::add(Beside {
        id: "helper",
        name: |cx| cx.text("shell.settings"),
        face: |_, _| None,
        whole: |place| place.part(0) == Some("helper"),
        module: "chat",
        page: |_, cx| Box::new(cx.new(|_| Plain("panel", String::new()))),
    });
    let look = "clear:light";
    let entries = vec![plain()];
    let Some(mut tour) = tour("beside", look, Language::English, (1400., 800.), entries) else {
        return;
    };
    let app = tour.wait("app plain");
    assert!(!tour.sees("panel helper"));
    tour.click("beside helper");
    let panel = tour.wait("panel helper");
    let beside = tour.wait("app plain");
    assert!(beside.right() < panel.left(), "{beside:?} {panel:?}");
    assert!(beside.size.width < app.size.width);
    tour.shot("open");

    // An app asks it something, and it knows where the person is.
    let at = tour.update(|window, cx| {
        beside::ask(Route::of(["helper", "one"]), window, cx);
        Workspace::at(cx).and_then(|at| at.part(0).map(str::to_owned))
    });
    assert_eq!(at.as_deref(), Some("plain"));
    tour.wait("panel helper/one");

    // It stays as it is while the person goes elsewhere.
    tour.update(|window, cx| ows_ui::open(Route::of(["settings", "personal"]), window, cx));
    tour.wait("settings personal");
    tour.wait("panel helper/one");
    tour.update(|window, cx| ows_ui::open(Route::of(["plain"]), window, cx));
    tour.wait("app plain");

    // Drawn wider, and back with two clicks.
    let before = tour.wait("panel helper/one").size.width;
    tour.take_up("beside-grip");
    tour.carry_by(-120., 0.);
    tour.let_go();
    let wider = tour.wait("panel helper/one").size.width;
    assert!(
        f32::from((wider - before - px(120.)).abs()) < 12.,
        "{before:?} {wider:?}"
    );
    tour.double_click("beside-grip");
    assert_eq!(tour.wait("panel helper/one").size.width, before);

    // Where both have no room it lies over the app.
    tour.resize(860., 700.);
    let panel = tour.wait("panel helper/one");
    let under = tour.wait("app plain");
    assert!(under.right() > panel.left(), "{under:?} {panel:?}");
    tour.shot("narrow");

    // Escape closes it from inside, and its button from anywhere.
    tour.click("panel helper/one");
    tour.keys("escape");
    tour.wait_gone("panel helper/one");
    tour.click("beside helper");
    tour.wait("panel helper/one");
    tour.click("beside helper");
    tour.wait_gone("panel helper/one");
}

/// The app of the notices draws what opens under the bell. This stands in for it.
fn under_the_bell() {
    inside::add(Inside {
        app: "shell",
        id: "bell",
        page: |_, cx| Box::new(cx.new(|_| Plain("bell's", "list".into()))),
    });
}

fn walk(look: &str, language: Language) {
    under_the_bell();
    let Some(mut tour) = tour("shell", look, language, (1180., 760.), vec![]) else {
        return;
    };
    tour.wait("online");
    tour.click("bell");
    tour.wait("notices");
    tour.wait("bell's list");
    tour.shot("notices");
    // It leaves for the page, which this shell has no app for: the list closes, and the address is the browser's.
    tour.update(|window, cx| ows_ui::open(Route::of(["notifications"]), window, cx));
    tour.wait_gone("notices");
    let gone = tour.opened();
    assert!(
        gone.iter().any(|at| at.ends_with("/notifications")),
        "{gone:?}"
    );
    tour.click("find");
    tour.wait("search-all");
    tour.write("globex");
    tour.wait("found Globex renewal · Demo");
    tour.shot("search");
    // The first takes the words, the second the search.
    tour.keys("escape");
    tour.keys("escape");
    tour.wait_gone("search-all");
    tour.click("me");
    tour.wait("account-quiet");
    tour.shot("account-menu");
    tour.click("account-quiet");
    tour.wait("quiet");
    tour.shot("quiet");
    tour.keys("escape");
    tour.wait_gone("quiet");
    // Light or dark is chosen in the menu, which stays open for a look at the other.
    let (now, other) = match look.ends_with(":dark") {
        true => ("dark", "light"),
        false => ("light", "dark"),
    };
    tour.click("me");
    tour.wait("account-leave");
    tour.click(&format!("account shell.look.{other}"));
    tour.shot("account-menu-other");
    tour.click(&format!("account shell.look.{now}"));
    tour.keys("escape");
    tour.wait_gone("account-leave");
    // What the person writes about the product: looked at, and not sent.
    tour.click("me");
    tour.wait("account-leave");
    tour.click("account-feedback");
    tour.wait("feedback-cancel");
    tour.click("summary");
    tour.write("The list of rooms jumps");
    tour.shot("feedback");
    tour.click("feedback-cancel");
    tour.wait_gone("feedback-cancel");
    // By the keys alone: the person, what disturbs them, what they have not set up yet, the settings.
    tour.click("me");
    tour.wait("account-leave");
    tour.keys("down down down");
    tour.pass(std::time::Duration::from_millis(900));
    if tour.sees("account-first-time") {
        tour.keys("down");
    }
    tour.keys("enter");
    tour.wait("save-profile");
    tour.shot("personal");
    sign(&mut tour);
    // The longest name of a mode is that of the system's: chosen, it stays within its card.
    tour.click("shell.look.auto");
    tour.shot("mode");
    tour.click(&format!("shell.look.{now}"));
    tour.click("choose-portrait");
    tour.wait("portrait 2");
    tour.shot("portraits");
    tour.click("choose-portrait");
    tour.wait_gone("portrait 2");
    tour.click("settings language");
    tour.wait("save-region");
    tour.shot("language");
    tour.click("settings notices");
    tour.shot("notices-settings");
    tour.click("settings computer");
    tour.wait("kept");
    tour.shot("computer");
    if gate::OFFERED {
        documents(&mut tour);
    }
    // Making room takes what can be read again, and leaves what the person has not sent yet.
    let held = |tour: &mut Tour| tour.update(|_, cx| Workspace::of(cx).store.held());
    let before = held(&mut tour);
    assert!(before > 0);
    let unsent = format!("{UNSENT}tour");
    tour.update(|_, cx| Workspace::of(cx).keep_own(&unsent, &"a letter"));
    tour.click("clear kept");
    tour.until("room", |cx| {
        (Workspace::of(cx).store.held() < before / 2).then_some(())
    });
    assert!(tour.update(|_, cx| Workspace::of(cx).is_waiting()));
    tour.wait("kept");
    tour.shot("computer-cleared");
    for (name, state) in [
        ("update-never", State::Never),
        (
            "update-fetching",
            State::Fetching {
                version: "0.3.0".into(),
                part: 42,
            },
        ),
        ("update-failed", State::Failed("shell.update.altered")),
        (
            "update-ready",
            State::Ready {
                version: "0.3.0".into(),
                package: "nowhere".into(),
            },
        ),
    ] {
        tour.update(move |_, cx| Updates::pretend(state, cx));
        tour.shot(name);
    }
    tour.click("sign-out");
    tour.wait("confirm");
    tour.shot("sign-out");
    tour.click("cancel");
    tour.wait_gone("confirm");
    // Whoever has nothing waiting is not warned.
    tour.update(|_, cx| Workspace::of(cx).drop_own(&unsent));
    tour.click("sign-out");
    tour.wait("confirm");
    tour.shot("sign-out-sent");
    tour.click("cancel");
    tour.wait_gone("confirm");
}

/// Whether documents are edited without a network, and stay here for it. Off, those that are here go at once.
fn documents(tour: &mut Tour) {
    const HERE: &str = "document trial content";
    let has = |cx: &mut App| {
        let here = Workspace::of(cx);
        let kept = here.store.answer::<String>(&here.account(), HERE);
        (gate::keeps_documents(&here.store), kept.is_some())
    };
    tour.update(|_, cx| {
        let here = Workspace::of(cx);
        here.store.keep(&here.account(), HERE, &"an agenda");
    });
    assert_eq!(tour.update(|_, cx| has(cx)), (true, true));
    tour.click("switch documents");
    tour.until("it is off", |cx| (has(cx) == (false, false)).then_some(()));
    tour.shot("computer-no-documents");
    tour.click("switch documents");
    tour.until("it is on", |cx| has(cx).0.then_some(()));
}

/// A person's line under their name is saved, and taken away again.
fn sign(tour: &mut Tour) {
    let kept = |tour: &mut Tour, line: Option<&'static str>| {
        let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
        tour.until("the line under the name", |_| {
            let who: Value = api.get("/workspace-api/identity/profile").ok()?;
            (who["bio"].as_str().unwrap_or_default() == line.unwrap_or_default()).then_some(())
        });
    };
    for line in [Some("Back on Monday"), None] {
        tour.click("shell.profile.bio");
        tour.keys("cmd-a backspace");
        tour.write(line.unwrap_or_default());
        tour.click("save-profile");
        kept(tour, line);
    }
}

/// What the window says of what the person did, and how the client stands with the system's notifications.
fn told(look: &str, language: Language) {
    let Some(built) = shell(look, language, vec![]) else {
        return;
    };
    let (built, system) = with_system(Allowed::Unasked, built);
    let mut tour = Tour::open("told", look, language, (1180., 760.), built);
    tour.wait("online");
    tour.update(|window, cx| {
        let done = cx.text("shell.copied");
        Said::new(Kind::Done, done).say(window, cx);
        let saved = cx.text("shell.update.failed");
        Said::new(Kind::Problem, saved).say(window, cx);
        let undo = cx.text("shell.notices.allow");
        let moved = cx.text("shell.notices.offer");
        let moved = Said::new(Kind::Note, moved).action(undo, |_, _| ());
        moved.say(window, cx);
    });
    tour.wait("toast-action");
    tour.wait("toast-close");
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("said");
    // Another thing the person does does not take them away.
    tour.click("me");
    tour.wait("account-leave");
    tour.keys("escape");
    tour.wait_gone("account-leave");
    assert!(tour.sees("toast-action") && tour.sees("toast-close"));
    tour.click("toast-action");
    tour.click("toast-close");
    tour.wait_gone("toast-close");

    tour.update(|window, cx| ows_ui::open(Route::of(["settings", "notices"]), window, cx));
    tour.wait("notices allow");
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("unasked");
    system.board().says = Some(Allowed::No);
    tour.click("notices allow");
    tour.pass(std::time::Duration::from_millis(400));
    assert_eq!(system.board().allowed, Some(Allowed::No));
    tour.shot("refused");
    // They turned it on in the system's settings, and come back.
    system.board().allowed = Some(Allowed::Yes);
    tour.update(|_, cx| {
        let system = ows_shell::announce::System::of(cx).expect("it was begun");
        system.update(cx, |system, cx| system.look(cx));
    });
    tour.wait_gone("notices allow");
    tour.shot("allowed");
    // The number on the icon is the bell's, and goes when it is not wanted.
    let bell = tour.until("the number of the bell", |cx| {
        let api = Workspace::of(cx).api.clone();
        let input = serde_json::json!({});
        let count = api.call_value("notifications.notification.count", &input);
        let count = count.ok()?["unread"].as_u64()? as usize;
        (system.board().count == count).then_some(count)
    });
    tour.click("switch number");
    tour.until("the number to go", |_| {
        (system.board().count == 0).then_some(())
    });
    tour.click("switch number");
    tour.until("the number again", |_| {
        (system.board().count == bell).then_some(())
    });
}

#[test]
#[ignore = "needs a workspace that runs"]
fn told_light_in_chinese() {
    told("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn told_dark_in_english() {
    told("clear:dark", Language::English);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_chinese() {
    walk("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_english() {
    walk("slack.plum:dark", Language::English);
}

#[cfg(target_os = "macos")]
fn check_native_menus(tour: &mut Tour) {
    use gpui::OwnedMenuItem;
    use ows_ui::shortcuts::{HEADINGS, Key};

    assert!(!tour.sees("menu-bar"));
    tour.update(|_, cx| {
        let menus = cx.get_menus().expect("native menu bar");
        let headings = menus.iter().map(|menu| menu.name.clone());
        let expected = ["window.title"]
            .into_iter()
            .chain(HEADINGS)
            .map(|id| cx.text(id));
        assert!(headings.eq(expected));
        let labels = |index: usize| {
            menus[index]
                .items
                .iter()
                .map(|item| match item {
                    OwnedMenuItem::Separator => gpui::SharedString::default(),
                    OwnedMenuItem::Submenu(menu) => menu.name.clone(),
                    OwnedMenuItem::SystemMenu(menu) => menu.name.clone(),
                    OwnedMenuItem::Action { name, .. } => name.clone().into(),
                })
                .collect::<Vec<_>>()
        };
        let key = |key: Key| cx.text(key.label());
        assert_eq!(
            labels(0),
            [
                cx.text("shell.menu.about"),
                cx.text("shell.update.look"),
                "".into(),
                key(Key::Settings),
                cx.text("shell.account.workspaces"),
                "".into(),
                cx.text("shell.menu.services"),
                key(Key::Hide),
                key(Key::HideOthers),
                cx.text("shell.menu.showAll"),
                "".into(),
                key(Key::Quit),
            ]
        );
        assert_eq!(
            labels(1),
            [
                key(Key::New),
                cx.text("shell.menu.other"),
                cx.text("shell.menu.open"),
                "".into(),
                key(Key::Close),
                key(Key::Print),
            ]
        );
        assert_eq!(
            labels(6),
            [
                key(Key::Shortcuts),
                key(Key::Help),
                cx.text("shell.feedback"),
            ]
        );
    });
}

fn shortcuts(look: &str, language: Language) {
    use ows_ui::shortcuts::Key;
    let Some(mut tour) = tour("shortcuts", look, language, (1180., 760.), vec![plain()]) else {
        return;
    };
    tour.wait("app plain");
    #[cfg(target_os = "macos")]
    check_native_menus(&mut tour);
    tour.keys(Key::Shortcuts.binding());
    tour.wait("keyboard-shortcuts");
    tour.shot("list");
    tour.keys("escape");
    tour.wait_gone("keyboard-shortcuts");
    for key in [Key::Search, Key::Jump] {
        tour.keys(key.binding());
        tour.wait("search-all");
        tour.keys("escape");
        tour.wait_gone("search-all");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn shortcuts_in_detached_windows_use_their_own_page() {
    use ows_ui::{apart, shortcuts::Key};
    let drive = || Entry {
        id: "drive",
        routes: &["drive", "folder"],
        ..plain()
    };
    let chat = || Entry {
        id: "chat",
        routes: &["chat"],
        ..plain()
    };
    let Some(mut tour) = tour(
        "detached-keys",
        "clear:light",
        Language::English,
        (1180., 760.),
        vec![drive(), chat()],
    ) else {
        return;
    };
    tour.update(|window, cx| ows_ui::open(Route::of(["folder", "A"]), window, cx));
    tour.wait("app folder/A");
    tour.update(|window, cx| {
        apart::open_app(&drive(), Some(Route::of(["folder", "B"])), window, cx);
    });
    tour.turn_to(1);
    tour.wait("app folder/B");
    tour.update(|window, _| window.activate_window());
    tour.keys(Key::New.binding());
    tour.wait("app new folder/B");
    tour.turn_to(0);
    tour.wait("app folder/A");
    tour.update(|window, cx| {
        apart::open_apart(
            Route::of(["chat", "c", "room"]),
            "Conversation",
            apart::Kind::CONVERSATION,
            chat().page,
            window,
            cx,
        );
    });
    tour.turn_to(2);
    tour.wait("app chat/c/room");
    tour.update(|window, _| window.activate_window());
    tour.keys(Key::New.binding());
    tour.wait("app new chat/c/room");
    tour.turn_to(0);
    tour.wait("app folder/A");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn shortcuts_in_chinese() {
    shortcuts("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn shortcuts_in_english() {
    shortcuts("clear:dark", Language::English);
}

#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "needs a workspace that runs"]
fn menus_keep_the_same_inset_and_open_below_the_bar() {
    use gpui_component::WindowExt;
    use ows_ui::shortcuts::Quit;

    struct QuitRequested;
    impl gpui::Global for QuitRequested {}

    let Some(mut tour) = tour(
        "menus",
        "clear:light",
        Language::English,
        (1240., 760.),
        vec![plain()],
    ) else {
        return;
    };
    tour.wait("app plain");
    let bar = tour.wait("menu-bar");
    let file = tour.wait("shell.menu.file");
    let start = tour.update(|window, _| ows_ui::frame::inner(window).left()) + px(8.);
    assert_eq!(bar.left(), start);
    assert_eq!(file.left(), start);
    assert!(!tour.sees("main-menu"));
    tour.click_at(gpui::point(start + px(1.), file.center().y));
    assert!(tour.wait("menu-popup").top() >= bar.bottom());
    assert_eq!(tour.wait("menu-popup").left(), start);
    tour.hover("shell.menu.edit");
    assert_eq!(
        tour.wait("menu-popup").left(),
        tour.wait("shell.menu.edit").left()
    );
    tour.keys("right");
    assert_eq!(
        tour.wait("menu-popup").left(),
        tour.wait("shell.menu.view").left()
    );
    tour.keys("escape");
    tour.wait_gone("menu-popup");

    tour.resize(760., 680.);
    let more = tour.wait("main-menu");
    assert!(!tour.sees("shell.menu.file"));
    assert_eq!(more.left(), start);
    tour.click("main-menu");
    assert!(tour.wait("menu-popup").top() >= more.bottom());
    tour.keys("escape");
    tour.keys("f10");
    assert_eq!(tour.wait("menu-popup").left(), start);
    tour.keys("escape");
    tour.resize(1240., 760.);
    tour.wait("shell.menu.help");
    tour.wait_gone("main-menu");
    tour.keys("f10 left down enter");
    tour.wait("keyboard-shortcuts");
    tour.keys("escape");
    tour.wait_gone("keyboard-shortcuts");
    // Up from the top reaches the last command of Help, then of File.
    tour.keys("f10 left up enter");
    assert!(tour.update(|window, cx| window.has_active_dialog(cx)));
    tour.keys("escape");
    tour.update(|_, cx| {
        cx.on_action(|_: &Quit, cx| cx.set_global(QuitRequested));
    });
    tour.keys("f10 up enter");
    assert!(tour.update(|_, cx| cx.has_global::<QuitRequested>()));
    // Settings follows the three help entries.
    tour.click("shell.menu.help");
    tour.keys("down down down down enter");
    tour.wait("settings personal");
}
