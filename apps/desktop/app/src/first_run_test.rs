//! The first window, driven as a person drives it, against a stand-in for a workspace.

use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use ows_client::{
    Unavailable,
    testing::{CODE, INFO, PERSON, answer, workspace},
};
use ows_ui::Look;
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::Mutex,
};

#[cfg(windows)]
#[path = "demo_pictures.rs"]
mod demo_pictures;

/// A keychain of the test's own.
#[derive(Default)]
struct Memory {
    kept: Mutex<Vec<Session>>,
    broken: bool,
}
impl Memory {
    fn with(session: Session) -> Self {
        Self {
            kept: Mutex::new(vec![session]),
            broken: false,
        }
    }
    fn has(&self, address: &Address) -> bool {
        self.kept(address).unwrap().is_some()
    }
}
impl Vault for Memory {
    fn keep(&self, session: &Session) -> Result<(), Unavailable> {
        if self.broken {
            return Err(Unavailable);
        }
        self.forget(session.address())?;
        self.kept.lock().unwrap().push(session.clone());
        Ok(())
    }
    fn kept(&self, address: &Address) -> Result<Option<Session>, Unavailable> {
        if self.broken {
            return Err(Unavailable);
        }
        let kept = self.kept.lock().unwrap();
        Ok(kept.iter().find(|one| one.address() == address).cloned())
    }
    fn forget(&self, address: &Address) -> Result<(), Unavailable> {
        let mut kept = self.kept.lock().unwrap();
        kept.retain(|one| one.address() != address);
        Ok(())
    }
}

/// What the client knows on a computer where these sessions were opened, the last of them last.
fn known(sessions: &[&Session]) -> Store {
    let store = Store::in_memory();
    for session in sessions {
        let known = Known::new(session.address(), Some(session));
        workspaces::opened(&store, known);
    }
    store
}
fn connect(address: &Address) -> Session {
    Client::default().connect(address, CODE, None).ok().unwrap()
}

fn open(
    cx: &mut TestAppContext,
    vault: Arc<Memory>,
    language: Language,
) -> (Entity<FirstRun>, &mut VisualTestContext) {
    let services = services(vault, Store::in_memory(), language);
    open_with(cx, services, None)
}
fn services(vault: Arc<Memory>, store: Store, language: Language) -> Services {
    Services {
        client: Client::default(),
        vault,
        store,
        language,
        preset: None,
        device: "Mac".into(),
    }
}

/// The client as it starts, by a link where there is one.
fn open_with(
    cx: &mut TestAppContext,
    services: Services,
    link: Option<Link>,
) -> (Entity<FirstRun>, &mut VisualTestContext) {
    observe_open(cx, services, link, |_| {})
}

fn observe_open(
    cx: &mut TestAppContext,
    services: Services,
    link: Option<Link>,
    mut on_connected: impl FnMut(&Connected) + 'static,
) -> (Entity<FirstRun>, &mut VisualTestContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::texts();
        ows_shell::init();
        Look::parse("google:light").unwrap().apply(cx);
        ows_ui::begin_in(services.language, cx);
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let first_run = cx.new(|cx| FirstRun::new(services, window, cx));
        cx.subscribe(&first_run, move |_, _, connected: &Connected, _| {
            on_connected(connected)
        })
        .detach();
        if let Some(link) = link {
            first_run.update(cx, |view, cx| view.open_link(link, cx));
        }
        view = Some(first_run.clone());
        Root::new(first_run, window, cx)
    });
    (view.unwrap(), cx)
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    cx.run_until_parked();
    let at = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("no {id} to click"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn enter(cx: &mut VisualTestContext, address: &str) {
    cx.simulate_input(address);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn problem(view: &Entity<FirstRun>, cx: &mut VisualTestContext) -> Option<&'static str> {
    view.read_with(cx, |view, _| {
        view.problem.as_ref().map(|problem| problem.text)
    })
}

/// The page's side: reads the question in the address that was opened, and answers it as the browser would.
fn browser(cx: &VisualTestContext, answer: &str) -> String {
    let page = cx.opened_url().unwrap();
    let query = page.split_once('?').unwrap().1;
    let value = |name: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .unwrap()
            .to_owned()
    };
    let mut stream = TcpStream::connect(("127.0.0.1", value("port").parse().unwrap())).unwrap();
    write!(
        stream,
        "GET /connected?state={}&{answer} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
        value("state")
    )
    .unwrap();
    let mut read = String::new();
    stream.read_to_string(&mut read).unwrap();
    read
}

