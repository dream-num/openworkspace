//! The first window: which workspace, who the person is there, and what is connected; and the way to another one of
//! theirs. What it does is in `apps/desktop/DESIGN.md`, "Finding a workspace" and "Handing the session over".

use futures_channel::oneshot;
use gpui::{
    AnyElement, AnyWindowHandle, App, ClipboardItem, Context, Div, Entity, EventEmitter,
    FocusHandle, FontWeight, Hsla, KeyDownEvent, Render, Role, SharedString, Stateful, Styled,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    WindowExt,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
    spinner::Spinner,
};
use ows_client::{
    Address, AddressError, CallError, Client, Failure, Handover, Known, Link, Refusal, Session,
    Store, Vault,
    handover::{Answer, PATIENCE, Stop},
    workspaces,
};
use ows_computer::notify::Allowed;
use ows_shell::{
    Ended, Shell,
    announce::System,
    demo::{Finish, Story},
    local::{self, Here, Ready},
};
use ows_ui::{
    Named, Paints, Sides,
    parts::{self, Pressed, column, glyph, row, symbol},
    pick::small_choice_button,
    pieces,
    texts::Language,
    when::size,
};
use std::{sync::Arc, thread, time::Duration};

/// What the window needs of the world outside it.
#[derive(Clone)]
pub struct Services {
    pub client: Client,
    pub vault: Arc<dyn Vault>,
    pub store: Store,
    pub language: Language,
    /// The address somebody gave this computer beforehand (`ows_computer::preset`).
    pub preset: Option<Address>,
    /// The computer's name, for the page's question.
    pub device: String,
}

enum Step {
    /// The person enters the address of their workspace.
    Address,
    /// An in-memory example has no address, session, or remembered workspace.
    Demo(Entity<Shell>),
    AddressHelp,
    /// The address is known, and the person signs in there.
    Known(Address),
    /// Asking the address, or exchanging a code.
    Waiting {
        text: &'static str,
        /// What the person can do about it, where it takes long.
        hint: Option<&'static str>,
    },
    /// The person is told that the address would not be encrypted.
    Plain(Address),
    Browser {
        address: Address,
        page: String,
        setup: bool,
    },
    /// A link asks. Nothing was sent to its address yet.
    Link(Link),
    /// The workspace on this computer: what it takes, how far it is, or why it does not run.
    Local,
    Connected(Box<Connected>),
}

impl Step {
    fn waiting(text: &'static str) -> Self {
        Self::Waiting { text, hint: None }
    }
}

/// Someone is connected. It is also the event that opens the workspace.
#[derive(Clone)]
pub struct Connected {
    pub address: Address,
    /// None where the workspace has no accounts.
    pub session: Option<Session>,
    /// It runs on this computer, and the client starts and ends it.
    pub local: bool,
    /// What the person has to know about it.
    pub notice: Option<&'static str>,
    /// Nothing answered when the session of the last start was tried just now.
    pub lost: bool,
}
impl EventEmitter<Connected> for FirstRun {}

impl Connected {
    fn anonymous(address: Address) -> Self {
        Self {
            address,
            session: None,
            local: false,
            notice: None,
            lost: false,
        }
    }
}

impl Services {
    /// Reuse the same session checks whether the window is already open or still being built.
    pub fn restore(&self, known: Known, unlocked: oneshot::Sender<()>) -> Option<Connected> {
        if known.account.is_none() {
            return Some(Connected::anonymous(known.address));
        }
        let session = self.vault.kept(&known.address).ok().flatten()?;
        // The network check can take much longer than the keychain itself.
        let _ = unlocked.send(());
        let stands = self.client.stands(&session);
        if stands == Ok(false) {
            return None;
        }
        Some(Connected {
            address: session.address().clone(),
            session: Some(session),
            local: known.local,
            notice: None,
            lost: stands.is_err(),
        })
    }
}

/// An error: a text, and the address it names where it names one.
#[derive(Clone)]
struct Problem {
    text: &'static str,
    address: String,
    /// The address without encryption, where that may be why nothing answered.
    plain: Option<Address>,
    /// Where the address leads, which may be the workspace's new one.
    moved: Option<Address>,
}
impl Problem {
    fn new(text: &'static str, address: String) -> Self {
        Self {
            text,
            address,
            plain: None,
            moved: None,
        }
    }
}

/// How long the start looks for the last session before it says so.
const QUIET: Duration = Duration::from_millis(400);

/// A keychain that takes longer than this for the last session is asking the person, in a window of the system's own.
const ASKS: Duration = Duration::from_secs(2);

pub struct FirstRun {
    services: Services,
    input: Entity<InputState>,
    window: AnyWindowHandle,
    step: Step,
    /// Has the focus while there is nothing to write in, so that Enter does the one thing there is to do.
    keys: FocusHandle,
    /// The address that is offered: where the person signed out, or what this computer was given.
    known: Option<Address>,
    /// The workspace that stays open while the person looks at another, or a link asks to connect to one.
    before: Option<Box<Connected>>,
    problem: Option<Problem>,
    /// A link that came while the session of the last start is still looked at, which would be lost to it.
    early: Option<Link>,
    preset_early: Option<Address>,
    resuming: bool,
    /// For the first moment nothing is said of the last session. Most often it is found, or missing, before one can read
    /// that it is looked for.
    quiet: bool,
    /// Raised by whatever the person does. An answer to an earlier turn is dropped.
    turn: usize,
    stop: Option<Stop>,
    _subscriptions: Vec<Subscription>,
}

fn problem_of(failure: Failure, address: &Address) -> Problem {
    let plain =
        (address.is_private() && !address.is_this_computer()).then(|| address.unencrypted());
    let mut moved = None;
    let (text, address, plain) = match failure {
        Failure::Unreachable => ("error.unreachable", address.name(), plain),
        Failure::Untrusted => ("error.untrusted", address.name(), plain),
        Failure::NotAWorkspace => ("error.notAWorkspace", address.name(), None),
        Failure::Elsewhere(to) => {
            // Never to less protection than what was asked for.
            moved = Address::parse(&to).ok().filter(Address::is_private);
            let name = moved.as_ref().map_or(to, Address::name);
            ("error.elsewhere", name, None)
        }
        Failure::WorkspaceTooOld => ("error.workspaceTooOld", address.name(), None),
        Failure::ClientTooOld => ("error.clientTooOld", address.name(), None),
        Failure::AnotherAccount => ("error.anotherAccount", address.name(), None),
        Failure::Refused(refusal) => {
            let text = match refusal {
                Refusal::Code | Refusal::Session => "error.code",
                Refusal::Off => "error.off",
                Refusal::Encryption => "error.encryption",
                Refusal::Address | Refusal::Other => "error.refused",
            };
            (text, address.name(), None)
        }
    };
    Problem {
        text,
        address,
        plain,
        moved,
    }
}

