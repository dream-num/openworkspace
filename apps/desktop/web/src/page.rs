//! A place of the workspace's own page, shown in the client.

use crate::{
    bar::{self, Find, Finding},
    frame::{self, Command, Entry, Frame, Heard},
    gate::{self, Origin},
    leave::Opened,
    lock::Lock,
    native::{COVERS, ENDS_WITH_WINDOW, Native, STAYS},
    told::{Fault, Plan, Reply, Said, Script, Told, color},
};
use futures_channel::{mpsc, oneshot};
use futures_util::StreamExt;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, Context, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement, IntoElement, KeyBinding, Keystroke, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, Window, actions, div,
    prelude::FluentBuilder, px,
};
use gpui_component::WindowExt;
use ows_client::CallError;
use ows_ui::{
    Calls, Language, Look, Named, News, Paints, Route, Sides, Words, Workspace,
    parts::{self, button, empty},
    said::{Kind, Said as Notice},
    voice::summon::{self, Star},
    workspace::{open_in_browser, open_link},
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use ows_ui::shortcuts::{FindText, Key, Print, ZoomIn, ZoomNormal, ZoomOut};
actions!(web, [Reload]);
const CONTEXT: &str = "WebPage";
const SCRIPT: &str = include_str!("page.js");
/// For every page of the workspace, beside the client's script.
pub(crate) const NOTICES: &str = include_str!("notices.js");
/// How long a page that has everything it asked for at first may take to draw what it was opened for, counted again
/// whenever more of it arrives. An older page, or one that shows something else instead, says nothing of it.
const DRAWS: Duration = Duration::from_secs(5);
/// The local viewer has a definite ready signal. Give it the same time as the importer.
const PREVIEW_TIMEOUT: Duration = Duration::from_secs(60);
/// A picture of the client.
const FIRST: Duration = Duration::from_millis(16);
/// How often a page from the client's own door is looked after.
const MINDS: Duration = Duration::from_millis(500);
/// How long a page may show nothing and ask the door for nothing, until something is taken to keep it away.
const SILENCE: Duration = Duration::from_secs(8);
/// The mark of an editor in which something can be written (`modules/office/client/client-store.ts`).
const IS_OPEN: &str = "document.documentElement.dataset.editor === 'open' ? 'yes' : 'no'";
const NOT_OPEN: &str = "delete document.documentElement.dataset.editor; ";
const ONLINE: &str = "if (document.documentElement.dataset.editor === 'open') window.dispatchEvent(new Event('online')); 0";
/// The steps of a browser's zoom.
const ZOOMS: [f64; 11] = [0.5, 0.67, 0.75, 0.8, 0.9, 1., 1.1, 1.25, 1.5, 1.75, 2.];
const NORMAL: usize = 5;

/// One step of the zoom, or back to the size the page was made in.
#[derive(Clone, Copy, Debug)]
pub enum Zoom {
    In,
    Out,
    Normal,
}

/// The keys of a page. The page has them first: what it takes itself, such as an editor's own search, stays its own.
pub(crate) fn keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(Key::Find.binding(), FindText, Some(CONTEXT)),
        KeyBinding::new(ows_ui::main_key!("r"), Reload, Some(CONTEXT)),
        KeyBinding::new(Key::Print.binding(), Print, Some(CONTEXT)),
        KeyBinding::new(Key::ZoomIn.binding(), ZoomIn, Some(CONTEXT)),
        KeyBinding::new(ows_ui::main_key!("+"), ZoomIn, Some(CONTEXT)),
        KeyBinding::new(Key::ZoomOut.binding(), ZoomOut, Some(CONTEXT)),
        KeyBinding::new(Key::Reset.binding(), ZoomNormal, Some(CONTEXT)),
    ]);
}

/// What an app hears of its page.
#[derive(Clone, Debug)]
pub enum Happened {
    Titled(SharedString),
    /// The page went to another of the places it was given.
    Moved(Route),
    /// The page left for a place that is not its own. The client opens it, and the page stays where it was.
    Sent(Route),
    /// What the editor has around it is another now.
    Framed,
    /// The person chose in the editor to give the file another name.
    Rename,
    /// What the page was opened for is there to be seen (`Part::until`).
    Drawn,
    /// Drive has the Office original. The page may already have drawn its header.
    PreviewStarted,
    /// A Drive preview could not reach the workspace.
    PreviewOffline,
}

#[derive(Clone, Debug, PartialEq)]
enum State {
    /// Nothing is drawn yet. Whether the wait has lasted long enough to be shown.
    Waiting(bool),
    Shown,
    Offline,
    SignedOut,
    Ended,
    Other,
    /// The system has no view that could be shown here.
    Unsupported,
}