/// Waits for what comes from another thread.
fn until(view: &Entity<FirstRun>, cx: &mut VisualTestContext, done: impl Fn(&FirstRun) -> bool) {
    for _ in 0..200 {
        cx.run_until_parked();
        if view.read_with(cx, |view, _| done(view)) {
            return;
        }
        thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("it did not happen");
}

fn session_answer() -> String {
    answer(
        "200 OK",
        "Set-Cookie: ow_session=secret; HttpOnly; Path=/\r\n",
        PERSON,
    )
}
fn link(address: &Address, account: &str) -> Link {
    Link {
        address: address.clone(),
        account: account.into(),
        code: CODE.into(),
        open: Some("#/drive".into()),
    }
}
fn is_connected(view: &FirstRun) -> bool {
    matches!(view.step, Step::Connected(_))
}

#[gpui::test]
fn a_person_connects_in_the_browser_and_signs_out(cx: &mut TestAppContext) {
    let (address, asked) = workspace(vec![
        answer("200 OK", "", INFO),
        session_answer(),
        answer("200 OK", "", "{}"),
    ]);
    let vault = Arc::new(Memory::default());
    let (view, cx) = open(cx, vault.clone(), Language::English);
    enter(cx, &address.name());
    until(&view, cx, |view| matches!(view.step, Step::Browser { .. }));
    assert!(
        asked
            .recv()
            .unwrap()
            .starts_with("GET /workspace-api/desktop ")
    );
    assert!(
        cx.opened_url().unwrap().starts_with(&address.to_string()),
        "the page opens at the address that was entered"
    );

    assert!(browser(cx, &format!("code={CODE}")).contains("ended=connected"));
    until(&view, cx, is_connected);
    assert!(asked.recv().unwrap().contains(CODE));
    assert!(!vault.kept.lock().unwrap().is_empty());

    view.update(cx, |view, cx| view.sign_out(cx));
    until(
        &view,
        cx,
        |view| matches!(&view.step, Step::Known(offered) if *offered == address),
    );
    assert!(cx.debug_bounds("sign-in").is_some(), "one press leads back");
    assert!(asked.recv().unwrap().contains("ow_session=secret"));
    assert!(vault.kept.lock().unwrap().is_empty());
}

#[gpui::test]
fn declining_and_cancelling_lead_back_to_the_address(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![answer("200 OK", "", INFO), answer("200 OK", "", INFO)]);
    let (view, cx) = open(cx, Arc::default(), Language::Chinese);
    enter(cx, &address.name());
    until(&view, cx, |view| matches!(view.step, Step::Browser { .. }));
    assert!(browser(cx, "error=declined").contains("ended=declined"));
    until(&view, cx, |view| matches!(view.step, Step::Address));
    assert_eq!(problem(&view, cx), Some("error.declined"));
    assert!(cx.debug_bounds("problem").is_some());

    click(cx, "continue");
    until(&view, cx, |view| matches!(view.step, Step::Browser { .. }));
    click(cx, "cancel");
    assert_eq!(problem(&view, cx), None, "stopping is no error");
    view.read_with(cx, |view, _| assert!(matches!(view.step, Step::Address)));
}

#[gpui::test]
fn a_wrong_address_is_explained(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Arc::default(), Language::English);
    click(cx, "continue");
    assert_eq!(problem(&view, cx), Some("error.empty"));
    cx.simulate_input("not an address");
    cx.run_until_parked();
    assert_eq!(
        problem(&view, cx),
        None,
        "the error goes once the person types"
    );
    click(cx, "continue");
    assert_eq!(problem(&view, cx), Some("error.invalid"));
}

#[gpui::test]
fn an_address_without_encryption_is_asked_about_first(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Arc::default(), Language::English);
    // A name reserved for documentation: nothing may be sent to it, and nothing is before the person agrees.
    enter(cx, "http://workspace.invalid");
    view.read_with(cx, |view, _| assert!(matches!(view.step, Step::Plain(_))));
    assert!(cx.debug_bounds("connect-plain").is_some());
    click(cx, "cancel");
    view.read_with(cx, |view, _| assert!(matches!(view.step, Step::Address)));
}

#[gpui::test]
fn a_saved_workspace_without_accounts_notifies_the_shell_on_startup(cx: &mut TestAppContext) {
    let store = Store::in_memory();
    let address = Address::parse("http://127.0.0.1:3010").unwrap();
    workspaces::opened(&store, Known::new(&address, None));
    let services = services(Arc::default(), store, Language::English);
    let (sent, received) = std::sync::mpsc::channel();
    let (_, cx) = observe_open(cx, services, None, move |connected| {
        sent.send(connected.address.clone()).unwrap();
    });
    cx.run_until_parked();
    assert_eq!(received.try_recv(), Ok(address));
    assert!(received.try_recv().is_err());
}

#[gpui::test]
fn a_workspace_without_accounts_needs_no_browser(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![answer(
        "200 OK",
        "",
        &INFO.replace("\"signIn\":true", "\"signIn\":false"),
    )]);
    let (view, cx) = open(cx, Arc::default(), Language::English);
    enter(cx, &address.name());
    until(&view, cx, is_connected);
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn a_link_sends_nothing_before_the_person_agrees(cx: &mut TestAppContext) {
    let (address, asked) = workspace(vec![session_answer()]);
    let (view, cx) = open(
        cx,
        Arc::new(Memory {
            broken: true,
            ..Memory::default()
        }),
        Language::English,
    );
    let link = link(&address, "grace@example.com");
    until(&view, cx, |view| !view.resuming);
    view.update(cx, |view, cx| view.open_link(link.clone(), cx));
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert!(matches!(view.step, Step::Link(_))));
    assert!(asked.try_recv().is_err());

    click(cx, "follow");
    until(&view, cx, is_connected);
    assert!(asked.recv().unwrap().contains(CODE));
    assert!(
        cx.debug_bounds("notice").is_some(),
        "it says that the computer could not keep the session"
    );

    // At the same address again, nothing is asked and the new code is not used.
    view.update(cx, |view, cx| view.open_link(link, cx));
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| is_connected(view)));
    assert!(asked.try_recv().is_err());
}

#[gpui::test]
fn a_link_for_another_account_than_it_says_connects_nothing(cx: &mut TestAppContext) {
    let (address, asked) = workspace(vec![session_answer(), answer("200 OK", "", "{}")]);
    let vault = Arc::new(Memory::default());
    let (view, cx) = open(cx, vault.clone(), Language::Chinese);
    let link = link(&address, "ada@example.com");
    until(&view, cx, |view| !view.resuming);
    view.update(cx, |view, cx| view.open_link(link, cx));
    click(cx, "follow");
    until(&view, cx, |view| matches!(view.step, Step::Address));
    assert_eq!(problem(&view, cx), Some("error.anotherAccount"));
    assert!(vault.kept.lock().unwrap().is_empty());
    assert!(asked.recv().unwrap().contains(CODE));
    assert!(
        asked.recv().unwrap().contains("/sign-out"),
        "its session is ended again"
    );
}

