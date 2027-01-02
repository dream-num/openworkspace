//! The client from the address to the workspace and out again, with a person's own browser between: `OWS_TOUR` names a
//! workspace that runs, and `OWS_TOUR_BROWSER` a program that opens the page it is given, signed in, and agrees there.

use super::*;
use gpui::{App, AppContext};
use ows_client::{Client, Known, Session, Unavailable, Vault, testing::Relay};
use ows_computer::Installed;
use ows_shell::testing::system::{Allowed, System, with_system};
use ows_ui::{Language, tour::Tour};
use std::{
    process::Command,
    sync::{Arc, Mutex},
};

#[test]
fn maintenance_keeps_drafts_until_workspace_data_is_erased() {
    let store = Store::in_memory();
    let address = Address::parse("http://127.0.0.1:3480").unwrap();
    let account = format!("{address} user workspace");
    let other = "http://127.0.0.1:34801 user workspace";
    workspaces::opened(
        &store,
        Known {
            address,
            organization: None,
            account: Some("user".into()),
            local: true,
        },
    );
    for key in [account.as_str(), other] {
        store.keep_own(key, "draft", &"unsent");
    }
    for action in [
        Maintenance::Stop,
        Maintenance::Backup(PathBuf::from("backup")),
    ] {
        assert!(after_maintenance(&store, &action).is_none());
        assert!(workspaces::local(&store).is_some());
    }
    assert!(after_maintenance(&store, &Maintenance::Remove { data: false }).is_some());
    assert!(workspaces::local(&store).is_none());
    assert_eq!(
        store.own::<String>(&account, "draft").as_deref(),
        Some("unsent")
    );
    after_maintenance(&store, &Maintenance::Remove { data: true });
    assert!(store.own::<String>(&account, "draft").is_none());
    assert_eq!(
        store.own::<String>(other, "draft").as_deref(),
        Some("unsent")
    );
}

#[derive(Default)]
struct Memory(Mutex<Vec<Session>>);
impl Vault for Memory {
    fn keep(&self, session: &Session) -> Result<(), Unavailable> {
        self.forget(session.address())?;
        self.0.lock().unwrap().push(session.clone());
        Ok(())
    }
    fn kept(&self, address: &Address) -> Result<Option<Session>, Unavailable> {
        let kept = self.0.lock().unwrap();
        Ok(kept.iter().find(|one| one.address() == address).cloned())
    }
    fn forget(&self, address: &Address) -> Result<(), Unavailable> {
        let mut kept = self.0.lock().unwrap();
        kept.retain(|one| one.address() != address);
        Ok(())
    }
}
/// A computer on which the person is signed in.
fn signed_in(session: Session, store: &Store) -> Arc<Memory> {
    let known = Known::new(session.address(), Some(&session));
    workspaces::opened(store, known);
    Arc::new(Memory(Mutex::new(vec![session])))
}

fn open(
    name: &str,
    language: Language,
    vault: &Arc<Memory>,
    store: &Store,
) -> (Tour, Entity<Home>) {
    let (tour, home, _) = open_where(Allowed::Yes, name, language, vault, store);
    (tour, home)
}
pub(crate) fn new_computer(address: &str, cookie: &str, language: Language) -> Tour {
    let address = Address::parse(address).unwrap().unencrypted();
    let store = Store::in_memory();
    let vault = signed_in(ows_client::testing::session(address, cookie), &store);
    open("tray", language, &vault, &store).0
}

/// The same on a computer whose system stands so with the client's notifications.
fn open_where(
    allowed: Allowed,
    name: &str,
    language: Language,
    vault: &Arc<Memory>,
    store: &Store,
) -> (Tour, Entity<Home>, System) {
    crate::texts();
    ows_shell::init();
    let services = Services {
        client: Client::default(),
        vault: vault.clone(),
        store: store.clone(),
        language,
        preset: None,
        device: "Mac".into(),
    };
    let opening = Opening::start(&services);
    let (store, mut home) = (store.clone(), None);
    let made = &mut home;
    let build = move |window: &mut Window, cx: &mut App| {
        ows_shell::keys(cx);
        crate::begin(cx);
        let view = cx.new(|cx| Home::new(services, store, opening, window, cx));
        *made = Some(view.clone());
        view
    };
    let (build, system) = with_system(allowed, build);
    let tour = Tour::open(name, "clear:light", language, (1180., 760.), build);
    (tour, home.unwrap(), system)
}