/// What is different about a page that stands within something else of the client, such as a file that is presented in a
/// call.
#[derive(Clone, Copy, Debug, Default)]
pub struct Part {
    /// It is there to be looked at, whatever the person may do there otherwise: it scrolls, and takes neither a press
    /// nor a key.
    pub still: bool,
    /// What the client shows itself or leaves out, by the selectors of its style sheets.
    pub hides: &'static [&'static str],
    /// The client draws an editor's name, menus and toolbar, where it can and the page speaks of them.
    pub framed: bool,
    /// What the page draws when it has what it was opened for, as a selector. Until then whoever opened it shows what
    /// stands there, and hears of it by `Happened::Drawn`.
    pub until: Option<&'static str>,
    /// What of that counts only once it has stood for a second, as a selector: that there is no such thing.
    pub doubts: Option<&'static str>,
    /// What the page shows while it still waits for that itself, as a selector.
    pub waits: Option<&'static str>,
    /// The head that the page may have of its own over it, with the name and a way back, as a selector.
    pub heads: Option<&'static str>,
}

/// A place of the workspace, drawn by the workspace's page. It is signed in as the person is, and follows their
/// language and mode.
pub struct WebPage {
    route: Route,
    places: Vec<String>,
    frames: Vec<String>,
    part: Part,
    frame: Frame,
    native: Option<Native>,
    /// Where it comes from.
    origin: Origin,
    /// Looks after it at the client's own door.
    minds: Task<()>,
    /// The window it is shown in.
    window: AnyWindowHandle,
    state: State,
    /// Whether what it was opened for is there to be seen.
    drawn: bool,
    /// It has no file yet, and what the editors are made of (`WebPage::ahead`).
    ahead: bool,
    /// The person gave up what could not be saved in it.
    pub(crate) given_up: bool,
    heads: Option<bool>,
    /// Ends the wait for that.
    draws: Option<Task<()>>,
    /// The file it went to from another one, until it says something of that one's frame.
    turns_to: Option<String>,
    title: SharedString,
    /// What the page was started with.
    language: Language,
    dark: bool,
    /// The client's main color in its shades, in the page's own words for them.
    accent: String,
    zoom: usize,
    find: Option<(Entity<Find>, Subscription)>,
    /// Whether something was typed or clicked since the page began.
    touched: bool,
    /// How long the page may keep to itself that something was typed.
    holds: Duration,
    leaving: bool,
    /// Whether something of the client stands over the page, where the page would hide it.
    covered: bool,
    focus: FocusHandle,
    listens: Task<()>,
    _news: Subscription,
    _closes: Option<Subscription>,
}
impl EventEmitter<Happened> for WebPage {}

impl WebPage {
    /// `places` are the beginnings of the routes this view shows itself: `file/<id>` for one file, or `forms/` for
    /// what is under the forms' home but not the home. Any other place the page leads to is opened by the client.
    pub fn new(places: &[&str], route: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::within(places, route, Part::default(), window, cx)
    }

    /// The same for a page within something else.
    pub fn within(
        places: &[&str],
        route: Route,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::make(places, route, vec![], part, Origin::Workspace, window, cx)
    }

    /// The same for a page whose frames show other origins too, such as the one Sites are served from.
    pub fn framing(
        places: &[&str],
        route: Route,
        frames: Vec<String>,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::make(places, route, frames, part, Origin::Workspace, window, cx)
    }

    /// Whether a page can `turn` and move here at all.
    pub const TURNS: bool = !COVERS;

    /// A page that nobody sees and that loads what the editors are made of, to `turn` to the first file at once.
    pub fn ahead(part: Part, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::ahead_at(crate::ahead::place(), part, window, cx)
    }
    /// The same at another place, which has loaded all that the ones it is to `turn` to are made of.
    pub(crate) fn ahead_at(
        at: Route,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let place = at.path.join("/");
        let mut this = Self::within(&[&place], at, part, window, cx);
        this.ahead = true;
        this
    }

    /// Only the signed offline viewer can reach the document. No workspace navigation or cookie.
    pub fn local(
        preview: ows_client::gate::local::Preview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let part = Part {
            until: Some("main[data-state=ready]"),
            ..Part::default()
        };
        Self::make(
            &[],
            Route::of(["local"]),
            vec![],
            part,
            Origin::Local(Box::new(preview)),
            window,
            cx,
        )
    }