#[gpui::test]
fn a_link_that_starts_the_client_waits_for_the_last_session(cx: &mut TestAppContext) {
    let (address, asked) = workspace(vec![
        session_answer(),
        answer("200 OK", "", r#"{"principal":{"user":{"id":"grace"}}}"#),
    ]);
    let (other, other_asked) = workspace(vec![session_answer()]);
    let session = connect(&address);
    let store = known(&[&session]);
    let vault = Arc::new(Memory::with(session));
    let to = link(&other, "grace@example.com");
    let begun = services(vault.clone(), store.clone(), Language::English);
    let (view, cx) = open_with(cx, begun, Some(to));
    until(&view, cx, |view| matches!(view.step, Step::Link(_)));
    assert!(
        view.read_with(cx, |view, _| view.before.is_some()),
        "the workspace of the last start is still there to go back to"
    );

    // Going on opens the other one, and the person stays signed in to both.
    click(cx, "follow");
    until(&view, cx, is_connected);
    assert!(other_asked.recv().unwrap().contains(CODE));
    assert!(vault.has(&address) && vault.has(&other));
    let known: Vec<_> = workspaces::all(&store).into_iter().collect();
    let known: Vec<_> = known.iter().map(|known| &known.address).collect();
    assert_eq!(known, [&other, &address]);
    assert_eq!(asked.iter().take(2).count(), 2, "it was asked nothing more");
    assert!(asked.try_recv().is_err());
}

#[gpui::test]
fn the_next_start_remembers_the_person(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![
        session_answer(),
        answer("200 OK", "", r#"{"principal":{"user":{"id":"grace"}}}"#),
        answer("200 OK", "", r#"{"principal":null}"#),
    ]);
    let session = connect(&address);
    let store = known(&[&session]);
    let vault = Arc::new(Memory::with(session));
    let begun = services(vault.clone(), store, Language::English);
    let (view, first) = open_with(cx, begun.clone(), None);
    until(&view, first, is_connected);

    let (view, second) = open_with(cx, begun, None);
    until(
        &view,
        second,
        |view| matches!(&view.step, Step::Known(offered) if *offered == address),
    );
    assert_eq!(problem(&view, second), Some("error.expired"));
    assert!(
        vault.kept.lock().unwrap().is_empty(),
        "a session that has ended is not kept"
    );
}

#[gpui::test]
fn a_keychain_that_asks_is_named_and_can_be_left(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![session_answer()]);
    let (view, cx) = open(cx, Arc::default(), Language::English);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    assert!(cx.debug_bounds("hint").is_none());

    // As the start stands while the system's own window waits for the person, with a link that came meanwhile.
    view.update(cx, |view, cx| {
        (view.resuming, view.quiet) = (true, false);
        view.go(Step::waiting("working"), cx);
        view.keychain_asks(cx);
        view.open_link(link(&address, "grace@example.com"), cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("hint").is_some());
    click(cx, "cancel");
    until(&view, cx, |view| matches!(view.step, Step::Link(_)));
    assert!(!view.read_with(cx, |view, _| view.resuming));
}

#[gpui::test]
fn a_slow_server_does_not_keep_the_keychain_hint(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Arc::default(), Language::English);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    let hinted = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            matches!(view.step, Step::Waiting { hint: Some(_), .. })
        })
    };
    let (unlocked, keys) = oneshot::channel();
    view.update(cx, |view, cx| view.restoring(keys, cx));
    cx.run_until_parked();
    unlocked.send(()).unwrap();
    cx.executor().advance_clock(ASKS);
    cx.run_until_parked();
    assert!(!hinted(cx));

    let (unlocked, keys) = oneshot::channel();
    view.update(cx, |view, cx| view.restoring(keys, cx));
    cx.run_until_parked();
    cx.executor().advance_clock(ASKS);
    cx.run_until_parked();
    assert!(hinted(cx));
    unlocked.send(()).unwrap();
    cx.run_until_parked();
    assert!(!hinted(cx));
}

#[gpui::test]
fn a_late_startup_answer_cannot_replace_a_cancelled_connection(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![]);
    let (view, cx) = open(cx, Arc::default(), Language::English);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    let (_unlocked, keys) = oneshot::channel();
    let turn = view.update(cx, |view, cx| {
        view.resuming = true;
        let turn = view.restoring(keys, cx);
        view.quiet = false;
        view.keychain_asks(cx);
        turn
    });
    cx.run_until_parked();
    click(cx, "cancel");
    let connection = Connected::anonymous(address.clone());
    view.update(cx, |view, cx| {
        assert!(!view.restored(turn, address, Some(&connection), cx));
        assert!(view.connected_to().is_none());
    });
}

#[gpui::test]
fn an_address_that_is_known_is_shown_and_only_pressed(cx: &mut TestAppContext) {
    let (address, asked) = workspace(vec![answer("200 OK", "", INFO)]);
    let mut given = services(Arc::default(), Store::in_memory(), Language::Chinese);
    given.preset = Some(address.clone());
    let (view, cx) = open_with(cx, given, None);
    until(&view, cx, |view| matches!(view.step, Step::Known(_)));
    assert!(asked.try_recv().is_err(), "nothing is asked by itself");
    // Enter does what the button does.
    cx.simulate_keystrokes("enter");
    until(&view, cx, |view| matches!(view.step, Step::Browser { .. }));
    assert!(
        asked
            .recv()
            .unwrap()
            .starts_with("GET /workspace-api/desktop ")
    );
    click(cx, "cancel");
    click(cx, "other");
    view.read_with(cx, |view, _| assert!(matches!(view.step, Step::Address)));
    assert!(cx.debug_bounds("address-help").is_none(), "they have one");
    assert!(cx.debug_bounds("try-demo").is_none());
    // They may have pressed it only to look.
    click(cx, "cancel");
    view.read_with(cx, |view, _| assert!(matches!(view.step, Step::Known(_))));
}