#[test]
fn changing_workspaces_drops_the_first_opening_before_either_shell_exists() {
    let store = Store::in_memory();
    let (mut tour, home) = open("opening", Language::English, &Arc::default(), &store);
    let (late, pending) = oneshot::channel::<Result<(), CallError>>();
    tour.update(|window, cx| {
        home.update(cx, |home, cx| {
            home.receive(pending, window, cx, |_, _, _, _| {
                panic!("the first workspace answered after the switch")
            });
        });
    });
    let (next, ready) = oneshot::channel();
    next.send(()).unwrap();
    let (done, mut opened) = oneshot::channel();
    tour.update(|window, cx| {
        home.update(cx, |home, cx| {
            assert!(!home.close(None, window, cx));
            home.receive(ready, window, cx, move |_, (), _, _| {
                done.send(()).unwrap();
            });
        });
    });
    assert_eq!(opened.try_recv().unwrap(), Some(()));
    assert!(late.send(Err(CallError::SignedOut)).is_err());
}

#[test]
#[ignore = "needs a workspace that runs, and a browser"]
fn from_the_address_to_the_workspace_and_out() {
    let Ok(address) = std::env::var("OWS_TOUR") else {
        return;
    };
    let browser = std::env::var("OWS_TOUR_BROWSER").expect("OWS_TOUR_BROWSER names a program");
    let (vault, store) = (Arc::<Memory>::default(), Store::in_memory());
    let (mut tour, home) = open("connect", Language::Chinese, &vault, &store);
    tour.click("address");
    tour.shot("1-address");
    tour.write(address.strip_prefix("http://").expect("without encryption"));
    tour.keys("enter");
    let page = tour.until("the browser", |cx| home.read(cx).first_run.read(cx).page());
    tour.shot("2-browser");
    let agreed = Command::new(browser).arg(&page).status().unwrap();
    assert!(agreed.success(), "the browser agrees");
    // What this computer may do is offered once, and can be passed by.
    tour.wait("setup skip");
    tour.shot("3-new-computer");
    tour.click("setup skip");
    tour.wait("online");
    tour.shot("4-workspace");
    assert!(!vault.0.lock().unwrap().is_empty(), "the session is kept");

    // The next start opens the workspace at once, and nobody is asked.
    drop((tour, home));
    let (mut tour, home) = open("connect-again", Language::English, &vault, &store);
    tour.wait("online");
    tour.shot("5-next-start");
    tour.click("me");
    tour.click("account-leave");
    tour.wait("confirm");
    tour.shot("6-sign-out");
    tour.keys("enter");
    tour.wait("sign-in");
    tour.shot("7-signed-out");
    assert!(
        vault.0.lock().unwrap().is_empty(),
        "the computer forgot the session"
    );
    drop(home);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn on_a_new_computer() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    for (language, name) in [(Language::Chinese, "new-zh"), (Language::English, "new-en")] {
        let address = ows_client::Address::parse(&address).unwrap().unencrypted();
        let session = ows_client::testing::session(address, &cookie);
        let store = Store::in_memory();
        let vault = signed_in(session, &store);
        let (mut tour, home, system) = open_where(Allowed::Unasked, name, language, &vault, &store);
        tour.wait("setup skip");
        tour.wait("setup sync");
        tour.wait("setup notices");
        tour.shot("1-offered");
        // The folder is chosen on the page itself, with a way back to the rest.
        tour.click("setup sync");
        tour.wait("begin");
        tour.shot("2-sync-folder");
        tour.click("setup back");
        // What was offered does not come back. The person of the demo met their agent before, so its line has no button.
        tour.click("setup done");
        tour.wait("online");
        tour.update(|window, cx| ows_ui::open(Route::of(["agent", "profile"]), window, cx));
        tour.wait("persona");
        // The system asks once they are done here, and not before.
        assert_eq!(system.board().allowed, Some(Allowed::Yes));
        tour.shot("3-agent");
        assert_eq!(store.choice("computerOffered"), Some(true));
        // A document of the sync folder opens here, and one of another workspace says where it belongs.
        let of =
            |address: &str, id: &str| Arriving::Document(DocumentLink::new(address, id, "slide"));
        let (here, id, called) = tour.update(|_, cx| {
            let api = Workspace::of(cx).api.clone();
            let found = api
                .call_value(
                    "drive.file.search",
                    &serde_json::json!({ "query": "Globex renewal" }),
                )
                .unwrap();
            let files = found["files"].as_array().unwrap();
            // The demo of one day calls it by this name alone, that of another adds a word.
            let is = |file: &&serde_json::Value| {
                let name = file["name"].as_str();
                name.is_some_and(|name| name.starts_with("Globex renewal"))
            };
            let file = files.iter().find(is).expect("the demo's file");
            let word = |of: &str| file[of].as_str().unwrap().to_owned();
            (api.address().to_string(), word("id"), word("name"))
        });
        tour.update(|window, cx| {
            home.update(cx, |home, cx| {
                home.arrive(of("https://other.example", &id), window, cx)
            })
        });
        tour.shot("4-of-another-workspace");
        tour.update(|window, cx| {
            home.update(cx, |home, cx| home.arrive(of(&here, &id), window, cx))
        });
        tour.wait(&format!("name {called}"));
        tour.shot("5-document");
        drop(home);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn without_a_network() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let relay = Relay::to(address.strip_prefix("http://").expect("without encryption"));
    let session = ows_client::testing::session(relay.address.clone(), &cookie);
    let store = Store::in_memory();
    let vault = signed_in(session, &store);
    store.choose("computerOffered", &true);
    let (mut tour, home) = open("offline", Language::English, &vault, &store);
    tour.wait("online");
    tour.click("card tasks");
    tour.wait("list Globex renewal · Demo");
    tour.click("list Globex renewal · Demo");
    tour.shot("1-with-network");

    // The network goes: what is shown stays, and the bar says that it is not connected.
    relay.cut();
    tour.wait("offline");
    assert!(tour.sees("list Globex renewal · Demo"));
    tour.shot("2-network-gone");

    // A start without it shows what was last read.
    drop((tour, home));
    let (mut tour, home) = open("offline-start", Language::Chinese, &vault, &store);
    tour.wait("offline");
    tour.click("card tasks");
    tour.wait("list Globex renewal · Demo");
    tour.shot("3-start");

    // It is back: the client connects by itself.
    relay.mend();
    tour.wait("online");
    tour.pass(std::time::Duration::from_secs(1));
    tour.shot("4-back");
    drop(home);
}

/// The first pages of the apps in the languages of `OWS_LANGUAGES`, or in each that comes from the workspace. None of
/// them may show a text in English for want of a translation.
#[test]
#[ignore = "needs a workspace that runs"]
fn in_every_language() {
    let chosen = std::env::var("OWS_LANGUAGES").ok();
    let is_chosen = |language: &Language| match &chosen {
        Some(tags) => tags.split(' ').any(|tag| tag == language.tag()),
        None => !language.is_brought(),
    };
    for language in Language::ALL.into_iter().filter(is_chosen) {
        let (look, size) = ("clear:light", (1280., 800.));
        let name = format!("speaks-{}", language.tag());
        let all = crate::apps::all();
        let Some(mut tour) = ows_shell::testing::tour(&name, look, language, size, all) else {
            return;
        };
        // The names in a flow are read once Flows is opened, and stand in English for as long as that takes.
        tour.update(|window, cx| ows_ui::open(Route::of(["flows"]), window, cx));
        tour.until("the names", |_| {
            let is_there = language.is_brought() || ows_ui::texts::learned(language, "names");
            is_there.then_some(())
        });
        tour.pass(std::time::Duration::from_millis(500));
        drop(ows_ui::texts::foreign());
        for (place, route) in [
            ("workbench", Route::of(["workbench"])),
            ("chat", Route::of(["chat"])),
            ("calendar", Route::of(["calendar"])),
            ("todos", Route::of(["tasks"])),
            ("drive", Route::of(["drive"])),
            ("mail", Route::of(["mail"])),
            ("approvals", Route::of(["approvals"])),
            ("projects", Route::of(["projects"])),
            ("forms", Route::of(["forms"])),
            ("sites", Route::of(["sites"])),
            ("studio", Route::of(["flows"])),
            ("library", Route::of(["flows", "catalog"])),
            ("secretary", Route::of(["copilot"])),
            ("sheets", Route::of(["sheet"])),
            ("contacts", Route::of(["contacts"])),
            ("agents", Route::of(["agents"])),
            ("settings", Route::of(["settings", "language"])),
        ] {
            tour.update(|window, cx| ows_ui::open(route, window, cx));
            tour.pass(std::time::Duration::from_millis(1200));
            tour.shot(place);
        }
        // Beside the assistant there is little room for what a setting says and its control.
        let ask = Route::of(["copilot"]);
        tour.update(|window, cx| ows_ui::beside::ask(ask, window, cx));
        tour.resize(1080., 760.);
        tour.pass(std::time::Duration::from_millis(1200));
        tour.shot("settings-narrow");
        tour.click("app all");
        tour.pass(std::time::Duration::from_millis(500));
        tour.shot("all-apps");
        let mut foreign = ows_ui::texts::foreign();
        // The words of the old templates, which a small picture of a file is drawn from, are in the client's own
        // languages alone.
        foreign.retain(|id| !id.starts_with("office.sample."));
        assert!(foreign.is_empty(), "{language:?} lacks {foreign:?}");
    }
}

/// A language that the client does not bring along comes from the workspace, and stays when the network goes.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_language_comes_from_the_workspace() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let relay = Relay::to(address.strip_prefix("http://").expect("without encryption"));
    let session = ows_client::testing::session(relay.address.clone(), &cookie);
    let store = Store::in_memory();
    // Nobody chose a language, whatever a walk that stopped on its way left.
    let client = ows_client::Client::default();
    let api = ows_client::Api::new(&client, relay.address.clone(), Some(&session), "en-US");
    let mine = api.call_value("localization.preferences.get", &serde_json::json!({}));
    let locale = &mine.expect("the workspace answers")["preferences"]["uiLocale"];
    if !locale["own"].is_null() {
        let version = &locale["version"];
        let choice = serde_json::json!({ "expectedVersions": { "uiLocale": version } });
        api.call_value("localization.preferences.reset", &choice)
            .expect("a choice can be given back");
    }
    let vault = signed_in(session, &store);
    store.choose("computerOffered", &true);
    let (mut tour, home) = open("language", Language::English, &vault, &store);
    tour.wait("online");
    let settings = |tour: &mut Tour| {
        let place = Route::of(["settings", "language"]);
        tour.update(|window, cx| ows_ui::open(place, window, cx));
        tour.wait("save-region");
    };
    settings(&mut tour);
    tour.click("language");
    tour.shot("1-all-languages");
    tour.click(&format!("choose {}", Language::Japanese.name()));

    // Nothing answers: everything stays as it is, and the person can try again.
    relay.cut();
    tour.wait("offline");
    tour.click("save-region");
    tour.wait("language-again");
    assert_eq!(tour.update(|_, cx| cx.language()), Language::English);
    tour.shot("2-not-to-be-had");
    relay.mend();
    tour.wait("online");
    tour.click("language-again");
    tour.until("Japanese", |cx| {
        (cx.language() == Language::Japanese).then_some(())
    });
    tour.wait("save-region");
    tour.shot("3-japanese");

    // It was kept on this computer: a start without a network speaks it.
    relay.cut();
    drop((tour, home));
    let (mut tour, home) = open("language-kept", Language::English, &vault, &store);
    tour.wait("offline");
    assert_eq!(tour.update(|_, cx| cx.language()), Language::Japanese);
    tour.shot("4-without-a-network");
    relay.mend();
    tour.wait("online");
    settings(&mut tour);
    tour.click("inherit uiLocale");
    tour.until("English", |cx| {
        (cx.language() == Language::English).then_some(())
    });
    drop(home);
}