    fn make(
        places: &[&str],
        route: Route,
        frames: Vec<String>,
        part: Part,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::get_ready(cx);
        let hub = Workspace::hub(cx);
        let _news = cx.subscribe(&hub, |this, _, news, cx| match news {
            News::SignedOut => this.end(cx),
            News::Online(true) if this.state == State::Offline => {
                match &this.origin {
                    // It has its own way to notice, and loads the page then (`mind`).
                    Origin::Door(gate, _) => gate.look_again(),
                    Origin::Workspace | Origin::Local(_) => this.load_soon(cx),
                }
            }
            _ => {}
        });
        let own = cx.weak_entity();
        let _closes = ENDS_WITH_WINDOW.then(|| {
            cx.on_window_closed(move |cx, closed| {
                let _ = own.update(cx, |this, _| {
                    if this.window.window_id() == closed {
                        (this.native, this.state) = (None, State::Ended);
                    }
                });
            })
        });
        let mut this = Self {
            route,
            places: places.iter().map(|&place| place.to_owned()).collect(),
            frames,
            part,
            frame: Frame::default(),
            native: None,
            origin,
            minds: Task::ready(()),
            window: window.window_handle(),
            state: State::Waiting(false),
            drawn: false,
            ahead: false,
            given_up: false,
            heads: None,
            draws: None,
            turns_to: None,
            title: SharedString::default(),
            language: cx.language(),
            dark: cx.global::<Look>().dark,
            accent: accent(cx),
            zoom: NORMAL,
            find: None,
            touched: false,
            // An editor gathers what is typed for a moment before it counts it as a change.
            holds: Duration::from_millis(800),
            leaving: false,
            covered: false,
            focus: cx.focus_handle(),
            listens: Task::ready(()),
            _news,
            _closes,
        };
        Opened::add(cx.weak_entity(), cx);
        if this.part.until.is_none() {
            this.load(window, cx);
            return this;
        }
        // Making a view takes the client a moment. What stands in its place is seen before that.
        this.listens = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(FIRST).await;
            let _ = this.update_in(cx, |_, window, cx| {
                // Not from inside of the task that it takes the place of.
                cx.defer_in(window, |this, window, cx| {
                    if this.native.is_none() && this.state == State::Waiting(false) {
                        this.load(window, cx);
                    }
                });
            });
        });
        this
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }
    pub fn route(&self) -> &Route {
        &self.route
    }
    /// What the editor has around it. Empty until the page says so, and where the page draws it itself.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }
    /// Tells the page what the person chose in the frame.
    pub fn tell(&self, command: &Command) {
        let command = serde_json::to_string(command).expect("a command is JSON");
        let _ = self.run(&format!(
            "window.postMessage({{ openWorkspaceFrame: {command} }}, location.origin); 0"
        ));
    }
    /// Asks the page for entries as they are now. `make` puts the question's number in.
    pub fn ask(&mut self, make: impl FnOnce(u64) -> Command) -> oneshot::Receiver<Vec<Entry>> {
        let (ask, answer) = self.frame.asks();
        self.tell(&make(ask));
        answer
    }
    fn forget_frame(&mut self, cx: &mut Context<Self>) {
        self.frame = Frame::default();
        cx.emit(Happened::Framed);
    }
    /// Whether the page is on its way or there: it says nothing of its frame where it could not be opened.
    pub fn is_coming(&self) -> bool {
        matches!(self.state, State::Waiting(_) | State::Shown)
    }
    /// Whether the page is there to be typed into.
    pub fn is_shown(&self) -> bool {
        self.state == State::Shown
    }
    /// Whether what it was opened for can be seen, or what is wrong with it. Where the system draws the view in front of
    /// everything, nothing of the client could stand over it until then.
    pub fn is_drawn(&self) -> bool {
        self.drawn || !self.is_coming() || (COVERS && self.is_shown())
    }
    /// Whether the page has a head of its own (`Part::heads`). None until it has drawn.
    pub fn heads(&self) -> Option<bool> {
        self.heads
    }
    fn draws(&mut self, cx: &mut Context<Self>) {
        self.draws = None;
        if !std::mem::replace(&mut self.drawn, true) {
            cx.emit(Happened::Drawn);
            cx.notify();
        }
    }
    fn waits_to_draw(&mut self, cx: &mut Context<Self>) {
        if matches!(self.origin, Origin::Local(_)) {
            return;
        }
        self.draws = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DRAWS).await;
            let _ = this.update(cx, Self::draws);
        }));
    }
    /// For a page that saves some time after the last key, and does not object to being closed until then.
    pub fn holds_for(&mut self, holds: Duration) {
        self.holds = holds;
    }
    pub(crate) fn holds(&self) -> Duration {
        self.holds
    }
    pub(crate) fn may_have_changes(&self) -> bool {
        self.touched && self.native.is_some()
    }
    pub(crate) fn run(&self, script: &str) -> Option<oneshot::Receiver<Option<String>>> {
        self.native.as_ref().map(|native| native.run(script))
    }
    #[cfg(all(feature = "testing", not(target_os = "macos")))]
    pub(crate) fn press(&self, x: f64, y: f64) {
        if let Some(native) = &self.native {
            native.press(x, y);
        }
    }
    #[cfg(all(feature = "testing", windows))]
    pub(crate) fn makes_way(&self) -> bool {
        self.native.as_ref().is_some_and(Native::makes_way)
    }
    pub(crate) fn set_leaving(&mut self, leaving: bool, cx: &mut Context<Self>) {
        self.leaving = leaving;
        cx.notify();
    }

    /// Goes to another place of the page's own, without loading it again.
    pub fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        if route == self.route {
            return;
        }
        self.route = route;
        if self.state == State::Shown {
            let hash = serde_json::to_string(&self.route.to_string()).expect("text is JSON");
            let _ = self.run(&format!("location.hash = {hash}; 0"));
        } else {
            self.load(window, cx);
        }
    }

    /// Shows another file in the same page, which has all it is made of already: a fraction of the time that a new page
    /// takes. For one that was made for a file with the same `Part`, is out of sight and has saved (`rests`).
    pub fn turn(&mut self, place: &str, route: Route, cx: &mut Context<Self>) {
        debug_assert!(Self::can_turn(self));
        self.places = vec![place.to_owned()];
        self.turns_to = route.part(1).map(str::to_owned);
        self.route = route;
        self.title = SharedString::default();
        self.find = None;
        (self.touched, self.ahead) = (false, false);
        (self.drawn, self.heads) = (false, None);
        self.forget_frame(cx);
        self.zoom(Zoom::Normal, cx);
        if let Origin::Door(_, guest) = &self.origin {
            guest.turns();
        }
        let to = serde_json::json!({ "places": self.places, "hash": self.route.to_string() });
        let _ = self.run(&format!("{NOT_OPEN}openWorkspaceTurn({to}); 0"));
        self.waits_to_draw(cx);
        cx.notify();
    }
    /// Whether it can do that. Where the view covers the client, the file before would be seen until the next is there.
    pub fn can_turn(&self) -> bool {
        let is_done = (self.drawn && self.turns_to.is_none()) || self.ahead;
        !COVERS && self.is_shown() && is_done && !self.given_up
    }

    /// Takes the page into another window as it stands, with what was written and where the person is in it. For one
    /// that can `turn`.
    pub fn moves_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.window == window.window_handle() {
            return;
        }
        self.window = window.window_handle();
        self.find = None;
        if let Some(native) = &mut self.native {
            if native.attach(window, cx).is_err() {
                return self.load(window, cx);
            }
            native.set_background(cx.paint().surface, cx);
        }
        cx.notify();
    }

    /// The page's own window.
    fn address(&self, cx: &App) -> String {
        if let Origin::Local(preview) = &self.origin {
            return preview.address.at(&format!(
                "/{}/index.html?language={}",
                preview.id, preview.language
            ));
        }
        let names = self.origin.names();
        let home = self.origin.home(cx);
        home.at(&format!("/{}{names}{}", Route::PACK, self.route))
    }

    fn script(&self, cx: &App) -> Script {
        let word = ows_client::random::<16>();
        let given = serde_json::json!({
            "word": word,
            "origin": self.origin.home(cx).to_string(),
            "places": self.places,
            "language": self.language.tag(),
            "dark": self.dark,
            "accent": self.accent,
            "webkit": !cfg!(windows),
            "shortcuts": page_keys().collect::<Vec<_>>(),
            "windows": cfg!(windows),
            "still": self.part.still,
            "frame": (self.part.framed && frame::DRAWN).then_some(frame::VERSION),
            "hides": self.part.hides,
            "until": self.part.until,
            "local": matches!(self.origin, Origin::Local(_)),
            "drivePreview": matches!(self.origin, Origin::Door(..)) && !self.part.framed,
            "doubts": self.part.doubts,
            "waits": self.part.waits,
            "heads": self.part.heads,
        });
        Script {
            text: script(&given),
            word,
        }
    }

    fn load_soon(&self, cx: &mut Context<Self>) {
        let (window, own) = (self.window, cx.weak_entity());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                own.update(cx, |this, cx| this.load(window, cx))
            });
        });
    }
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draws = None;
        self.listens = Task::ready(());
        self.language = cx.language();
        self.dark = cx.global::<Look>().dark;
        self.accent = accent(cx);
        self.touched = false;
        (self.drawn, self.heads, self.turns_to) = (false, None, None);
        self.given_up = false;
        self.forget_frame(cx);
        self.state = State::Waiting(false);
        self.window = window.window_handle();
        // What the page before this one had is free again.
        self.native = None;
        if !matches!(self.origin, Origin::Local(_)) {
            self.origin = Origin::of(gate::open(&self.route, &self.frames, cx));
        }
        self.mind(cx);
        if self.is_lacking() {
            self.state = State::Offline;
            return cx.notify();
        }
        let (tell, mut told) = mpsc::unbounded();
        let lock = if matches!(self.origin, Origin::Local(_)) {
            Lock::local(&self.address(cx))
        } else {
            Lock::to(&self.origin.home(cx).to_string(), &self.frames)
        };
        let uses_workspace = lock.uses_workspace();
        let plan = Plan {
            lock,
            workspace: uses_workspace.then(|| Workspace::of(cx).api.address().to_string()),
            script: Some(self.script(cx)),
            dark: self.dark,
        };
        let native = match Native::new(plan, tell, window, cx) {
            Ok(native) => native,
            Err(_) => {
                self.native = None;
                self.state = if uses_workspace {
                    State::Unsupported
                } else {
                    State::Other
                };
                return cx.notify();
            }
        };
        native.set_background(cx.paint().surface, cx);
        native.zoom(ZOOMS[self.zoom], cx);
        native.load(&self.address(cx), self.origin.cookie(cx));
        self.native = Some(native);
        self.listens = cx.spawn(async move |this, cx| {
            while let Some(told) = told.next().await {
                let Ok(window) = this.read_with(cx, |this, _| this.window) else {
                    break;
                };
                // Between two windows nobody looks at it.
                let _ = window.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| this.hear(told, window, cx))
                });
            }
        });
        if uses_workspace {
            self.ask_who(cx);
        } else if matches!(self.origin, Origin::Local(_)) {
            self.draws = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PREVIEW_TIMEOUT).await;
                let _ = this.update(cx, Self::preview_failed);
            }));
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(bar::PATIENCE).await;
            let _ = this.update(cx, |this, cx| {
                if this.state == State::Waiting(false) {
                    this.state = State::Waiting(true);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Whether there is no workspace, and nothing here of what the page is to show.
    fn is_lacking(&self) -> bool {
        match &self.origin {
            Origin::Door(gate, _) => {
                let has = |file| gate.has(file);
                !gate.is_there() && !self.route.part(1).is_some_and(has)
            }
            Origin::Workspace | Origin::Local(_) => false,
        }
    }
    /// Looks after a page that comes from the client's own door, for as long as it is there: what is to be done when the
    /// workspace goes and comes back.
    fn mind(&mut self, cx: &mut Context<Self>) {
        let Origin::Door(gate, _) = &self.origin else {
            self.minds = Task::ready(());
            return;
        };
        let gate = gate.clone();
        self.minds = cx.spawn(async move |this, cx| {
            let (mut before, mut says) = (gate.returns(), 0);
            let mut silent = Duration::ZERO;
            loop {
                cx.background_executor().timer(MINDS).await;
                let returns = gate.returns();
                let is_back = std::mem::replace(&mut before, returns) != returns;
                let mut is_away = false;
                let asked = this.update(cx, |this, cx| {
                    if this.state == State::Offline {
                        if gate.is_there() {
                            this.load_soon(cx);
                        }
                        return None;
                    }
                    let Origin::Door(_, guest) = &this.origin else {
                        return None;
                    };
                    // The editor passes over a word that comes while it still tries, and would then wait for up to 80
                    // seconds. So it is said again for some time. Who is connected does nothing on it.
                    if is_back {
                        says = 4;
                    } else if says == 0 && this.route.part(1).is_some_and(|file| gate.misses(file))
                    {
                        says = 1;
                    }
                    if says > 0 {
                        says -= 1;
                        let _ = this.run(ONLINE);
                    }
                    silent = if guest.came() {
                        Duration::ZERO
                    } else {
                        silent + MINDS
                    };
                    is_away = silent >= SILENCE;
                    let is_broken = is_away
                        || (is_back && guest.missed() && !this.touched)
                        || this.is_lacking();
                    is_broken.then(|| this.run(IS_OPEN)).flatten()
                });
                let Ok(asked) = asked else { return };
                let Some(asked) = asked else { continue };
                // Never one in which something can be edited: what is not kept yet would go with it.
                if asked.await.ok().flatten().is_none_or(|open| open != "no") {
                    continue;
                }
                let _ = this.update(cx, |this, cx| {
                    if is_away {
                        gate::fails(cx);
                        this.load_soon(cx);
                    } else if gate.is_there() {
                        this.load_soon(cx);
                    } else if this.is_lacking() {
                        this.native = None;
                        this.state = State::Offline;
                        cx.notify();
                    }
                });
            }
        });
    }

    /// Without a session the page would ask for a password in here. The client does that itself.
    fn ask_who(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.get::<serde_json::Value>("/workspace-api/session"),
            |this: &mut Self, answer, cx| {
                if matches!(answer, Err(CallError::SignedOut)) {
                    Workspace::hub(cx).update(cx, |_, cx| cx.emit(News::SignedOut));
                    this.end(cx);
                }
            },
        );
    }

    /// Whether something on this computer keeps the page from the client's own door, as a program that filters what goes
    /// through the network may.
    fn is_kept_away(&self) -> bool {
        matches!(&self.origin, Origin::Door(_, guest) if !guest.came())
    }

    /// The session is over: the page goes, and what it kept with it.
    fn end(&mut self, cx: &mut Context<Self>) {
        self.native = None;
        self.touched = false;
        self.forget_frame(cx);
        self.state = State::SignedOut;
        crate::forget();
        cx.notify();
    }

    fn preview_failed(&mut self, cx: &mut Context<Self>) {
        self.draws = None;
        self.listens = Task::ready(());
        self.native = None;
        self.state = State::Other;
        cx.notify();
    }

    fn hear(&mut self, told: Told, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.origin, Origin::Local(_)) {
            match told {
                Told::Failed(_) | Told::Said(Said::PreviewFailed) => {
                    return self.preview_failed(cx);
                }
                Told::Save { reply, .. } => return reply(None),
                Told::Window(_)
                | Told::Browser(_)
                | Told::Said(Said::Open { .. } | Said::Place { .. } | Said::Editor { .. }) => {
                    return;
                }
                _ => {}
            }
        }
        match told {
            Told::Done => self.waits_to_draw(cx),
            Told::Shown => {
                self.state = State::Shown;
                // The keyboard goes to the page where the person left it to this view.
                if self.focus.is_focused(window) {
                    self.take_keyboard(window, cx);
                }
            }
            Told::Entered => {
                if let Some(native) = &self.native {
                    native.entered(window, cx);
                }
                return;
            }
            Told::Failed(Fault::Offline) if self.is_kept_away() => {
                gate::fails(cx);
                self.load(window, cx);
            }
            Told::Failed(fault) => {
                if self.state != State::Shown {
                    self.preview_offline(cx);
                }
                // What is on the screen stays, when only a reload did not come through.
                if self.state != State::Shown || fault == Fault::Ended || !STAYS {
                    self.native = None;
                    self.state = match fault {
                        Fault::Offline => State::Offline,
                        Fault::Ended => State::Ended,
                        Fault::Other(_) => State::Other,
                    };
                }
            }
            Told::Said(said) => self.heed(said, window, cx),
            Told::Browser(address) => {
                let home = Workspace::of(cx).api.address().to_string();
                let address = self.origin.outward(address);
                // A page from the door takes the workspace for somebody else's.
                if matches!(self.origin, Origin::Door(..))
                    && Route::parse(&address, &home).is_some()
                {
                    return open_link(&address, window, cx);
                }
                #[cfg(feature = "testing")]
                return crate::testing::note_browsed(address);
                #[cfg(not(feature = "testing"))]
                cx.open_url(&address)
            }
            Told::Window(address) => open_link(&self.origin.outward(address), window, cx),
            Told::Save { name, reply } => self.save(name, reply, cx),
            Told::Saved(to) => said_saved(to, window, cx),
            Told::NotSaved(why) => {
                let text = cx.text_with("web.notSaved", &[("name", why.into())]);
                Notice::new(Kind::Problem, text).say(window, cx);
            }
        }
        cx.notify();
    }

    fn heed(&mut self, said: Said, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            Said::Title { value } => {
                self.title = value.into();
                cx.emit(Happened::Titled(self.title.clone()));
            }
            Said::Place { value } => {
                if let Some(route) = Route::parse(&value, "") {
                    self.route = route.clone();
                    cx.emit(Happened::Moved(route));
                }
            }
            Said::Open { value } => {
                if let Some(route) = Route::parse(&value, "") {
                    cx.emit(Happened::Sent(route.clone()));
                    ows_ui::open(route, window, cx);
                }
            }
            Said::Color { value } => {
                if let (Some(color), Some(native)) = (color(&value), &self.native) {
                    native.set_background(color.into(), cx);
                }
            }
            Said::PreviewStarted => cx.emit(Happened::PreviewStarted),
            Said::PreviewFailed => self.preview_offline(cx),
            Said::Touched => self.touched = true,
            Said::Shortcut { value } => {
                if let Some(key) = page_keys().find(|&key| key == value) {
                    press_key(key, window, cx);
                }
            }
            Said::Coming => {
                if self.draws.is_some() {
                    self.waits_to_draw(cx);
                }
            }
            Said::Drawn { heads } => {
                if self.heads.replace(heads) != Some(heads) {
                    cx.notify();
                }
                self.draws(cx);
            }
            // What the file before still says is not this one's. The first word of this one asks for all of it again.
            Said::Editor { value } if self.turns_to.is_some() => {
                if value.speaks_of() == self.turns_to.as_deref() {
                    self.turns_to = None;
                    self.tell(&Command::Say);
                }
            }
            Said::Editor { value } => match self.frame.hear(value) {
                Heard::Changed => cx.emit(Happened::Framed),
                Heard::Rename => cx.emit(Happened::Rename),
                Heard::Nothing => {}
            },
        }
    }

    fn preview_offline(&self, cx: &mut Context<Self>) {
        if let Origin::Door(gate, guest) = &self.origin
            && (!gate.is_there() || guest.has_missed())
        {
            cx.emit(Happened::PreviewOffline);
        }
    }

    fn save(&mut self, name: String, reply: Reply<Option<PathBuf>>, cx: &mut Context<Self>) {
        // The name comes from the page: it names a file, never a way through the folders.
        let name: String = name
            .chars()
            .map(|letter| {
                if matches!(letter, '/' | '\\' | ':') || letter.is_control() {
                    '_'
                } else {
                    letter
                }
            })
            .collect();
        #[cfg(feature = "testing")]
        if let Some(to) = crate::testing::save_to(&name) {
            return reply(Some(to));
        }
        let asked = cx.prompt_for_new_path(&downloads(), Some(&name));
        cx.spawn(async move |_, _| {
            let to = asked.await.ok().and_then(Result::ok).flatten();
            reply(to);
        })
        .detach();
    }

    /// Drive keeps a hidden file's page, including its error state. When the person
    /// returns after turning off offline editing, retry through the current route.
    /// Never replace a live editor. Loading checks for unsent changes again.
    pub fn resume_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.native.is_none()
            && matches!(self.state, State::Other | State::Offline)
            && matches!(self.origin, Origin::Door(..))
            && !ows_client::gate::keeps_documents(&Workspace::of(cx).store)
        {
            self.load(window, cx);
        }
        self.take_keyboard(window, cx);
    }

    /// Gives the keyboard to the page.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        match &self.native {
            Some(native) if self.state == State::Shown => {
                native.take_keyboard(window, cx);
            }
            _ => window.focus(&self.focus, cx),
        }
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let leaves = self.leave(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if leaves.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.touched = false;
                    match &this.native {
                        Some(native)
                            if this.state == State::Shown
                                && !matches!(this.origin, Origin::Local(_)) =>
                        {
                            native.reload()
                        }
                        _ => this.load(window, cx),
                    }
                });
            }
        })
        .detach();
    }
    pub fn back(&self) {
        if let Some(native) = &self.native {
            native.back();
        }
    }
    pub fn print(&self, window: &mut Window) {
        if let Some(native) = &self.native {
            native.print(window);
        }
    }
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((find, _)) = &self.find {
            return find.update(cx, |find, cx| find.focus(window, cx));
        }
        let find = cx.new(|cx| Find::new(window, cx));
        let heard = cx.subscribe_in(&find, window, |this, find, event, window, cx| match event {
            Finding::Look(text, backwards) => {
                let Some(native) = &this.native else {
                    return;
                };
                let (found, find) = (native.find(text, *backwards), find.downgrade());
                cx.spawn(async move |_, cx| {
                    let found = found.await.unwrap_or_default();
                    let _ = find.update(cx, |find, cx| find.found(found, cx));
                })
                .detach();
            }
            Finding::Close => {
                this.find = None;
                this.take_keyboard(window, cx);
                cx.notify();
            }
        });
        self.find = Some((find, heard));
        cx.notify();
    }
    pub fn zoom(&mut self, zoom: Zoom, cx: &App) {
        self.zoom = match zoom {
            Zoom::In => (self.zoom + 1).min(ZOOMS.len() - 1),
            Zoom::Out => self.zoom.saturating_sub(1),
            Zoom::Normal => NORMAL,
        };
        if let Some(native) = &self.native {
            native.zoom(ZOOMS[self.zoom], cx);
        }
    }

    /// Follows the person's mode at once, and their language by loading the page again when nothing is lost by it.
    fn follow_person(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = cx.global::<Look>().dark;
        if self.dark != dark {
            self.dark = dark;
            if let Some(native) = &self.native {
                native.set_dark(dark, cx);
                native.set_background(cx.paint().surface, cx);
            }
            let _ = self.run(&format!("openWorkspaceMode({dark}); 0"));
        }
        let accent = accent(cx);
        if self.accent != accent {
            let to = serde_json::json!(accent);
            self.accent = accent;
            let _ = self.run(&format!("openWorkspaceAccent({to}); 0"));
        }
        if self.language != cx.language()
            && !self.leaving
            && !matches!(self.origin, Origin::Local(_))
        {
            self.language = cx.language();
            cx.defer_in(window, |this, window, cx| {
                let leaves = this.leave(window, cx);
                cx.spawn_in(window, async move |this, cx| {
                    if leaves.await {
                        let _ = this.update_in(cx, Self::load);
                    }
                })
                .detach();
            });
        }
    }

    /// Where the system draws the view in front of everything, it makes room for what is meant to stand over it. What
    /// stands there is known once the frame is drawn.
    fn make_room(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |this, window, cx| {
            let covered = stands_over(window, cx);
            if this.covered != covered {
                this.covered = covered;
                cx.notify();
            }
        });
    }

    fn problem(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (icon, text) = match self.state {
            State::Waiting(_) | State::Shown => return None,
            State::Offline => ("cloud_off", "web.offline"),
            State::SignedOut => ("error", "web.signedOut"),
            State::Ended => ("error", "web.ended"),
            State::Other => ("error", "web.other"),
            State::Unsupported => ("open_in_new", "web.unsupported"),
        };
        let again = matches!(self.state, State::Offline | State::Ended | State::Other);
        let browser = !matches!(self.origin, Origin::Local(_))
            && matches!(self.state, State::Other | State::Unsupported);
        let buttons = parts::row()
            .gap(px(8.))
            .when(again, |row| {
                row.child(
                    button("retry")
                        .label(cx.text("ui.retry"))
                        .on_click(cx.listener(|this, _, window, cx| this.load(window, cx)))
                        .named("retry"),
                )
            })
            .when(browser, |row| {
                row.child(
                    button("browser")
                        .label(cx.text("web.browser"))
                        .on_click(cx.listener(|this, _, _, cx| open_in_browser(&this.route, cx)))
                        .named("browser"),
                )
            });
        Some(
            empty(icon, cx.text(text), None, cx)
                .bg(cx.paint().surface)
                .child(buttons)
                .named("web-problem")
                .into_any_element(),
        )
    }
}