/// A workspace beside the address that did not answer, for somebody who left out its port: the first in the order of
/// `Address::nearby` that says it is one. Nothing of the person's is sent.
fn nearby(client: &Client, address: &Address) -> Option<(Address, bool)> {
    let places = address.nearby();
    let found = thread::scope(|scope| {
        let asked = places.iter().map(|at| scope.spawn(|| client.find(at).ok()));
        let asked: Vec<_> = asked.collect();
        let mut found = asked.into_iter().map(|one| one.join().ok().flatten());
        found.find_map(|found| found)
    });
    found.map(|(address, found)| (address, found.sign_in))
}

/// Where the project says what the workspace is, and how to run one.
const ABOUT: &str = "https://openworkspace.io/";
/// The person's language, where they chose one in the first window. An account's own comes before it.
const LANGUAGE: &str = "language";

/// The language of the first window: what the person chose there, or the computer's.
pub fn language(store: &Store) -> Language {
    let chosen: Option<String> = store.choice(LANGUAGE);
    chosen.map_or_else(Language::of_system, |tag| Language::of([tag]))
}

/// A button the tests find by its id.
fn button(id: &'static str) -> Button {
    parts::button(id).debug_selector(|| id.to_owned()).named(id)
}

/// A title of several short clauses goes on in the next line between two of them, and never within one.
fn by_clause(title: &str) -> Div {
    let clauses = title.split_inclusive(['.', '，', '。']).map(str::trim);
    row()
        .flex_wrap()
        .justify_center()
        // The marks of Chinese and Japanese bring their own room.
        .when(!title.contains(['，', '。']), |row| row.gap_x(px(6.)))
        .children(clauses.map(|clause| div().max_w_full().says(clause.to_owned())))
}

/// What an address looks like. It begins with one, in Arabic too, and is read from the right there.
fn example(language: Language) -> SharedString {
    let words = language.text("address.placeholder");
    if language.is_from_the_right() {
        return ows_ui::flow::marked(&words).into();
    }
    words
}