/// Someone who belongs to two organizations, or to one while another invites them. They end where they began.
#[test]
#[ignore = "needs a person of two organizations"]
fn to_another_organization_and_back() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let address = ows_client::Address::parse(&address).unwrap().unencrypted();
    let session = ows_client::testing::session(address, &cookie);
    let store = Store::in_memory();
    let vault = signed_in(session, &store);
    store.choose("computerOffered", &true);
    let (mut tour, home) = open("organizations", Language::Chinese, &vault, &store);
    let here = |tour: &mut Tour| {
        tour.wait("online");
        let here = tour.update(|_, cx| Workspace::of(cx).me.workspace.clone());
        here.expect("an organization").id
    };
    let first = here(&mut tour);
    let menu = |tour: &mut Tour| {
        tour.click("me");
        tour.wait("account-leave");
        tour.pass(Duration::from_millis(800));
    };
    menu(&mut tour);
    tour.shot("1-menu");
    if tour.sees("account-join") {
        tour.click("account-join");
    } else {
        let names = tour.names();
        let other = names
            .iter()
            .find(|name| name.starts_with("account organization "));
        tour.click(&other.expect("another organization").clone());
    }
    tour.wait_gone("account-leave");
    tour.pass(Duration::from_secs(2));
    let second = here(&mut tour);
    assert_ne!(first, second);
    menu(&mut tour);
    tour.shot("2-there");
    tour.click(&format!("account organization {first}"));
    tour.wait_gone("account-leave");
    tour.pass(Duration::from_secs(2));
    assert_eq!(here(&mut tour), first);
    menu(&mut tour);
    assert!(tour.sees(&format!("account organization {second}")));
    tour.shot("3-back");
    drop(home);
}