#[gpui::test]
fn an_address_is_found_in_what_was_pasted(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![answer("200 OK", "", INFO)]);
    let (view, cx) = open(cx, Arc::default(), Language::Chinese);
    cx.simulate_input("work.example.com");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("read-as").is_none(),
        "it is what stands there"
    );
    cx.simulate_keystrokes("secondary-a");
    enter(cx, &format!("地址：{address}，"));
    until(
        &view,
        cx,
        |view| matches!(&view.step, Step::Browser { address: asked, .. } if *asked == address),
    );
    click(cx, "cancel");
    assert!(cx.debug_bounds("read-as").is_some());
}

#[gpui::test]
fn an_address_that_leads_elsewhere_is_one_press_away(cx: &mut TestAppContext) {
    let (address, _asked) = workspace(vec![answer("200 OK", "", INFO)]);
    let (view, cx) = open(cx, Arc::default(), Language::English);
    let old = Address::parse("old.example").unwrap();
    view.update(cx, |view, cx| {
        let moved = Failure::Elsewhere(address.to_string());
        view.fail(problem_of(moved, &old), cx);
    });
    click(cx, "moved");
    until(&view, cx, |view| matches!(view.step, Step::Browser { .. }));
    // To an address without protection it does not lead by itself.
    let plain = Failure::Elsewhere("http://old.example".into());
    assert!(problem_of(plain, &old).moved.is_none());
}