impl FirstRun {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = example(services.language);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        input.update(cx, |input, cx| input.focus(window, cx));
        let entered =
            cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter { .. } => this.submit(cx),
                    // What the address is read as is said under the field.
                    InputEvent::Change => {
                        this.problem = None;
                        cx.notify();
                    }
                    _ => {}
                },
            );
        let here = Here::of(cx);
        let changed = cx.observe(&here, |this, _, cx| {
            if matches!(this.step, Step::Local | Step::Address | Step::Known(_)) {
                cx.notify();
            }
        });
        let ready = cx.subscribe(&here, |this, _, ready: &Ready, cx| {
            let came_back_elsewhere = match &this.step {
                Step::Local => true,
                // It had to begin again, and somebody else has its port now.
                Step::Connected(open) => open.local && open.address != ready.0,
                _ => false,
            };
            if came_back_elsewhere {
                this.tell_of_it(cx);
                this.enter_local(ready.0.clone(), cx);
            }
        });
        let mut this = Self {
            services,
            input,
            window: window.window_handle(),
            step: Step::Address,
            keys: cx.focus_handle(),
            known: None,
            before: None,
            problem: None,
            early: None,
            preset_early: None,
            resuming: true,
            quiet: true,
            turn: 0,
            stop: None,
            _subscriptions: vec![entered, changed, ready],
        };
        this.known = this.offered();
        // A saved workspace without accounts connects synchronously. Give Home
        // time to subscribe before it emits the connection that opens queued files.
        cx.defer_in(window, |this, _, cx| {
            // Home may already have taken the connection prepared while the window opened.
            if this.turn == 0 {
                this.resume(cx);
            }
        });
        this
    }

    /// Moves on to `step`. Whatever was waited for before no longer counts.
    fn go(&mut self, step: Step, cx: &mut Context<Self>) {
        if matches!(self.step, Step::Demo(_)) {
            ows_ui::Workspace::end(cx);
            ows_ui::speak(self.services.language, cx);
            ows_shell::signed_out_menus(cx);
        }
        self.turn += 1;
        if let Some(stop) = self.stop.take() {
            stop.stop();
        }
        self.problem = None;
        self.step = step;
        if matches!(self.step, Step::Known(_)) {
            let (window, keys) = (self.window, self.keys.clone());
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, cx| keys.focus(window, cx));
            });
        }
        cx.notify();
    }

    /// Where the person begins: with the address that is known, or by entering one.
    fn begin(&mut self, cx: &mut Context<Self>) {
        let step = match &self.known {
            Some(address) => Step::Known(address.clone()),
            None => Step::Address,
        };
        self.go(step, cx);
    }

    fn fail(&mut self, problem: Problem, cx: &mut Context<Self>) {
        self.begin(cx);
        self.problem = Some(problem);
    }

    /// The address that was known before they went to enter another.
    fn offered(&self) -> Option<Address> {
        let last = workspaces::last(&self.services.store);
        last.or_else(|| self.services.preset.clone())
    }

    /// The person enters an address, though one is known.
    fn enter_another(&mut self, cx: &mut Context<Self>) {
        self.known = None;
        self.go(Step::Address, cx);
        self.fill_in("", cx);
    }

    /// Another workspace beside the one that is open, which stays.
    pub fn add(&mut self, cx: &mut Context<Self>) {
        self.set_aside();
        self.enter_another(cx);
    }

    fn set_aside(&mut self) {
        if let Step::Connected(connected) = &self.step {
            self.before = Some(connected.clone());
        }
    }

    /// Goes to a workspace the person is signed in to, or lets them sign in there where that has ended.
    pub fn switch(&mut self, to: Known, cx: &mut Context<Self>) {
        self.set_aside();
        self.open_known(to, cx);
    }

    /// A workspace somebody names, by a link or beforehand. Nothing was sent to its address yet.
    pub fn offer(&mut self, address: Address, cx: &mut Context<Self>) {
        if self.resuming {
            self.preset_early = Some(address);
            return;
        }
        if self
            .connected_to()
            .is_some_and(|here| here.address == address)
        {
            return;
        }
        match workspaces::of(&self.services.store, &address) {
            Some(known) => self.switch(known, cx),
            None => {
                self.set_aside();
                self.known = Some(address);
                self.begin(cx);
            }
        }
    }

    /// The workspace on this computer: opened where there is one, and otherwise the person sees what it takes.
    pub fn local(&mut self, cx: &mut Context<Self>) {
        self.set_aside();
        self.go(Step::Local, cx);
        let here = Here::of(cx);
        let runs = match &here.read(cx).state {
            local::State::Runs(address) => Some(address.clone()),
            _ => None,
        };
        if let Some(address) = runs {
            return self.enter_local(address, cx);
        }
        let tag = self.services.language.tag();
        here.update(cx, |here, cx| {
            if here.is_here() {
                here.start(tag, local::zone(), cx);
            } else if !matches!(here.state, local::State::Offered(_)) {
                here.ask(cx);
            }
        });
    }

    fn enter_local(&mut self, address: Address, cx: &mut Context<Self>) {
        match Here::of(cx).read(cx).access.clone() {
            local::Access::Setup(token) => return self.ask(address, Some(token), cx),
            local::Access::SignIn => {
                if let Some(known) = workspaces::local(&self.services.store)
                    && known.address == address
                    && known.account.is_some()
                {
                    return self.restore_known(known, cx);
                }
                return self.ask(address, None, cx);
            }
            local::Access::Personal => {}
        }
        let connected = Connected {
            address,
            session: None,
            local: true,
            notice: None,
            lost: false,
        };
        self.connected(connected, cx);
    }
    /// The person may have gone on with something else while it was fetched.
    fn tell_of_it(&self, cx: &mut Context<Self>) {
        let is_in_front = cx.active_window().is_some();
        if let Some(system) = System::of(cx).filter(|_| !is_in_front) {
            let services = &self.services;
            system
                .read(cx)
                .local_is_ready(&services.store, services.language);
        }
    }

    fn speak(&mut self, language: Language, cx: &mut Context<Self>) {
        self.services.language = language;
        self.services.store.choose(LANGUAGE, &language.tag());
        ows_ui::begin_in(language, cx);
        ows_shell::signed_out_menus(cx);
        let (window, input) = (self.window, self.input.clone());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let hint = example(language);
                input.update(cx, |input, cx| input.set_placeholder(hint, window, cx));
                window.set_window_title(&language.text("window.title"));
            });
        });
        cx.notify();
    }
    pub fn language(&self) -> Language {
        self.services.language
    }

    /// Does blocking work off the main thread, and hands its answer on unless the person has moved on since.
    fn aside<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(Services) -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let (services, turn) = (self.services.clone(), self.turn);
        let done = cx.background_spawn(async move { work(services) });
        cx.spawn(async move |this, cx| {
            let answer = done.await;
            this.update(cx, |this, cx| {
                if this.turn == turn {
                    then(this, answer, cx);
                }
            })
        })
        .detach_and_log_err(cx);
    }

    /// Opens the workspace that was open last, where the person is still signed in there.
    fn resume(&mut self, cx: &mut Context<Self>) {
        let Some(last) = workspaces::all(&self.services.store).into_iter().next() else {
            self.go(Step::waiting("working"), cx);
            return self.resumed(cx);
        };
        self.wait_quietly(cx);
        self.open_known(last, cx);
    }

    fn wait_quietly(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(QUIET).await;
            this.update(cx, |this, cx| {
                this.quiet = false;
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
    }

    /// Opens a workspace the person was signed in to.
    fn open_known(&mut self, known: Known, cx: &mut Context<Self>) {
        if known.local {
            self.local(cx);
            // A running server may already be restoring a saved account. Its async result owns this turn.
            if !matches!(self.step, Step::Waiting { .. }) {
                self.resumed(cx);
            }
            return;
        }
        self.restore_known(known, cx);
    }

    fn restore_known(&mut self, known: Known, cx: &mut Context<Self>) {
        self.go(Step::waiting("working"), cx);
        if known.account.is_none() {
            self.connected(Connected::anonymous(known.address), cx);
            return self.resumed(cx);
        }
        let (unlocked, keys) = oneshot::channel();
        self.wait_for_keychain(keys, cx);
        let address = known.address.clone();
        self.aside(
            move |services| services.restore(known, unlocked),
            move |this, connection, cx| {
                if let Some(connection) = connection {
                    this.connected(connection, cx);
                } else {
                    this.lost_session(address, cx);
                }
                this.resumed(cx);
            },
            cx,
        );
    }

    fn wait_for_keychain(&self, mut keys: oneshot::Receiver<()>, cx: &mut Context<Self>) {
        let turn = self.turn;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ASKS).await;
            if !matches!(keys.try_recv(), Ok(None)) {
                return Ok(());
            }
            this.update(cx, |this, cx| {
                if this.turn == turn {
                    this.keychain_asks(cx);
                }
            })?;
            let _ = keys.await;
            this.update(cx, |this, cx| {
                if this.turn == turn {
                    this.step = Step::waiting("working");
                    cx.notify();
                }
            })
        })
        .detach_and_log_err(cx);
    }

    pub fn restoring(&mut self, keys: oneshot::Receiver<()>, cx: &mut Context<Self>) -> usize {
        self.go(Step::waiting("working"), cx);
        self.wait_quietly(cx);
        self.wait_for_keychain(keys, cx);
        self.turn
    }

    /// Home already owns this opening, so there is no second Connected event.
    pub fn restored(
        &mut self,
        turn: usize,
        address: Address,
        connection: Option<&Connected>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.turn != turn {
            return false;
        }
        match connection {
            Some(connection) => self.remember(connection.clone(), cx),
            None => self.lost_session(address, cx),
        }
        self.resumed(cx);
        connection.is_some()
    }

    /// Nobody is signed in at an address any more. It is the one that is offered, with a word about why.
    fn lost_session(&mut self, address: Address, cx: &mut Context<Self>) {
        workspaces::left(&self.services.store, &address);
        let of = address.clone();
        cx.background_spawn({
            let vault = self.services.vault.clone();
            async move {
                let _ = vault.forget(&of);
            }
        })
        .detach();
        let problem = Problem::new("error.expired", address.name());
        self.known = Some(address);
        self.fail(problem, cx);
    }

    /// The keychain has not given the last session yet, so the person is told where to look.
    fn keychain_asks(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Waiting {
            text: "working",
            hint: Some("working.keychain"),
        };
        cx.notify();
    }

    /// The start is over: a workspace opens, or the person says which. A link that came early is next.
    fn resumed(&mut self, cx: &mut Context<Self>) {
        (self.resuming, self.quiet) = (false, false);
        if matches!(self.step, Step::Waiting { .. }) {
            self.begin(cx);
        }
        if let Some(address) = self.preset_early.take() {
            self.offer(address, cx);
        }
        if let Some(link) = self.early.take() {
            self.open_link(link, cx);
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.step, Step::Address) {
            return;
        }
        let typed = self.input.read(cx).value();
        match Address::in_text(&typed) {
            Ok(address) => self.sign_in(address, cx),
            Err(AddressError::Empty) => self.fail(Problem::new("error.empty", String::new()), cx),
            Err(AddressError::Invalid) => {
                self.fail(Problem::new("error.invalid", String::new()), cx)
            }
        }
    }

    /// Looks what is at an address. Where nothing protects the way there, the person is asked first.
    fn sign_in(&mut self, address: Address, cx: &mut Context<Self>) {
        if address.is_private() {
            self.find(address, cx);
        } else {
            self.go(Step::Plain(address), cx);
        }
    }

    /// How the address is read, where that is not what stands in the field.
    fn read_as(&self, cx: &App) -> Option<Address> {
        let typed = self.input.read(cx).value();
        let typed = typed.trim().trim_end_matches('/').to_lowercase();
        let address = Address::in_text(&typed).ok()?;
        (typed != address.name() && typed != address.to_string()).then_some(address)
    }

    fn find(&mut self, address: Address, cx: &mut Context<Self>) {
        self.go(Step::waiting("searching"), cx);
        let asked = address.clone();
        self.aside(
            move |services| {
                let found = services.client.find(&asked);
                let near = match &found {
                    Err(Failure::Unreachable | Failure::Untrusted | Failure::NotAWorkspace) => {
                        nearby(&services.client, &asked)
                    }
                    _ => None,
                };
                (found, near)
            },
            move |this, (found, near), cx| match (found, near) {
                (Ok((address, found)), _) => this.found(address, found.sign_in, cx),
                // Without encryption it is asked for first, as where the person had written so.
                (Err(_), Some((near, _))) if !near.is_private() => this.go(Step::Plain(near), cx),
                (Err(_), Some((near, sign_in))) => this.found(near, sign_in, cx),
                (Err(failure), None) => this.fail(problem_of(failure, &address), cx),
            },
            cx,
        );
    }

    fn found(&mut self, address: Address, sign_in: bool, cx: &mut Context<Self>) {
        if sign_in {
            return self.ask(address, None, cx);
        }
        let connected = Connected {
            address,
            session: None,
            local: false,
            notice: None,
            lost: false,
        };
        self.connected(connected, cx);
    }

    /// Asks the person in their browser, and waits there for the code.
    fn ask(&mut self, address: Address, token: Option<String>, cx: &mut Context<Self>) {
        let begun = Handover::begin(address.clone()).and_then(|handover| {
            let page = match &token {
                Some(token) => handover.setup_page(&self.services.device, token)?,
                None => handover.page(&self.services.device)?,
            };
            Ok((page, handover))
        });
        let Ok((page, handover)) = begun else {
            return self.fail(Problem::new("error.system", String::new()), cx);
        };
        cx.open_url(&page);
        self.go(
            Step::Browser {
                address: address.clone(),
                page,
                setup: token.is_some(),
            },
            cx,
        );
        self.stop = Some(handover.stop());
        // It may wait for minutes, so it gets a thread of its own and none of the pool's.
        let (answered, answer) = oneshot::channel();
        thread::spawn(move || {
            drop(answered.send(handover.wait(PATIENCE).unwrap_or(Answer::Stopped)))
        });
        let turn = self.turn;
        cx.spawn(async move |this, cx| {
            let answer = answer.await.unwrap_or(Answer::Stopped);
            this.update(cx, |this, cx| {
                if this.turn != turn {
                    return;
                }
                crate::show(cx);
                match answer {
                    Answer::Approved { code, verifier } => {
                        let to = address.clone();
                        let connect =
                            move |client: &Client| client.connect(&to, &code, Some(&verifier));
                        this.exchange(address, connect, cx)
                    }
                    Answer::Declined => {
                        if matches!(this.step, Step::Browser { setup: true, .. }) {
                            Here::of(cx).update(cx, |here, _| here.access = local::Access::SignIn);
                        }
                        this.fail(Problem::new("error.declined", String::new()), cx)
                    }
                    // The person may still be working in the browser after the listener times out.
                    Answer::Stopped => this.begin(cx),
                }
            })
        })
        .detach_and_log_err(cx);
    }

    fn exchange(
        &mut self,
        address: Address,
        connect: impl FnOnce(&Client) -> Result<Session, Failure> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.go(Step::waiting("working"), cx);
        self.aside(
            move |services| {
                let session = connect(&services.client)?;
                let kept = services.vault.keep(&session).is_ok();
                Ok((session, kept))
            },
            move |this, connected, cx| match connected {
                Ok((session, kept)) => {
                    let connected = Connected {
                        address,
                        session: Some(session),
                        local: false,
                        notice: (!kept).then_some("connected.unkept"),
                        lost: false,
                    };
                    this.connected(connected, cx)
                }
                Err(failure) => this.fail(problem_of(failure, &address), cx),
            },
            cx,
        );
    }

    fn fill_in(&self, text: &str, cx: &mut Context<Self>) {
        let (window, input, text) = (self.window, self.input.clone(), text.to_owned());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                input.update(cx, |input, cx| {
                    input.set_value(text, window, cx);
                    input.focus(window, cx);
                });
            });
        });
    }

    /// Opens a workspace. Whoever is signed in elsewhere stays so, and goes back there by the menu under their picture.
    fn connected(&mut self, mut connected: Connected, cx: &mut Context<Self>) {
        let here = Here::of(cx);
        if matches!(&here.read(cx).state, local::State::Runs(address) if *address == connected.address)
        {
            connected.local = true;
            if connected.session.is_some() {
                here.update(cx, |here, _| here.access = local::Access::SignIn);
            }
        }
        cx.emit(connected.clone());
        self.remember(connected, cx);
    }

    fn remember(&mut self, mut connected: Connected, cx: &mut Context<Self>) {
        self.before = None;
        self.known = None;
        let known = Known {
            local: connected.local,
            ..Known::new(&connected.address, connected.session.as_ref())
        };
        workspaces::opened(&self.services.store, known);
        if !connected.local {
            Here::of(cx).update(cx, |here, cx| {
                if matches!(here.access, local::Access::Personal) {
                    here.stop(cx);
                }
            });
        }
        connected.lost = false;
        self.go(Step::Connected(Box::new(connected)), cx);
    }

    /// The page the person is asked on, while they are.
    #[cfg(test)]
    pub fn page(&self) -> Option<String> {
        match &self.step {
            Step::Browser { page, .. } => Some(page.clone()),
            _ => None,
        }
    }

    /// Where the person is connected, to begin there again.
    pub fn connected_to(&self) -> Option<Connected> {
        match &self.step {
            Step::Connected(connected) => Some(Connected::clone(connected)),
            _ => None,
        }
    }
    /// Whether the window is the first run's: always, but for someone who is connected.
    pub fn asks(&self) -> bool {
        !matches!(self.step, Step::Connected(_))
    }

    pub fn showing_demo(&self) -> bool {
        matches!(self.step, Step::Demo(_))
    }

    /// The workspace could not be opened, and nothing of it was kept from the last time.
    pub fn not_opened(&mut self, error: &CallError, cx: &mut Context<Self>) {
        match (&mut self.step, error) {
            (Step::Connected(_), CallError::SignedOut) => self.expired(cx),
            (Step::Connected(connected), _) => {
                connected.notice = Some("connected.offline");
                cx.notify();
            }
            _ => {}
        }
    }

    /// The session ended while the workspace was open.
    pub fn expired(&mut self, cx: &mut Context<Self>) {
        if let Step::Connected(connected) = &self.step {
            self.lost_session(connected.address.clone(), cx);
        }
    }

    /// A cancelled wizard may have consumed the one-time link. Restart to obtain the current setup state.
    fn stop_setup(&self, cx: &mut App) {
        if matches!(self.step, Step::Browser { setup: true, .. }) {
            Here::of(cx).update(cx, |here, cx| here.stop(cx));
        }
    }

    /// Back to the workspace that is open, or to where the person began.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.stop_setup(cx);
        if matches!(self.step, Step::Local) {
            Here::of(cx).update(cx, |here, cx| here.cancel(cx));
        }
        match self.before.take() {
            Some(before) => self.go(Step::Connected(before), cx),
            None => {
                self.known = self.offered();
                self.begin(cx);
                if self.resuming {
                    self.resumed(cx);
                }
            }
        }
    }

    /// A link of the page. It is shown and asked about, unless the client is at that address already: then its code
    /// is dropped, unused, and the window opens the place.
    pub fn open_link(&mut self, link: Link, cx: &mut Context<Self>) {
        crate::show(cx);
        if self.resuming {
            self.early = Some(link);
            return;
        }
        // They are signed in there already, as the same person: what the link hands over is not needed.
        let known = workspaces::of(&self.services.store, &link.address);
        let known = known.filter(|known| known.account.as_ref() == Some(&link.account));
        match &self.step {
            Step::Connected(connected) if connected.address == link.address => {}
            _ if known.is_some() => {
                if let Some(known) = known {
                    self.switch(known, cx);
                }
            }
            Step::Connected(connected) => {
                self.before = Some(connected.clone());
                self.go(Step::Link(link), cx)
            }
            _ => self.go(Step::Link(link), cx),
        }
    }

    fn again(&mut self, cx: &mut Context<Self>) {
        if let Step::Connected(connected) = &mut self.step {
            connected.notice = None;
            cx.emit(Connected::clone(connected));
            cx.notify();
        }
    }

    fn follow_link(&mut self, cx: &mut Context<Self>) {
        let Step::Link(link) = &self.step else { return };
        let link = link.clone();
        self.exchange(link.address.clone(), move |client| client.follow(&link), cx);
    }

    /// Maintenance closes the workspace without signing out or immediately restarting its server.
    pub fn pause_local(&mut self, cx: &mut Context<Self>) {
        self.before = None;
        self.enter_another(cx);
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        let Step::Connected(connected) = &self.step else {
            return;
        };
        let (session, address) = (connected.session.clone(), connected.address.clone());
        workspaces::left(&self.services.store, &address);
        if connected.local && session.is_none() {
            Here::of(cx).update(cx, |here, cx| here.stop(cx));
        }
        self.go(Step::waiting("working"), cx);
        self.aside(
            move |services| {
                // The computer forgets the session whether or not the workspace could be told.
                let _ = services.vault.forget(&address);
                session.map(|session| services.client.sign_out(&session))
            },
            |this, _, cx| this.begin_after(cx),
            cx,
        );
    }

    /// Takes everything the client keeps off this computer, and ends it: somebody is about to delete the program. What
    /// is in their folder for syncing are their own files, and stays.
    pub fn remove_all(&mut self, server: Option<local::Maintenance>, cx: &mut Context<Self>) {
        self.go(Step::waiting("removing"), cx);
        if let Some(action) = server {
            let done = Here::of(cx).update(cx, |here, cx| here.maintain(action, cx));
            cx.spawn(async move |this, cx| {
                let ok = done.await;
                let _ = this.update(cx, |this, cx| {
                    if ok {
                        this.clear_client(cx);
                    } else {
                        this.fail(
                            Problem::new("shell.local.maintenanceFailed", String::new()),
                            cx,
                        );
                    }
                });
            })
            .detach();
        } else {
            self.clear_client(cx);
        }
    }

    fn clear_client(&mut self, cx: &mut Context<Self>) {
        let all = workspaces::all(&self.services.store);
        self.aside(
            move |services| {
                for known in all {
                    if let Ok(Some(session)) = services.vault.kept(&known.address) {
                        let _ = services.client.sign_out(&session);
                    }
                    let _ = services.vault.forget(&known.address);
                }
                services.store.place()
            },
            |_, folder, cx| crate::end_for_good(folder, cx),
            cx,
        );
    }

    /// After signing out: another workspace the person is signed in to, or the one they left, to sign in there again.
    fn begin_after(&mut self, cx: &mut Context<Self>) {
        let mut others = workspaces::all(&self.services.store).into_iter();
        match others.next() {
            Some(other) => self.open_known(other, cx),
            None => {
                self.known = workspaces::last(&self.services.store);
                self.begin(cx);
            }
        }
    }

    fn text(&self, id: &str) -> SharedString {
        self.services.language.text(id)
    }
    fn text_at(&self, id: &str, address: &str) -> SharedString {
        self.services
            .language
            .text_with(id, &[("address", address.into())])
    }

    /// What a step is about: a picture, its title and what it asks, in the middle.
    fn head(
        &self,
        icon: impl IntoElement,
        title: &str,
        lead: Option<SharedString>,
        cx: &App,
    ) -> Div {
        let title = self.text(title);
        let heading = div()
            .id("title")
            .role(Role::Heading)
            .aria_level(1)
            .aria_label(title.clone())
            .text_size(px(24.))
            .line_height(px(32.))
            .font_weight(FontWeight::BOLD)
            .child(by_clause(&title));
        column()
            .items_center()
            .text_center()
            .child(icon)
            .child(heading.mt(px(20.)))
            .children(lead.map(|lead| Self::lead(lead, cx)))
    }

    fn lead(text: SharedString, cx: &App) -> Div {
        div()
            .mt(px(8.))
            .text_color(cx.paint().on_surface_variant)
            .says(text)
    }

    fn sign(&self, icon: &str, cx: &App) -> Div {
        pieces::soft_tile(icon, cx.paint().primary, 48., cx)
    }

    /// Words on a ground that says how they are meant, with an icon before them.
    fn told(
        id: &'static str,
        icon: &str,
        text: SharedString,
        (ground, ink): (Hsla, Hsla),
    ) -> Stateful<Div> {
        row()
            .id(id)
            .debug_selector(move || id.to_owned())
            .aria_label(text.clone())
            .items_start()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(ground)
            .text_color(ink)
            .child(symbol(icon).size(px(18.)).flex_none().mt(px(1.)))
            .child(div().flex_1().min_w_0().says(text))
    }

    fn problem(&self, cx: &mut Context<Self>) -> Option<Div> {
        let problem = self.problem.as_ref()?;
        let paint = cx.paint();
        let text = self.text_at(problem.text, &problem.address);
        let colors = (paint.error_container, paint.on_error_container);
        let told = Self::told("problem", "error", text, colors).role(Role::Alert);
        let plain = problem.plain.clone().map(|address| {
            button("plain")
                .w_full()
                .label(self.text("plain.connect"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.go(Step::Plain(address.clone()), cx);
                }))
        });
        Some(column().gap(px(12.)).child(told).children(plain))
    }

    /// Where the address leads elsewhere, going there is the one thing to do, and trying it again is not.
    fn onward(&self, go: Button, cx: &mut Context<Self>) -> Button {
        let moved = self
            .problem
            .as_ref()
            .and_then(|problem| problem.moved.clone());
        let Some(address) = moved else { return go };
        button("moved")
            .primary()
            .label(self.text_at("address.use", &address.name()))
            .on_click(cx.listener(move |this, _, _, cx| this.sign_in(address.clone(), cx)))
    }

    /// Something else the person can do here, as a quiet line.
    fn also(&self, id: &'static str, text: &str, cx: &mut Context<Self>) -> Button {
        let ink = cx.paint().on_surface_variant;
        button(id).ghost().text_color(ink).label(self.text(text))
    }

    /// The field for the address, and how it is read where it was written another way.
    fn field(&self, help: bool, cx: &mut Context<Self>) -> Div {
        let muted = cx.paint().on_surface_variant;
        let field = parts::input(&self.input, cx)
            .aria_label(self.text("address.label"))
            .prefix(symbol("language").size(px(18.)).text_color(muted));
        let read = self.read_as(cx).map(|address| {
            // An address without encryption says so.
            let whole = address.to_string();
            let name = if address.is_private() {
                address.name()
            } else {
                whole
            };
            div()
                .debug_selector(|| "read-as".to_owned())
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(muted)
                .says(self.text_at("address.readAs", &name))
        });
        column()
            .relative()
            .gap(px(6.))
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .says(self.text("address.label")),
                    )
                    .when(help, |line| {
                        line.child(
                            self.also("address-help", "none.title", cx)
                                .h(px(28.))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.go(Step::AddressHelp, cx)),
                                ),
                        )
                    }),
            )
            .child(Styled::h(field, px(40.)))
            .children(read)
            .named("address")
    }

    /// The first start on a computer: what this is, the address, and what somebody without one can do.
    fn newcomer(&self, page: Div, cx: &mut Context<Self>) -> Div {
        let go = button("continue")
            .primary()
            .label(self.text("address.continue"))
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)));
        let go = self.onward(go, cx);
        // Whoever adds one, or takes another one than is offered, is no newcomer.
        let adds = self.before.is_some();
        let is_new = !adds && self.offered().is_none();
        let here = Here::of(cx).read(cx);
        let is_here = here.is_here();
        let is_known = workspaces::local(&self.services.store).is_some();
        let offers = here.is_offered() && !here.is_going() && !is_known;
        let local = offers.then(|| {
            // Who has a workspace does not try the product: they get a second one, for themselves.
            let local = if is_here {
                ("computer", "local.open", "local.open.lead")
            } else if is_new {
                ("computer", "none.local", "none.local.lead")
            } else {
                ("computer", "add.local", "add.local.lead")
            };
            self.choice("try-local", local, cx)
                .on_click(cx.listener(|this, _, _, cx| this.local(cx)))
        });
        if !is_new {
            let title = if adds { "add.title" } else { "known.other" };
            let lead = adds.then(|| self.text("add.lead"));
            // The sign of what is new, as over "New" in Drive.
            let sign = match adds {
                true => ows_ui::start::new_mark(48.).into_any_element(),
                false => parts::brand(48.).into_any_element(),
            };
            return page
                .child(self.head(sign, title, lead, cx))
                .child(self.field(false, cx))
                .children(self.problem(cx))
                .child(self.actions(Some(go), true, cx))
                .children(local.map(|local| {
                    let line = div().h(px(1.)).bg(cx.paint().divider_soft);
                    let local = div().mx(px(-12.)).child(local);
                    column().mb(px(-12.)).gap(px(12.)).child(line).child(local)
                }));
        }
        let paint = cx.paint();
        let about = self.also("about", "welcome.more", cx).h(px(28.));
        let about = about.on_click(|_, _, cx| cx.open_url(ABOUT));
        // A little wider than the fields, so that its last word does not stand alone.
        let lead = Self::lead(self.text("welcome.lead"), cx).mx(px(-12.));
        let head = self.head(parts::brand(48.), "welcome.title", None, cx);
        let head = head.child(lead);
        let demo = self
            .choice(
                "try-demo",
                ("space_dashboard-fill", "demo.try", "demo.lead"),
                cx,
            )
            .bg(paint.primary_container)
            .on_click(cx.listener(|this, _, _, cx| this.demo(cx)));
        let others = column()
            .mx(px(-12.))
            .mb(px(-12.))
            .gap(px(6.))
            .child(demo)
            .children(local);
        page.child(head.child(about.mt(px(6.))))
            .child(self.field(true, cx))
            .children(self.problem(cx))
            .child(self.actions(Some(go), false, cx))
            .child(others)
    }

    fn demo(&mut self, cx: &mut Context<Self>) {
        self.go(Step::waiting("demo.loading"), cx);
        self.aside(
            |services| Story::load(&services.client, services.language, ows_forms::header_bytes),
            |this, answer, cx| {
                let Ok(story) = answer else {
                    this.go(Step::Address, cx);
                    return;
                };
                let entries = crate::apps::all();
                let Ok(demo) = this
                    .window
                    .update(cx, |_, window, cx| story.open(entries, window, cx))
                else {
                    return;
                };
                this.go(Step::Demo(demo.clone()), cx);
                cx.subscribe(&demo, |first, _, how: &Finish, cx| {
                    first.finish_demo(*how, cx)
                })
                .detach();
                cx.subscribe(&demo, |first, _, _: &Ended, cx| {
                    first.finish_demo(Finish::Exit, cx)
                })
                .detach();
            },
            cx,
        );
    }

    fn finish_demo(&mut self, how: Finish, cx: &mut Context<Self>) {
        self.go(Step::Address, cx);
        let _ = self.window.update(cx, |_, window, cx| {
            window.close_all_dialogs(cx);
            window.clear_notifications(cx);
            if matches!(how, Finish::Exit) {
                self.input.update(cx, |input, cx| input.focus(window, cx));
            }
        });
        if matches!(how, Finish::Reset) {
            self.demo(cx);
        }
    }

    /// Another way on, as a line with its icon.
    fn choice(&self, id: &'static str, of: (&str, &str, &str), cx: &App) -> Stateful<Div> {
        let (icon, title, lead) = of;
        let paint = cx.paint();
        let title = self.text(title);
        row()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::Button)
            .aria_label(title.clone())
            .relative()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .child(
                symbol(icon)
                    .size(px(20.))
                    .text_color(paint.on_surface_variant),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(ows_ui::MEDIUM).says(title))
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(paint.on_surface_variant)
                            .says(self.text(lead)),
                    ),
            )
            .named(id)
    }

    /// The address is known, so one button is enough. It stands there in full: a link or a file's name may have
    /// brought it, and anyone can write those.
    fn known(&self, address: &Address, page: Div, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let to = address.clone();
        let was_here = workspaces::last(&self.services.store).as_ref() == Some(address);
        let label = if was_here {
            "known.again"
        } else {
            "known.signIn"
        };
        let whole = address.to_string();
        let name = if address.is_private() {
            address.name()
        } else {
            whole
        };
        let name = SharedString::from(name);
        let place = row()
            .id("known-address")
            .aria_label(name.clone())
            .justify_center()
            .gap(px(8.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(8.))
            // On a dark card the ground alone does not show.
            .border_1()
            .border_color(paint.divider_soft)
            .bg(paint.surface_container)
            .child(
                symbol("language")
                    .size(px(18.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            // Never cut: its end is what says whose it is.
            .child(div().min_w_0().font_weight(ows_ui::MEDIUM).says(name))
            .named("known-address");
        let go = button("sign-in")
            .primary()
            .label(self.text(label))
            .on_click(cx.listener(move |this, _, _, cx| this.sign_in(to.clone(), cx)));
        let go = self.onward(go, cx);
        let other = self.also("other", "known.other", cx).w_full();
        let other = other.on_click(cx.listener(|this, _, _, cx| this.enter_another(cx)));
        let back = self.before.is_some();
        page.child(self.head(parts::brand(48.), "known.title", None, cx))
            .child(place)
            .children(self.problem(cx))
            .child(
                self.actions(Some(go), back, cx)
                    .when(!back, |actions| actions.mb(px(-12.)).child(other)),
            )
    }

    /// The workspace on this computer. Nothing is fetched before the person has seen what it takes.
    fn local_body(&self, page: Div, cx: &mut Context<Self>) -> Div {
        use local::State;
        let here = Here::of(cx).read(cx);
        let state = here.state.clone();
        let (is_here, had_before) = (here.is_here(), here.has_data());
        let sign = |this: &Self, cx: &App| this.sign("computer", cx);
        match state {
            State::Offered(offer) => {
                let bytes = |bytes: u64| Some(size(bytes as i64).into());
                let tag = self.services.language.tag();
                let go = button("get-local")
                    .primary()
                    .label(self.text("local.get"))
                    .on_click(move |_, _, cx| {
                        let zone = local::zone();
                        Here::of(cx).update(cx, |here, cx| here.get(false, true, tag, zone, cx));
                    });
                let lead = if had_before {
                    "local.lead.again"
                } else {
                    "local.lead"
                };
                let lead = Some(self.text(lead));
                page.child(self.head(sign(self, cx), "local.title", lead, cx))
                    .child(self.facts(
                        [
                            ("local.fetches", bytes(offer.size)),
                            ("local.takes", bytes(offer.unpacked)),
                            ("local.keeps", Some(self.text("local.keeps.where"))),
                        ],
                        cx,
                    ))
                    .child(self.actions(Some(go), true, cx))
            }
            State::Under { stage, part } => {
                let told = local::far(&stage, self.services.language);
                let title = if is_here {
                    "local.starts"
                } else {
                    "local.makes"
                };
                // Fetching takes minutes, and starting one that is here takes a moment.
                let system = System::of(cx).filter(|_| !is_here);
                let allowed = system.as_ref().and_then(|system| system.read(cx).allowed());
                let lead = match allowed {
                    Some(Allowed::Yes) => "local.wait.told",
                    _ => "local.wait",
                };
                let lead = (!is_here).then(|| self.text(lead));
                let tell = system.filter(|_| allowed == Some(Allowed::Unasked));
                let tell = tell.map(|system| {
                    button("tell")
                        .icon(glyph("notifications"))
                        .label(self.text("local.tell"))
                        .on_click(move |_, _, cx| system.update(cx, |system, cx| system.ask(cx)))
                });
                page.child(self.head(sign(self, cx), title, lead, cx))
                    .child(
                        column()
                            .gap(px(10.))
                            .child(
                                parts::progress("local-progress", part, cx)
                                    .aria_label(self.text(title)),
                            )
                            .child(
                                div()
                                    .id("local-told")
                                    .role(Role::Status)
                                    .aria_label(told.clone())
                                    .text_center()
                                    .text_color(cx.paint().on_surface_variant)
                                    .says(told),
                            ),
                    )
                    .child(self.actions(tell, true, cx))
            }
            State::Failed(trouble) => {
                let paint = cx.paint();
                let text = local::said(&trouble, self.services.language);
                let colors = (paint.error_container, paint.on_error_container);
                let again = button("again-local")
                    .primary()
                    .label(self.text("local.again"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        Here::of(cx).update(cx, |here, cx| here.cancel(cx));
                        this.local(cx)
                    }));
                page.child(self.head(sign(self, cx), "local.title", None, cx))
                    .child(Self::told("problem", "error", text, colors).role(Role::Alert))
                    .child(self.actions(Some(again), true, cx))
            }
            State::Still | State::Asking | State::Runs(_) => page
                .child(self.waits("local.asking", None, cx))
                .child(self.actions(None, true, cx)),
        }
    }

    fn waits(&self, text: &str, hint: Option<&str>, cx: &App) -> Stateful<Div> {
        column()
            .id("waiting")
            .role(Role::Status)
            .aria_label(self.text(text))
            .items_center()
            .gap(px(20.))
            .py(px(12.))
            .child(parts::brand(48.))
            .child(
                row()
                    .gap(px(10.))
                    .child(Spinner::new().color(cx.paint().primary))
                    .says(self.text(text)),
            )
            .children(hint.map(|hint| {
                div()
                    .debug_selector(|| "hint".to_owned())
                    .text_center()
                    .text_color(cx.paint().on_surface_variant)
                    .says(self.text(hint))
            }))
    }

    /// The languages there are, each by its own name, for whoever cannot read the one the computer is in.
    fn languages(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        let all = Language::ALL.map(|language| (language, language.name().into()));
        small_choice_button(
            "speak",
            &self.services.language,
            all.into(),
            move |language, _, cx| {
                let _ = this.update(cx, |this, cx| this.speak(language, cx));
            },
        )
    }

    /// The one thing to do, over the whole width, and under it the way back.
    fn actions(&self, act: Option<Button>, cancel: bool, cx: &mut Context<Self>) -> Div {
        column()
            .gap(px(8.))
            // The quiet button's own air counts as the card's.
            .when(cancel, |actions| actions.mb(px(-12.)))
            .children(act.map(|act| act.w_full().h(px(40.))))
            .children(cancel.then(|| {
                button("cancel")
                    .ghost()
                    .w_full()
                    .label(self.text("cancel"))
                    .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
            }))
    }

    /// What is known of whom and what is connected, one line each.
    fn facts<const N: usize>(&self, facts: [(&str, Option<SharedString>); N], cx: &App) -> Div {
        let lines = facts.into_iter().filter_map(|(label, value)| {
            // Where to delete it takes two lines in German.
            let value = div()
                .max_w(px(240.))
                .text_end()
                .line_clamp(2)
                .text_ellipsis()
                .says(value?);
            Some(pieces::choice(self.text(label), None, value, cx).into_any_element())
        });
        pieces::group(None, lines.collect(), cx)
    }

    fn notice(&self, text: SharedString, cx: &App) -> Stateful<Div> {
        let paint = cx.paint();
        let colors = (paint.primary_container, paint.on_primary_container);
        Self::told("notice", "info", text, colors).role(Role::Status)
    }

    fn body(&self, page: Div, cx: &mut Context<Self>) -> AnyElement {
        if matches!(self.step, Step::Address | Step::Known(_))
            && let local::State::Under {
                stage: local::Stage::Maintenance(task),
                ..
            } = &Here::of(cx).read(cx).state
        {
            return page.child(self.waits(task, None, cx)).into_any_element();
        }
        match &self.step {
            Step::Address => self.newcomer(page, cx),
            Step::Demo(_) => unreachable!("the demo fills the window"),
            Step::AddressHelp => {
                let copy = button("ask-address")
                    .primary()
                    .icon(glyph("content_copy"))
                    .label(self.text("none.ask.lead"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            this.text("none.ask.words").to_string(),
                        ));
                        this.go(Step::Address, cx);
                        parts::toast(this.text("none.ask.copied"), window, cx);
                    }));
                page.child(self.head(
                    self.sign("info", cx),
                    "none.ask",
                    Some(self.text("none.ask.words")),
                    cx,
                ))
                .child(self.actions(Some(copy), true, cx))
            }
            Step::Known(address) => self.known(address, page, cx),
            Step::Local => self.local_body(page, cx),
            Step::Waiting { text, hint } => page
                .child(self.waits(text, *hint, cx))
                .child(self.actions(None, *text != "removing", cx)),
            Step::Plain(address) => {
                let to = address.clone();
                let lead = self.text_at("plain.lead", &address.name());
                let go = button("connect-plain")
                    .primary()
                    .label(self.text("plain.connect"))
                    .on_click(cx.listener(move |this, _, _, cx| this.find(to.clone(), cx)));
                page.child(self.head(self.sign("lock_open", cx), "plain.title", Some(lead), cx))
                    .child(self.actions(Some(go), true, cx))
            }
            Step::Browser {
                address,
                page: at,
                setup,
            } => {
                let at = at.clone();
                let lead = if *setup {
                    self.text("local.setup")
                } else {
                    self.text_at("browser.lead", &address.name())
                };
                let again = button("again")
                    .icon(glyph("open_in_new"))
                    .label(self.text("browser.again"))
                    .on_click(move |_, _, cx| cx.open_url(&at));
                page.child(self.head(
                    self.sign("open_in_new", cx),
                    "browser.title",
                    Some(lead),
                    cx,
                ))
                .child(self.actions(Some(again), true, cx))
            }
            Step::Link(link) => {
                // Said here and not on a page of its own: a workspace in the office has an address like this every day.
                let plain = !link.address.is_private();
                let label = if plain {
                    "plain.connect"
                } else {
                    "link.connect"
                };
                let go = button("follow")
                    .primary()
                    .label(self.text(label))
                    .on_click(cx.listener(|this, _, _, cx| this.follow_link(cx)));
                let lead = self.text("link.lead");
                let account = Some(link.account.clone().into());
                let address = Some(link.address.to_string().into());
                page.child(self.head(self.sign("link", cx), "link.title", Some(lead), cx))
                    .child(self.facts(
                        [
                            ("connected.account", account),
                            ("connected.address", address),
                        ],
                        cx,
                    ))
                    .children(
                        plain.then(|| {
                            self.notice(self.text_at("plain.lead", &link.address.name()), cx)
                        }),
                    )
                    .child(self.actions(Some(go), true, cx))
            }
            Step::Connected(connected) => {
                let person = connected.session.as_ref().map(Session::person);
                let lead = person.is_none().then(|| self.text("connected.everyone"));
                let title = if connected.notice.is_some() {
                    "connected.title"
                } else {
                    "connected.opening"
                };
                let account = person.map(|person| person.account().to_owned().into());
                let organization = person
                    .and_then(|person| person.organization())
                    .map(|name| name.to_owned().into());
                let other = if person.is_some() {
                    "connected.signOut"
                } else {
                    "connected.other"
                };
                let notice = connected.notice;
                let go = button("open")
                    .primary()
                    .loading(notice.is_none())
                    .label(self.text("connected.open"))
                    .on_click(cx.listener(|this, _, _, cx| this.again(cx)));
                page.child(self.head(parts::brand(48.), title, lead, cx))
                    .child(self.facts(
                        [
                            ("connected.account", account),
                            ("connected.organization", organization),
                            ("connected.address", Some(connected.address.name().into())),
                        ],
                        cx,
                    ))
                    .children(notice.map(|notice| self.notice(self.text(notice), cx)))
                    .child(
                        self.actions(Some(go), false, cx).mb(px(-12.)).child(
                            button("sign-out")
                                .ghost()
                                .w_full()
                                .label(self.text(other))
                                .on_click(cx.listener(|this, _, _, cx| this.sign_out(cx))),
                        ),
                    )
            }
        }
        .into_any_element()
    }
}