/// The client that came back says so before anything else opens.
#[test]
#[ignore = "needs a workspace that runs"]
fn it_comes_back() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let folder = std::env::temp_dir().join(format!("ows-came-back-{}", std::process::id()));
    let reports = folder.join("reports");
    let address = ows_client::Address::parse(&address).unwrap().unencrypted();
    let session = ows_client::testing::session(address, &cookie);
    for (language, look, name) in [
        (Language::Chinese, "clear:light", "came-back-zh"),
        (Language::English, "slack:dark", "came-back-en"),
    ] {
        std::fs::create_dir_all(&reports).unwrap();
        let text = "Open Workspace 0.2.0 on macos (aarch64)\nThread main\npanicked at apps/todos/src/list.rs:120:9:\nindex out of bounds: the len is 3 but the index is 3\n\n".to_owned();
        let calls = (0..40).map(|call| format!("{call:>4}: open-workspace+{:#x}\n", 4096 * call));
        std::fs::write(reports.join("1-1.txt"), text + &calls.collect::<String>()).unwrap();
        let left = ows_computer::reports::left(&folder);
        assert!(left.is_some());
        let store = Store::in_memory();
        store.choose("computerOffered", &true);
        let services = Services {
            client: Client::default(),
            vault: signed_in(session.clone(), &store),
            store: store.clone(),
            language,
            preset: None,
            device: "Mac".into(),
        };
        let build = |window: &mut Window, cx: &mut App| {
            crate::texts();
            ows_shell::init();
            ows_shell::keys(cx);
            crate::begin(cx);
            cx.new(|cx| Front::new(services, store, Some(left), None, window, cx))
        };
        let (build, system) = with_system(Allowed::Yes, build);
        let mut tour = Tour::open(name, look, language, (1180., 760.), build);
        tour.wait("ended go-on");
        assert!(!tour.sees("online"));
        tour.shot("1-first");
        tour.click("ended read");
        tour.wait("ended copy");
        tour.shot("2-read");
        if language == Language::English {
            tour.click("ended send");
            tour.wait("report send");
            tour.shot("3-sends");
            tour.click("report drop");
        } else {
            tour.click("ended go-on");
            tour.wait("online");
            tour.pass(Duration::from_secs(1));
            assert!(!tour.sees("report send"), "it was asked already");
            tour.shot("3-goes-on");
        }
        tour.wait("online");
        assert_eq!(ows_computer::reports::left(&folder), None);
        drop(system);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn after_an_unexpected_end() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let folder = std::env::temp_dir().join(format!("ows-ended-{}", std::process::id()));
    let reports = folder.join("reports");
    let leave = |at: u32| {
        std::fs::create_dir_all(&reports).unwrap();
        let text = "Open Workspace 0.2.0 on macos (aarch64)\nThread main\npanicked at apps/todos/src/list.rs:120:9:\nindex out of bounds: the len is 3 but the index is 3\n\n".to_owned();
        let calls = (0..40).map(|call| format!("{call:>4}: ows_todos::list::draw::h{call:016x}\n             at apps/todos/src/list.rs:{}:13\n", 100 + call));
        std::fs::write(
            reports.join(format!("{at}-1.txt")),
            text + &calls.collect::<String>(),
        )
        .unwrap();
        ows_computer::reports::left(&folder).unwrap()
    };
    let address = ows_client::Address::parse(&address).unwrap().unencrypted();
    let session = ows_client::testing::session(address, &cookie);
    let store = Store::in_memory();
    let vault = signed_in(session, &store);
    store.choose("computerOffered", &true);
    let ask = |tour: &mut Tour, home: &Entity<Home>, report| {
        let home = home.clone();
        tour.update(move |window, cx| {
            home.update(cx, |home, cx| home.ask_about(report, window, cx));
        });
    };

    // Its person reads all of it, and sends it to those who run the workspace.
    let (mut tour, home) = open("report", Language::Chinese, &vault, &store);
    ask(&mut tour, &home, leave(1));
    tour.wait("report send");
    tour.shot("1-asked");
    tour.click("report send");
    tour.wait_gone("report send");
    tour.shot("2-sent");
    assert_eq!(ows_computer::reports::left(&folder), None);

    // Another keeps it to themselves.
    drop((tour, home));
    let (mut tour, home) = open("report-dropped", Language::English, &vault, &store);
    ask(&mut tour, &home, leave(2));
    tour.wait("report drop");
    tour.shot("1-asked");
    tour.click("report drop");
    tour.wait_gone("report drop");
    assert_eq!(ows_computer::reports::left(&folder), None);

    // Before anyone is signed in there is nobody to send it to.
    drop((tour, home));
    let nobody = Arc::<Memory>::default();
    let (mut tour, home) = open("report-nobody", Language::Chinese, &nobody, &store);
    ask(&mut tour, &home, leave(3));
    tour.pass(PATIENCE);
    tour.wait("report publish");
    assert!(!tour.sees("report send"));
    tour.shot("1-asked");
    drop(home);
    std::fs::remove_dir_all(folder).unwrap();
}