impl Focusable for WebPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.native {
            Some(native) if self.state == State::Shown => native.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}

impl Render for WebPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_person(window, cx);
        let paint = cx.paint();
        if COVERS {
            self.make_room(window, cx);
        }
        if let Some(native) = &self.native {
            // Whoever opened the page shows what stands there until then.
            native.set_behind(self.part.until.is_some() && !self.is_drawn());
        }
        let ready = self.state == State::Shown && !self.leaving;
        let shown = ready && !self.covered;
        let find = self.find.as_ref().filter(|_| shown).map(|(find, _)| find);
        div()
            .id("web-page")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .on_action(cx.listener(|this, _: &FindText, window, cx| this.find(window, cx)))
            .on_action(cx.listener(|this, _: &Reload, window, cx| this.reload(window, cx)))
            .on_action(cx.listener(|this, _: &Print, window, _| this.print(window)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(Zoom::In, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(Zoom::Out, cx)))
            .on_action(cx.listener(|this, _: &ZoomNormal, _, cx| this.zoom(Zoom::Normal, cx)))
            // On Linux the native child covers anything drawn over its bounds.
            // Give Find a row of its own and let the page use the remaining space.
            .when(COVERS && find.is_some(), |page| {
                page.flex().flex_col().child(
                    parts::row()
                        .flex_none()
                        .justify_to_end()
                        .py(px(8.))
                        .pe(px(16.))
                        .children(find.cloned()),
                )
            })
            .children(self.native.as_ref().filter(|_| ready).map(|native| {
                div()
                    .size_full()
                    .when(COVERS && find.is_some(), |view| view.flex_1().min_h_0())
                    .child(native.element(self.covered))
                    .when(shown, |view| view.named("web-view"))
            }))
            .children((!shown && self.problem(cx).is_none()).then(|| {
                // The page's place, until it draws.
                div().absolute().inset_0().bg(paint.surface)
            }))
            .children(
                (matches!(self.state, State::Waiting(true)) && self.part.until.is_none()).then(
                    || {
                        div()
                            .id("web-waiting")
                            .aria_label(cx.text("web.opening"))
                            .absolute()
                            .inset_0()
                            .child(bar::loading(cx))
                            .named("web-waiting")
                    },
                ),
            )
            .children(self.leaving.then(|| {
                parts::waiting(cx)
                    .absolute()
                    .inset_0()
                    .gap(px(12.))
                    .child(parts::quiet(cx.text("web.saving"), cx))
                    .named("web-saving")
            }))
            .children(self.problem(cx))
            .children(find.filter(|_| !COVERS).map(|find| {
                div()
                    .absolute()
                    .top(px(8.))
                    .ends_at(px(16.))
                    .child(find.clone())
            }))
    }
}