impl Render for FirstRun {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Step::Demo(demo) = &self.step {
            return div().size_full().child(demo.clone());
        }
        let paint = cx.paint();
        // Where nobody is signed in yet, the computer's language is a guess.
        let speaks = matches!(self.step, Step::Address | Step::Known(_) | Step::Local)
            && self.before.is_none()
            && !(self.resuming && self.quiet);
        let languages = speaks.then(|| {
            let languages = self.languages(cx);
            languages.absolute().top(px(8.)).ends_at(px(16.))
        });
        div()
            .relative()
            .track_focus(&self.keys)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                // A button that has the focus hears its own.
                if let Step::Known(address) = &this.step
                    && event.keystroke.key == "enter"
                    && this.keys.is_focused(window)
                {
                    this.sign_in(address.clone(), cx);
                }
            }))
            .size_full()
            .bg(paint.content)
            .text_color(paint.on_surface)
            .text_size(px(14.))
            .line_height(px(20.))
            .when(!(self.resuming && self.quiet), |page| {
                // Keep the demo in sight on a short laptop screen, even with a two-line title.
                let compact = matches!(self.step, Step::Address)
                    && self.before.is_none()
                    && self.offered().is_none()
                    && window.viewport_size().height < px(680.);
                let body = column().gap(px(if compact { 12. } else { 24. }));
                let card = parts::card(cx)
                    .w(px(if compact { 488. } else { 440. }))
                    .max_w_full()
                    .px(px(32.))
                    .py(px(if compact { 18. } else { 32. }))
                    .rounded(px(12.))
                    .shadow(parts::lifted())
                    .child(self.body(body, cx));
                let middle = div()
                    .min_h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(24.))
                    .py(px(if compact { 12. } else { 40. }))
                    .child(card);
                // The smallest window is lower than the first page with a word about what went wrong.
                page.child(div().size_full().child(middle).overflow_y_scrollbar())
            })
            .children(languages)
    }
}

#[cfg(test)]
#[path = "first_run_test.rs"]
mod tests;