/// The same workspace at two addresses is two workspaces to the client. The person goes from one to the other without
/// signing out, and what is on this computer stands in the settings. `OWS_TOUR_SECOND` holds the cookie of a second
/// session of theirs, which this one ends.
#[test]
#[ignore = "needs a workspace that runs"]
fn between_workspaces() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let Ok(second) = std::env::var("OWS_TOUR_SECOND") else {
        return;
    };
    let second = std::fs::read_to_string(second).expect("a file");
    use ows_shell::local::{Here, State};
    let one = Address::parse(&address).unwrap().unencrypted();
    let relay = Relay::to(address.strip_prefix("http://").expect("without encryption"));
    let two = relay.address.clone();
    let session = |address: &Address, cookie: &str| {
        ows_client::testing::session(address.clone(), cookie.trim())
    };
    for (language, name) in [
        (Language::Chinese, "workspaces-zh"),
        (Language::English, "workspaces-en"),
    ] {
        let store = Store::in_memory();
        store.choose("computerOffered", &true);
        let vault = signed_in(session(&two, &second), &store);
        let first = session(&one, &cookie);
        vault.keep(&first).ok().unwrap();
        workspaces::opened(&store, Known::new(&one, Some(&first)));
        let (mut tour, home) = open(name, language, &vault, &store);
        tour.wait("online");
        tour.pass(Duration::from_secs(1));
        tour.click("me");
        let other = format!("account workspace {}", two.name());
        tour.wait(&other);
        tour.shot("1-menu");
        tour.click(&other);
        tour.until("the other workspace", |cx| {
            let here = Workspace::try_of(cx)?;
            (*here.api.address() == two).then_some(())
        });
        tour.wait("online");
        tour.shot("2-the-other");
        assert_eq!(workspaces::all(&store).len(), 2, "both are kept");

        // Another one, and back.
        tour.click("me");
        tour.click("account add workspace");
        tour.wait("continue");
        tour.shot("3-another");
        tour.click("cancel");
        tour.wait("online");

        tour.update(|_, cx| Here::pretend(State::Still, Some("0.1.0"), cx));
        tour.update(|window, cx| {
            ows_ui::open(Route::of(["settings", "computer"]), window, cx);
        });
        tour.wait("local");
        tour.shot("4-settings");
        tour.click("local remove");
        tour.wait("confirm");
        tour.shot("5-remove");
        tour.click("cancel");
        if !cfg!(windows) {
            tour.click("remove all");
            tour.wait("confirm");
            tour.shot("6-remove-all");
            tour.click("with-data");
            tour.click("confirm");
            tour.wait("confirm");
            tour.shot("6b-before-deleting");
            tour.click("cancel");
        }
        if language == Language::Chinese {
            continue;
        }

        // Whoever signs out goes on in the other one.
        tour.click("me");
        tour.click("account-leave");
        tour.wait("confirm");
        tour.shot("7-leave");
        tour.keys("enter");
        tour.until("the first workspace", |cx| {
            let here = Workspace::try_of(cx)?;
            (*here.api.address() == one).then_some(())
        });
        tour.wait("online");
        tour.shot("8-goes-on");
        assert_eq!(workspaces::all(&store).len(), 1);
        drop(home);
    }
}

