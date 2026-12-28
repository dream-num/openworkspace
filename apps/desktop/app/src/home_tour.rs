//! The client from the address to the workspace and out again, with a person's own browser between: `OWS_TOUR` names a
//! workspace that runs, and `OWS_TOUR_BROWSER` a program that opens the page it is given, signed in, and agrees there.

use super::*;
use gpui::{App, AppContext};
use ows_client::{Client, Session, Unavailable, Vault, testing::Relay};
use ows_computer::Installed;
use ows_shell::testing::system::{Allowed, System, with_system};
use ows_ui::{Language, tour::Tour};
use std::{
    process::Command,
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct Memory(Mutex<Option<Session>>);
impl Vault for Memory {
    fn keep(&self, session: &Session) -> Result<(), Unavailable> {
        *self.0.lock().unwrap() = Some(session.clone());
        Ok(())
    }
    fn kept(&self) -> Result<Option<Session>, Unavailable> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn forget(&self) -> Result<(), Unavailable> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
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
        language,
        device: "Mac".into(),
    };
    let (store, mut home) = (store.clone(), None);
    let made = &mut home;
    let build = move |window: &mut Window, cx: &mut App| {
        ows_shell::keys(cx);
        crate::begin(cx);
        let view = cx.new(|cx| Home::new(services, store, window, cx));
        *made = Some(view.clone());
        view
    };
    let (build, system) = with_system(allowed, build);
    let tour = Tour::open(name, "clear:light", language, (1180., 760.), build);
    (tour, home.unwrap(), system)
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
    assert!(vault.0.lock().unwrap().is_some(), "the session is kept");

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
    tour.wait("address");
    tour.shot("7-signed-out");
    assert!(
        vault.0.lock().unwrap().is_none(),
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
        let (vault, store) = (
            Arc::new(Memory(Mutex::new(Some(session)))),
            Store::in_memory(),
        );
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
    let (vault, store) = (
        Arc::new(Memory(Mutex::new(Some(session)))),
        Store::in_memory(),
    );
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

/// Someone who belongs to two organizations, or to one while another invites them. They end where they began.
#[test]
#[ignore = "needs a person of two organizations"]
fn to_another_organization_and_back() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let address = ows_client::Address::parse(&address).unwrap().unencrypted();
    let session = ows_client::testing::session(address, &cookie);
    let vault = Arc::new(Memory(Mutex::new(Some(session))));
    let store = Store::in_memory();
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
            vault: Arc::new(Memory(Mutex::new(Some(session.clone())))),
            language,
            device: "Mac".into(),
        };
        let build = |window: &mut Window, cx: &mut App| {
            crate::texts();
            ows_shell::init();
            ows_shell::keys(cx);
            crate::begin(cx);
            cx.new(|cx| Front::new(services, store, Some(left), window, cx))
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
    let vault = Arc::new(Memory(Mutex::new(Some(session))));
    let store = Store::in_memory();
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

/// Run as the program of an installed client, in its bundle or folder, with a workspace that gives out a newer one.
#[test]
#[ignore = "needs an installed client, and a workspace with a newer one"]
fn an_installed_client_updates_itself() {
    let (Some((address, cookie)), Some(installed)) = (Tour::at(), Installed::here()) else {
        return;
    };
    let address = ows_client::Address::parse(&address).unwrap().unencrypted();
    let session = ows_client::testing::session(address, &cookie);
    let vault = Arc::new(Memory(Mutex::new(Some(session))));
    let store = Store::in_memory();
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