#[gpui::test]
fn somebody_signed_in_twice_goes_from_one_to_the_other(cx: &mut TestAppContext) {
    let there = answer("200 OK", "", r#"{"principal":{"user":{"id":"grace"}}}"#);
    let (one, _one) = workspace(vec![session_answer(), there.clone(), there.clone()]);
    let left = answer("200 OK", "", "{}");
    let (two, asked) = workspace(vec![session_answer(), there, left]);
    let (first, second) = (connect(&one), connect(&two));
    let store = known(&[&second, &first]);
    let vault = Arc::new(Memory::with(first));
    vault.keep(&second).ok().unwrap();
    let begun = services(vault.clone(), store.clone(), Language::English);
    let (view, cx) = open_with(cx, begun, None);
    let at = |address: &Address| {
        let address = address.clone();
        move |view: &FirstRun| {
            let open = view.connected_to();
            open.is_some_and(|open| open.address == address)
        }
    };
    until(&view, cx, at(&one));

    // To a third one, and back without having entered anything.
    view.update(cx, |view, cx| view.add(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("continue").is_some());
    click(cx, "cancel");
    until(&view, cx, at(&one));

    let other = workspaces::of(&store, &two).unwrap();
    view.update(cx, |view, cx| view.switch(other, cx));
    until(&view, cx, at(&two));
    assert!(vault.has(&one) && vault.has(&two));

    // Who signs out of one goes on in the other.
    view.update(cx, |view, cx| view.sign_out(cx));
    until(&view, cx, at(&one));
    assert!(vault.has(&one) && !vault.has(&two));
    let left = asked.iter().take(3).last().unwrap();
    assert!(left.starts_with("POST /workspace-api/sign-out "), "{left}");
}

#[gpui::test]
fn the_language_of_the_first_window_is_kept(cx: &mut TestAppContext) {
    let store = Store::in_memory();
    let begun = services(Arc::default(), store.clone(), Language::English);
    let (view, cx) = open_with(cx, begun, None);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    view.update(cx, |view, cx| view.speak(Language::Chinese, cx));
    assert_eq!(
        view.read_with(cx, |view, _| view.language()),
        Language::Chinese
    );
    assert_eq!(super::language(&store), Language::Chinese);
}

#[gpui::test]
fn the_workspace_of_this_computer_opens_once_it_answers(cx: &mut TestAppContext) {
    use local::{Stage, State};
    let store = Store::in_memory();
    let begun = services(Arc::default(), store.clone(), Language::English);
    let (view, cx) = open_with(cx, begun, None);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    let stage = Stage::Starting;
    cx.update(|_, cx| Here::pretend(State::Under { stage, part: 91 }, None, cx));
    view.update(cx, |view, cx| view.go(Step::Local, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("cancel").is_some());
    let address = Address::parse("127.0.0.1:3480").unwrap();
    let ready = Ready(address.clone());
    cx.update(|_, cx| Here::of(cx).update(cx, |_, cx| cx.emit(ready)));
    until(&view, cx, is_connected);
    let known = workspaces::local(&store).unwrap();
    assert_eq!((known.address, known.account), (address, None));
}

#[gpui::test]
fn a_new_local_workspace_requests_consent_then_keeps_the_administrators_session(
    cx: &mut TestAppContext,
) {
    let (address, asked) = workspace(vec![
        session_answer(),
        answer("200 OK", "", r#"{"principal":{"user":{"id":"grace"}}}"#),
        answer("200 OK", "", "{}"),
    ]);
    let store = Store::in_memory();
    let begun = services(Arc::default(), store.clone(), Language::English);
    let (view, cx) = open_with(cx, begun, None);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    view.update(cx, |view, cx| view.go(Step::Local, cx));
    cx.update(|_, cx| {
        Here::pretend(local::State::Runs(address.clone()), Some("1.0.0"), cx);
        Here::of(cx).update(cx, |here, cx| {
            here.access = local::Access::Setup("test-setup-credential".into());
            cx.emit(Ready(address.clone()));
        });
    });
    until(&view, cx, |view| {
        matches!(view.step, Step::Browser { setup: true, .. })
    });
    assert!(
        cx.opened_url()
            .unwrap()
            .contains("/#/setup/test-setup-credential?challenge=")
    );
    assert!(workspaces::local(&store).is_none());
    assert!(browser(cx, &format!("code={CODE}")).contains("ended=connected"));
    until(&view, cx, is_connected);
    assert!(asked.recv().unwrap().contains(CODE));
    let known = workspaces::local(&store).unwrap();
    assert_eq!(known.address, address);
    assert!(known.account.is_some());
    view.update(cx, |view, cx| view.switch(known, cx));
    until(&view, cx, is_connected);
    assert!(
        asked
            .recv()
            .unwrap()
            .starts_with("GET /workspace-api/session ")
    );
    assert!(workspaces::local(&store).unwrap().account.is_some());
    view.update(cx, |view, cx| view.sign_out(cx));
    until(&view, cx, |view| matches!(view.step, Step::Address));
    assert!(
        asked
            .recv()
            .unwrap()
            .starts_with("POST /workspace-api/sign-out ")
    );
    assert!(workspaces::local(&store).is_none());
    cx.update(|_, cx| {
        assert!(matches!(
            Here::of(cx).read(cx).access,
            local::Access::SignIn
        ))
    });
}

#[gpui::test]
fn the_offline_demo_is_a_fresh_visit_in_every_language(cx: &mut TestAppContext) {
    let store = Store::in_memory();
    let given = services(Arc::default(), store.clone(), Language::English);
    let (view, cx) = observe_open(cx, given, None, |_| panic!("a demo must never connect"));
    cx.update(|window, cx| {
        ows_ui::apart::stands_in(window, cx);
        ows_shell::keys(cx);
        crate::begin(cx);
    });
    until(&view, cx, |first| matches!(first.step, Step::Address));
    click(cx, "address-help");
    assert!(cx.debug_bounds("ask-address").is_some());
    click(cx, "cancel");
    // An answer that arrives after leaving the loading step must not reopen the demo.
    view.update(cx, |first, cx| {
        first.demo(cx);
        first.cancel(cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("try-demo").is_some());
    for language in Language::ALL {
        view.update(cx, |first, cx| first.speak(language, cx));
        click(cx, "try-demo");
        until(&view, cx, |first| matches!(first.step, Step::Demo(_)));
        cx.update(|_, cx| {
            let workspace = ows_ui::Workspace::of(cx);
            assert!(workspace.api.is_offline());
            assert!(workspace.api.view_cookie().is_none());
            assert_eq!(workspace.api.language(), language.tag());
        });
        assert!(cx.debug_bounds("demo-reset").is_some());
        // macOS builds the menu on entry. Elsewhere its labels are read on first use.
        #[cfg(not(target_os = "macos"))]
        {
            let before = cx.update(|window, cx| window.focused(cx));
            cx.simulate_keystrokes("f10");
            cx.run_until_parked();
            cx.update(|window, cx| assert!(window.focused(cx) != before));
            cx.simulate_keystrokes("escape");
        }
        click(cx, "demo-exit");
        cx.update(|_, cx| assert!(ows_ui::Workspace::try_of(cx).is_none()));
        assert!(cx.debug_bounds("try-demo").is_some());
        assert_eq!(super::language(&store), language);
        assert!(workspaces::all(&store).is_empty());
        assert!(cx.opened_url().is_none());
        let foreign = ows_ui::texts::foreign();
        assert!(foreign.is_empty(), "{language:?} lacks {foreign:?}");
    }
}

#[gpui::test]
fn only_an_interactive_action_asks_to_connect(cx: &mut TestAppContext) {
    use ows_ui::workspace::Online;
    let (view, cx) = open(cx, Arc::default(), Language::Chinese);
    cx.update(|_, cx| crate::begin(cx));
    until(&view, cx, |first| matches!(first.step, Step::Address));
    click(cx, "try-demo");
    until(&view, cx, FirstRun::showing_demo);
    let api = cx.update(|_, cx| ows_ui::Workspace::of(cx).api.clone());
    let error = api
        .call_value("mail.message.send", &serde_json::json!({}))
        .unwrap_err();
    assert_eq!(error.code(), "demo.unavailable");
    assert!(!error.passes());
    cx.run_until_parked();
    assert!(cx.debug_bounds("connection-required").is_none());
    cx.update(|_, cx| {
        ows_ui::workspace::open_in_browser(&ows_ui::Route::of(["drive"]), cx);
        assert!(!Online::Call.allow(cx));
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("connection-required").is_some());
    assert!(cx.opened_url().is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("connection-required").is_none());
    assert!(cx.debug_bounds("demo-reset").is_some());
    click(cx, "demo-reset");
    until(&view, cx, FirstRun::showing_demo);
    cx.update(|_, cx| assert!(!Online::SendMail.allow(cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("connection-required").is_some());
    cx.simulate_keystrokes("escape");
    click(cx, "demo-exit");
    assert!(cx.debug_bounds("try-demo").is_some());
    cx.update(|_, cx| assert!(!Online::can_explain(cx)));
}

#[gpui::test]
fn demo_edits_never_follow_the_next_visit(cx: &mut TestAppContext) {
    use serde_json::json;
    let (view, cx) = open(cx, Arc::default(), Language::English);
    cx.update(|_, cx| crate::begin(cx));
    until(&view, cx, |first| matches!(first.step, Step::Address));
    click(cx, "try-demo");
    for action in ["demo-reset", "demo-exit"] {
        until(&view, cx, FirstRun::showing_demo);
        let api = cx.update(|_, cx| ows_ui::Workspace::of(cx).api.clone());
        let messages = || {
            api.call_value("chat.message.list", &json!({"conversation":"launch"}))
                .unwrap()
        };
        let tasks = || api.call_value("todos.item.list", &json!({})).unwrap();
        let project = || {
            api.call_value("projects.project.get", &json!({"id":"atlas"}))
                .unwrap()
        };
        let drafts = || {
            api.call_value("mail.message.search", &json!({"folder":"drafts"}))
                .unwrap()
        };
        assert_eq!(drafts()["total"], 0);
        let draft = api
            .call_value(
                "mail.draft.save",
                &json!({"subject":"Agenda","text":"Only for today"}),
            )
            .unwrap();
        assert_eq!(drafts()["total"], 1);
        assert!(
            api.call_value("mail.draft.send", &json!({"draft":draft["draft"]["id"]}))
                .is_err()
        );
        assert_eq!(project()["plan"]["milestones"][0]["done"], false);
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(3));
        cx.run_until_parked();
        let posts = messages();
        let card = &posts["messages"][2];
        assert_eq!(card["approvalCard"]["status"], "pending");
        assert_eq!(tasks()["items"][0]["state"], "open");
        let decision = json!({"conversation":"launch","message":card["id"],"decision":"approved"});
        api.call_value("chat.approval.card.decide", &decision)
            .unwrap();
        assert!(
            api.call_value("chat.approval.card.decide", &decision)
                .is_err()
        );
        assert_eq!(
            messages()["messages"][2]["approvalCard"]["status"],
            "approved"
        );
        assert_eq!(tasks()["items"][0]["state"], "done");
        assert_eq!(project()["plan"]["milestones"][0]["done"], true);
        api.call_value(
            "chat.message.send",
            &json!({"conversation":"launch","text":"Meet at the stage"}),
        )
        .unwrap();
        assert_eq!(messages()["messages"][4]["text"], "Meet at the stage");
        assert!(api.call_value("admin.setting.change", &json!({})).is_err());
        assert!(api.outside("https://demo.invalid", 1).is_err());
        click(cx, action);
    }
    assert!(cx.debug_bounds("try-demo").is_some());
}

#[gpui::test]
fn one_launch_feeds_the_desk_minutes_and_guided_questions(cx: &mut TestAppContext) {
    use serde_json::{Value, json};
    let (view, cx) = open(cx, Arc::default(), Language::English);
    cx.update(|_, cx| crate::begin(cx));
    until(&view, cx, |first| matches!(first.step, Step::Address));
    click(cx, "try-demo");
    until(&view, cx, FirstRun::showing_demo);
    let api = cx.update(|_, cx| ows_ui::Workspace::of(cx).api.clone());
    let call = |name: &str, input: Value| api.call_value(name, &input).unwrap();
    let ask = |id: &str| {
        call("copilot.session.read", json!({"id":id}))["turns"][0]["answer"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let posts = || call("chat.message.list", json!({"conversation":"launch"}));
    let desk = call("workbench.desk.get", json!({}));
    assert_eq!(desk["widgets"].as_array().unwrap().len(), 6);
    let edit = json!({"expectedVersion":desk["version"],"widgets":desk["widgets"],"backdrop":"lake","glass":false});
    assert_eq!(
        call("workbench.desk.update", edit.clone())["backdrop"],
        "lake"
    );
    assert!(api.call_value("workbench.desk.update", &edit).is_err());
    assert_eq!(call("workbench.desk.get", json!({}))["glass"], false);
    assert!(posts()["messages"][2]["approvalCard"].is_null());
    assert!(ask("progress").contains("33%"));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(posts()["messages"][2]["approvalCard"]["status"], "pending");
    call(
        "approvals.request.decide",
        json!({"id":"budget","decision":"approved"}),
    );
    let changed = posts();
    let links = &changed["messages"][3]["links"];
    assert_eq!(links[0]["url"], "#/projects/p/atlas");
    assert_eq!(links[1]["url"], "#/meet/join/rehearsal");
    assert!(ask("progress").contains("67%"));
    let propose = json!({"summary":"notes","expectedRevision":1});
    assert_eq!(
        call("minutes.summary.propose", propose.clone())["actions"],
        1
    );
    assert!(api.call_value("minutes.summary.propose", &propose).is_err());
    let summary = call("minutes.summary.get", json!({"summary":"notes"}));
    let task = &summary["structuredResult"][1]["todo"];
    assert_eq!(task, "sound");
    assert_eq!(
        call("projects.project.get", json!({"id":"atlas"}))["plan"]["milestones"][3]["id"],
        *task
    );
    assert_eq!(posts()["messages"][4]["links"][0]["ref"]["id"], *task);
    assert!(ask("today").contains("#/tasks/item/sound"));
    assert!(ask("progress").contains("50%"));
    call("todos.item.complete", json!({"item":task}));
    assert!(!ask("today").contains("#/tasks/item/sound"));
    assert!(ask("progress").contains("75%"));
    click(cx, "demo-reset");
    until(&view, cx, FirstRun::showing_demo);
    let fresh = cx.update(|_, cx| ows_ui::Workspace::of(cx).api.clone());
    assert_eq!(
        fresh.call_value("workbench.desk.get", &json!({})).unwrap(),
        desk
    );
    assert!(
        fresh
            .call_value("todos.item.get", &json!({"item":"sound"}))
            .is_err()
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    fresh
        .call_value(
            "approvals.request.decide",
            &json!({"id":"budget","decision":"declined"}),
        )
        .unwrap();
    let reply = fresh
        .call_value("copilot.session.read", &json!({"id":"progress"}))
        .unwrap();
    let text = reply["turns"][0]["answer"].as_str().unwrap();
    assert!(text.contains("declined"));
    assert!(!text.contains("venue is booked"));
    click(cx, "demo-exit");
}

#[gpui::test]
fn the_launch_has_the_same_files_and_schedule_across_apps(cx: &mut TestAppContext) {
    use serde_json::{Value, json};
    let (view, cx) = open(cx, Arc::default(), Language::English);
    cx.update(|_, cx| crate::begin(cx));
    until(&view, cx, |first| matches!(first.step, Step::Address));
    click(cx, "try-demo");
    until(&view, cx, FirstRun::showing_demo);
    let api = cx.update(|_, cx| ows_ui::Workspace::of(cx).api.clone());
    let files: Vec<Value> = api.get("/workspace-api/files").unwrap();
    let meetings = api.call_value("meet.meeting.list", &json!({})).unwrap();
    assert_eq!(meetings["meetings"].as_array().unwrap().len(), 3);
    let previous = api
        .call_value("calendar.event.list", &json!({"to":"2001-01-01T00:00:00Z"}))
        .unwrap();
    assert_eq!(previous["occurrences"], json!([]));
    for meeting in meetings["meetings"].as_array().unwrap() {
        let event = api
            .call_value(
                "calendar.event.get",
                &json!({"event":meeting["calendarEventId"]}),
            )
            .unwrap();
        assert_eq!(event["title"], meeting["title"]);
        for id in meeting["files"].as_array().unwrap() {
            assert!(files.iter().any(|file| file["id"] == *id));
        }
    }
    let messages = api
        .call_value("chat.message.list", &json!({"conversation":"launch"}))
        .unwrap();
    assert_eq!(messages["messages"][0]["files"][0]["id"], "poster");
    let bytes = ows_forms::header_bytes("event-registration").unwrap();
    let path = "/workspace-api/files/poster/content?v=123";
    let (mime, poster) = api.small_file(path, bytes.len() as u64).unwrap();
    assert_eq!(mime, "image/jpeg");
    assert_eq!(poster, bytes);
    assert!(api.small_file(path, 1).is_err());
    assert!(api.open("/workspace-api/files/unknown/content").is_err());
    let (_, mut budget) = api.open("/workspace-api/files/budget/content").unwrap();
    let mut text = String::new();
    budget.read_to_string(&mut text).unwrap();
    assert!(text.contains("4,200"));
    click(cx, "demo-exit");
}

/// The places of the first window with what may be wrong there, each with a name for its picture.
fn steps(
    https: &Address,
    plain: &Address,
    session: &Session,
) -> Vec<(&'static str, Step, Option<Problem>)> {
    let waiting = Step::Waiting {
        text: "working",
        hint: Some("working.keychain"),
    };
    let browser = Step::Browser {
        address: https.clone(),
        page: String::new(),
        setup: false,
    };
    let connected = Connected {
        address: https.clone(),
        session: Some(session.clone()),
        local: false,
        notice: Some("connected.offline"),
        lost: false,
    };
    let untrusted = problem_of(Failure::Untrusted, https);
    vec![
        ("keychain", waiting, None),
        ("address", Step::Address, None),
        ("problem", Step::Address, Some(untrusted)),
        ("plain", Step::Plain(plain.clone()), None),
        ("browser", browser, None),
        ("link", Step::Link(link(https, "grace@example.com")), None),
        (
            "link-plain",
            Step::Link(link(plain, "grace@example.com")),
            None,
        ),
        ("connected", Step::Connected(Box::new(connected)), None),
    ]
}

/// It is there before any workspace that could give its texts.
#[gpui::test]
fn the_first_window_has_every_text_in_every_language(cx: &mut TestAppContext) {
    use local::{Stage, State, Trouble};
    let https = Address::parse("work.example.com").unwrap();
    let plain = Address::parse("http://192.168.1.20:3010").unwrap();
    let (address, _asked) = workspace(vec![session_answer()]);
    let session = connect(&address);
    let (view, cx) = open(cx, Arc::default(), Language::English);
    until(&view, cx, |view| matches!(view.step, Step::Address));
    ows_ui::texts::foreign();
    let full = Trouble {
        text: "shell.local.error.full",
        names: "1.2 GB".into(),
    };
    let stages = [
        Stage::Fetching {
            had: 81 << 20,
            size: 196 << 20,
            left: Some(130),
        },
        Stage::Starting,
    ];
    for language in Language::ALL {
        view.update(cx, |view, cx| view.speak(language, cx));
        for (_, step, problem) in steps(&https, &plain, &session) {
            view.update(cx, |view, cx| {
                view.go(step, cx);
                view.problem = problem;
            });
            cx.run_until_parked();
        }
        let states = stages.clone().map(|stage| State::Under { stage, part: 29 });
        let offer = ows_computer::local::Offer::pretended(196 << 20, 724 << 20);
        let more = [State::Offered(offer), State::Failed(full.clone())];
        for state in states.into_iter().chain(more) {
            cx.update(|_, cx| Here::pretend(state, None, cx));
            view.update(cx, |view, cx| view.go(Step::Local, cx));
            cx.run_until_parked();
        }
        let foreign = ows_ui::texts::foreign();
        assert!(foreign.is_empty(), "{language:?} lacks {foreign:?}");
    }
}

/// Draws each step into a picture, as the system's own fonts and renderer do, for a person to look at:
/// `OWS_PICTURES=<directory> cargo test -p ows-desktop -- --ignored pictures`. Windows has no renderer without a screen.
#[test]
#[ignore = "needs a graphics device and a directory for the pictures"]
fn pictures() {
    let directory = std::path::PathBuf::from(
        std::env::var("OWS_PICTURES").expect("OWS_PICTURES names a directory"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let https = Address::parse("work.example.com").unwrap();
    let plain = Address::parse("http://192.168.1.20:3010").unwrap();
    let (address, _asked) = workspace(vec![session_answer()]);
    let session = Client::default()
        .connect(&address, CODE, None)
        .ok()
        .unwrap();
    use local::{Stage, State, Trouble};
    use ows_computer::local::Offer;
    let looks = [
        ("clear:light", Language::Chinese, 880., 640.),
        ("clear:dark", Language::English, 880., 640.),
        ("slack.plum:light", Language::English, 420., 640.),
        ("slack.emerald:dark", Language::Chinese, 860., 526.),
        ("clear:light", Language::German, 880., 640.),
        ("clear:light", Language::Japanese, 880., 640.),
        ("clear:light", Language::Russian, 420., 640.),
        ("clear:light", Language::Arabic, 880., 640.),
    ];
    for (look, language, width, height) in looks {
        // The Mac's platform exists on the main thread alone, and a test runs on another.
        #[cfg(target_os = "macos")]
        let fonts = Arc::new(gpui_platform_apple::AppleTextSystem::new());
        #[cfg(not(target_os = "macos"))]
        let fonts = gpui_platform::current_platform(true).text_system();
        let mut cx = gpui::HeadlessAppContext::with_platform(
            fonts,
            Arc::new(ows_ui::assets::Assets),
            gpui_platform::current_headless_renderer,
        );
        cx.allow_parking();
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::texts();
            ows_shell::init();
            Look::parse(look).unwrap().apply(cx);
        });
        let services = services(Arc::default(), Store::in_memory(), language);
        cx.update(|cx| ows_ui::begin_in(language, cx));
        let mut view = None;
        let window = cx
            .open_window(gpui::size(px(width), px(height)), |window, cx| {
                let first_run = cx.new(|cx| FirstRun::new(services, window, cx));
                view = Some(first_run.clone());
                cx.new(|cx| Root::new(first_run, window, cx))
            })
            .unwrap();
        let view = view.unwrap();
        cx.simulate_window_scale_factor_change(window.into(), 2.);
        cx.run_until_parked();
        for (name, step, problem) in steps(&https, &plain, &session) {
            cx.update_entity(&view, |view, cx| {
                view.go(step, cx);
                view.problem = problem;
            });
            cx.run_until_parked();
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
            let file = format!("{name}-{}-{language:?}.png", look.replace([':', '.'], "-"));
            cx.capture_screenshot(window.into())
                .unwrap()
                .save(directory.join(file))
                .unwrap();
        }
        let mut shows =
            |name: &str, step: Step, state: Option<State>, change: &dyn Fn(&mut FirstRun)| {
                cx.update(|cx| {
                    if let Some(state) = state {
                        Here::pretend(state, None, cx);
                    }
                });
                cx.update_entity(&view, |view, cx| {
                    view.go(step, cx);
                    change(view);
                });
                cx.run_until_parked();
                cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                    .unwrap();
                let file = format!("{name}-{}-{language:?}.png", look.replace([':', '.'], "-"));
                cx.capture_screenshot(window.into())
                    .unwrap()
                    .save(directory.join(file))
                    .unwrap();
            };
        let as_it_is = |_: &mut FirstRun| {};
        let offer = Offer::pretended(196 << 20, 724 << 20);
        let fetching = Stage::Fetching {
            had: 81 << 20,
            size: 196 << 20,
            left: Some(130),
        };
        let full = Trouble {
            text: "shell.local.error.full",
            names: "1.2 GB".into(),
        };
        shows("new", Step::Address, Some(State::Still), &as_it_is);
        shows("new-problem", Step::Address, None, &|view| {
            view.problem = Some(problem_of(Failure::Untrusted, &https));
        });
        shows("known", Step::Known(https.clone()), None, &as_it_is);
        let moved = problem_of(Failure::Elsewhere("https://new.example.com".into()), &https);
        shows("moved", Step::Known(https.clone()), None, &|view| {
            view.problem = Some(moved.clone());
        });
        for (name, state) in [
            ("local-1-offer", State::Offered(offer)),
            (
                "local-2-under",
                State::Under {
                    stage: fetching,
                    part: 29,
                },
            ),
            ("local-3-failed", State::Failed(full)),
        ] {
            shows(name, Step::Local, Some(state), &as_it_is);
        }
        let open = Connected {
            address: https.clone(),
            session: None,
            local: false,
            notice: None,
            lost: false,
        };
        shows("add", Step::Address, None, &|view| {
            view.before = Some(Box::new(open.clone()));
        });
        // The menu of the languages, which a press at the end of the first line opens.
        shows("languages", Step::Address, None, &|view| view.before = None);
        let across = if language.is_from_the_right() {
            48.
        } else {
            width - 48.
        };
        let position = gpui::point(px(across), px(22.));
        cx.update_window(window.into(), |_, window, cx| {
            let (button, modifiers) = (gpui::MouseButton::Left, Modifiers::none());
            let down = gpui::MouseDownEvent {
                button,
                position,
                modifiers,
                click_count: 1,
                first_mouse: false,
            };
            let up = gpui::MouseUpEvent {
                button,
                position,
                modifiers,
                click_count: 1,
            };
            window.dispatch_event(gpui::PlatformInput::MouseDown(down), cx);
            window.dispatch_event(gpui::PlatformInput::MouseUp(up), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        let file = format!(
            "languages-{}-{language:?}.png",
            look.replace([':', '.'], "-")
        );
        cx.capture_screenshot(window.into())
            .unwrap()
            .save(directory.join(file))
            .unwrap();
        drop(view);
    }
}