/// From a computer without any workspace to one of its own and back. For a build that was given a place with the archive
/// and the key it was signed with (`OWS_DOWNLOADS`, `OWS_RELEASE_KEY`).
#[test]
#[ignore = "needs an archive of a workspace"]
fn a_workspace_on_this_computer() {
    use ows_computer::local::offered;
    use ows_shell::local::{Here, State};
    if !offered() {
        return;
    }
    let (vault, store) = (Arc::<Memory>::default(), Store::in_memory());
    let (mut tour, home) = open("local", Language::Chinese, &vault, &store);
    let running = |cx: &mut App| match &Here::of(cx).read(cx).state {
        State::Runs(address) => Some(address.clone()),
        _ => None,
    };
    let far = |cx: &mut App| match &Here::of(cx).read(cx).state {
        State::Under { part, .. } => *part,
        _ => 0,
    };
    tour.click("try-local");
    tour.wait("get-local");
    tour.shot("1-offered");
    tour.click("get-local");
    // It is broken off, and goes on where it was.
    tour.until("a part of it", |cx| (far(cx) > 20).then_some(()));
    tour.shot("2-fetching");
    tour.click("cancel");
    tour.click("try-local");
    tour.wait("get-local");
    tour.click("get-local");
    tour.pass(Duration::from_millis(200));
    assert!(tour.update(|_, cx| far(cx)) > 10, "it did not begin again");
    let start = std::time::Instant::now();
    let address = loop {
        tour.pass(Duration::from_millis(500));
        if let Some(address) = tour.update(|_, cx| running(cx)) {
            break address;
        }
        let state = tour.update(|_, cx| format!("{:?}", Here::of(cx).read(cx).state));
        assert!(!state.starts_with("Failed"), "{state}");
        assert!(start.elapsed() < Duration::from_secs(180), "{state}");
    };
    println!("it is there after {:?}", start.elapsed());
    tour.wait("online");
    tour.pass(Duration::from_secs(2));
    tour.shot("3-open");
    let known = workspaces::local(&store).expect("it is on the list");
    assert_eq!(known.address, address);
    tour.click("me");
    tour.wait("account add workspace");
    tour.shot("4-menu");
    tour.keys("escape");

    // The sample goes, and what is on the computer is managed here alone.
    tour.update(|window, cx| {
        ows_ui::open(Route::of(["settings", "computer"]), window, cx);
    });
    tour.wait("local sample");
    tour.pass(Duration::from_secs(1));
    tour.shot("5-settings");
    tour.click("local sample");
    tour.wait("confirm");
    tour.click("confirm");
    tour.wait_gone("local sample");
    tour.shot("6-cleared");

    // The next start has it at once.
    drop((tour, home));
    let (mut tour, home) = open("local-again", Language::English, &vault, &store);
    tour.wait("online");
    tour.pass(Duration::from_secs(1));
    tour.shot("1-again");
    // Closed, it ends, and is opened again without being fetched.
    tour.click("me");
    tour.wait("account-leave");
    tour.click("account-leave");
    tour.wait("confirm");
    tour.shot("2-close");
    tour.click("confirm");
    tour.wait("try-local");
    tour.shot("3-closed");
    assert!(tour.update(|_, cx| running(cx)).is_none(), "it still runs");
    tour.click("try-local");
    tour.wait("online");
    tour.update(|window, cx| {
        ows_ui::open(Route::of(["settings", "computer"]), window, cx);
    });
    tour.wait("local remove");
    let account = tour.update(|_, cx| {
        let workspace = Workspace::of(cx);
        workspace.keep_own("draft", &"not sent yet");
        workspace.account()
    });
    tour.click("local stop");
    tour.wait("confirm");
    tour.click("confirm");
    tour.wait("try-local");
    assert_eq!(
        store.own::<String>(&account, "draft").as_deref(),
        Some("not sent yet")
    );
    tour.click("try-local");
    tour.wait("online");
    tour.update(|window, cx| {
        ows_ui::open(Route::of(["settings", "computer"]), window, cx);
    });
    tour.wait("local remove");
    tour.click("local remove");
    tour.wait("confirm");
    tour.click("with-data");
    tour.shot("4-remove");
    tour.click("confirm");
    tour.wait("confirm");
    tour.shot("4b-erase");
    tour.click("confirm");
    tour.wait("try-local");
    tour.shot("5-gone");
    let is_here = tour.update(|_, cx| Here::of(cx).read(cx).is_here());
    assert!(!is_here, "it is offered as if it were still there");
    assert!(workspaces::local(&store).is_none());
    drop(home);
}