/// Also check the allowlist on receipt. A web view cannot dispatch arbitrary client commands.
fn page_keys() -> impl Iterator<Item = &'static str> {
    Key::ALL
        .iter()
        .copied()
        .filter(|key| key.from_page())
        .map(Key::binding)
        .chain(ows_ui::shortcuts::SLOTS)
        .chain(cfg!(windows).then_some("alt"))
}

/// The page may have to save before leaving, so let it finish delivering this message first.
fn press_key(key: &'static str, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx);
    });
}

/// The main color of the client's palette, as the page names the shades of its own.
fn accent(cx: &App) -> String {
    let shades = cx.global::<Look>().palette.accent.iter();
    shades
        .map(|(shade, color)| format!("--ow-palette-primary-{shade}: #{color:06x};"))
        .collect()
}
fn script(given: &serde_json::Value) -> String {
    SCRIPT.replacen("GIVEN", &given.to_string(), 1)
}

/// Whether a dialog, a menu, what is said to the agent or anything else of the client stands over its content.
fn stands_over(window: &mut Window, cx: &mut App) -> bool {
    let menus = [
        "PopupMenu",
        "Popover",
        "Dialog",
        "Sheet",
        "Select",
        "DatePicker",
    ];
    summon::Summon::is_in(window, cx) && summon::shown(cx).star != Star::Quiet
        || window.has_active_dialog(cx)
        || window.has_active_sheet(cx)
        || window
            .context_stack()
            .iter()
            .any(|context| menus.iter().any(|menu| context.contains(menu)))
}

fn said_saved(to: PathBuf, window: &mut Window, cx: &mut App) {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let text = cx.text_with("web.saved", &[("name", name.into_owned().into())]);
    let shows = move |_: &mut Window, cx: &mut App| cx.reveal_path(&to);
    parts::toast_with(text, cx.text("web.show"), shows, window, cx);
}

/// Where a person's saved files go, as every system names it.
fn downloads() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let downloads = home.join("Downloads");
    if Path::is_dir(&downloads) {
        downloads
    } else {
        home
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_is_given_what_it_starts_with() {
        let script = script(&serde_json::json!({ "places": ["file"] }));
        assert!(script.contains("const given = {\"places\":[\"file\"]};"));
    }
}