/// Run as the program of an installed client, in its bundle or folder, with a workspace that gives out a newer one.
#[test]
#[ignore = "needs an installed client, and a workspace with a newer one"]
fn an_installed_client_updates_itself() {
    let (Some((address, cookie)), Some(installed)) = (Tour::at(), Installed::here()) else {
        return;
    };
    let address = ows_client::Address::parse(&address).unwrap().unencrypted();
    let session = ows_client::testing::session(address, &cookie);
    let store = Store::in_memory();
    let vault = signed_in(session, &store);
    store.choose("computerOffered", &true);
    let (mut tour, _home) = open("update", Language::Chinese, &vault, &store);
    tour.wait("app settings");
    tour.click("app settings");
    tour.click("settings computer");
    tour.shot("1-before");
    tour.click("update look");
    tour.shot("2-fetching");
    tour.wait("update restart");
    tour.shot("3-ready");
    tour.keys("escape");
    tour.shot("4-in-the-bar");
    tour.click("update restart");
    let program = installed.program;
    let now = tour.until("the new client in its place", |_| {
        let said = Command::new(&program).arg("--version").output().ok()?;
        let said = String::from_utf8(said.stdout).ok()?;
        let version = said.trim().to_owned();
        // The program that ran until now is this test, which has no version to say.
        (said.lines().count() == 1).then_some(version)
    });
    assert_ne!(now, ows_client::VERSION);
    println!("From {} to {now}.", ows_client::VERSION);
}
