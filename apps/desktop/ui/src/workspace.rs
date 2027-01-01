//! What every app gets from the shell: the workspace as the person who is signed in, what changes in it, their
//! language and clock, and the way to other places.

use crate::{
    beside::Now,
    edge::Limits,
    formats,
    route::Route,
    texts::{Given, Language},
    when::Clock,
    work::{self, Found, found},
};
use futures_channel::{mpsc, oneshot};
use futures_util::StreamExt;
use gpui::{
    AnyElement, AnyView, App, AppContext, AsyncApp, AsyncWindowContext, Context, Entity, EntityId,
    EventEmitter, Global, Pixels, SharedString, Subscription, Task, WeakEntity, Window, px,
};
use ows_api::Capability;
use ows_client::{
    Api, CallError, Kept, Store,
    api::Answer,
    live::{self, Channel, Event, Live},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Mutex,
    time::Duration,
};

/// Who is signed in, and where: the principal of `GET /workspace-api/session`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Me {
    pub user: Account,
    pub scopes: Vec<String>,
    pub workspace: Option<Organization>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub picture: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub role: String,
}

impl Me {
    /// Whether they administer the organization, for what the interface offers. The server decides.
    pub fn administers(&self) -> bool {
        let role = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.role.as_str());
        matches!(role, Some("owner" | "admin")) || self.scopes.iter().any(|scope| scope == "admin")
    }
}

/// What happens in the workspace while the client is open.
#[derive(Clone, Debug)]
pub enum News {
    /// A change the person may read, as it was committed.
    Event(Rc<Event>),
    /// Something may have been missed: what is shown is read again.
    Reread,
    /// The connection came or went.
    Online(bool),
    /// The session ended.
    SignedOut,
    /// The person leaves the workspace now. It is the last news, and the last moment to ask it for something.
    Left,
}

/// Where the news is told. An app subscribes to it: `cx.subscribe(&Workspace::hub(cx), …)`.
pub struct Hub {
    pub online: bool,
    /// True until the first attempt to subscribe succeeds or fails.
    pub connecting: bool,
    /// How often the connection came back.
    pub(crate) returns: usize,
    /// What is looked for since an old answer was given: that the workspace answers again.
    looks: Option<Task<()>>,
    /// How long it waits before it looks.
    pause: Duration,
    _channel: Option<Channel>,
}
impl EventEmitter<News> for Hub {}

/// Settings notices are outside the replay log, so a resumed connection also needs a fresh list.
pub struct ServicesChanged;
impl EventEmitter<ServicesChanged> for Hub {}

/// Sent after the shell installs a confirmed module list. Only changed services need a fresh read.
pub struct ModulesChanged(pub HashSet<String>);
impl EventEmitter<ModulesChanged> for Hub {}

pub use ows_client::store::UNSENT;
/// The first and the longest wait before the workspace is asked whether it answers again.
const PAUSE: (Duration, Duration) = (Duration::from_secs(5), Duration::from_secs(300));

impl Hub {
    /// Something on the screen is as it was the last time. It is read again once the workspace answers, which the live
    /// channel says first; where that cannot be, as behind some proxies, the workspace is asked now and then.
    fn is_old(&mut self, api: &Api, cx: &mut Context<Self>) {
        if self.looks.is_some() {
            return;
        }
        let (api, pause) = (api.fresh(), self.pause);
        self.pause = (pause * 2).min(PAUSE.1);
        self.looks = Some(cx.spawn(async move |hub, cx| {
            loop {
                cx.background_executor().timer(pause).await;
                let api = api.clone();
                let answer = work::aside(move || {
                    api.get::<serde_json::Value>("/workspace-api/session")
                        .is_ok()
                });
                if answer.await == Ok(true) {
                    break;
                }
            }
            let _ = hub.update(cx, |hub, cx| hub.is_back(cx));
        }));
    }
    fn is_back(&mut self, cx: &mut Context<Self>) {
        if self.looks.take().is_some() {
            cx.emit(News::Reread);
        }
    }
}

type Open = Rc<dyn Fn(Route, &mut Window, &mut App)>;

/// What a workspace is opened with.
pub struct Here {
    pub api: Api,
    pub store: Store,
    pub me: Me,
    pub clock: Clock,
    pub modules: HashSet<String>,
    pub portraits: bool,
}

/// The workspace the client is connected to. There is one while the shell is open, and what is still under way when the
/// person leaves finds the last one and gets no answers from it.
pub struct Workspace {
    pub api: Api,
    pub store: Store,
    pub me: Me,
    pub clock: Clock,
    /// The modules that are on in the organization, by their ids.
    pub modules: HashSet<String>,
    /// Whether people without a picture have a portrait. The organization may choose letters instead.
    pub portraits: bool,
    /// Where the person was in the app they left last, for an app that can say something about it.
    pub left: Option<Route>,
    now: Entity<Now>,
    hub: Entity<Hub>,
    open: Open,
    online: Option<mpsc::UnboundedSender<Online>>,
    /// Which views have read what: only the first time does a kept answer come before the new one.
    shown: HashSet<(EntityId, String)>,
    /// The pictures that could not be had, and after which return of the connection they were last asked for.
    pub(crate) missing: HashMap<SharedString, usize>,
    /// The name and the kind of the files that were opened from where both were on the screen.
    files: HashMap<String, (SharedString, SharedString)>,
    /// The person left it.
    over: bool,
    /// The person signed out, so nothing more of them is kept here.
    signed_out: bool,
}
impl Global for Workspace {}

/// Actions initiated by a person that cannot run without a connected workspace.
/// Ask before opening a file picker, clearing a field or starting a call. Reads
/// and background work never ask, even when the same service refuses a request.
#[derive(Clone, Copy)]
pub enum Online {
    Call,
    SendMail,
    AskAssistant,
    Upload,
    Browser,
}

impl Online {
    pub fn allow(self, cx: &App) -> bool {
        let Some(here) = Workspace::try_of(cx) else {
            return true;
        };
        if !here.api.is_offline() {
            return true;
        }
        if let Some(tell) = &here.online {
            let _ = tell.unbounded_send(self);
        }
        false
    }

    /// The shell can offer an explanation even for a service with no local implementation.
    pub fn can_explain(cx: &App) -> bool {
        Workspace::try_of(cx).is_some_and(|here| here.online.is_some())
    }

    pub fn requests(cx: &mut App) -> mpsc::UnboundedReceiver<Self> {
        let (tell, requests) = mpsc::unbounded();
        cx.global_mut::<Workspace>().online = Some(tell);
        requests
    }
}

impl Workspace {
    pub fn begin(here: Here, open: impl Fn(Route, &mut Window, &mut App) + 'static, cx: &mut App) {
        let Here {
            api,
            store,
            me,
            clock,
            modules,
            portraits,
        } = here;
        crate::apart::close_all(cx);
        let account = account(&api, &me);
        store.claim(&account);
        let (say, mut old) = mpsc::unbounded();
        let kept = Kept::new(store.clone(), account, move || {
            let _ = say.unbounded_send(());
        });
        let api = api.keeping(kept.clone());
        let (tell, mut heard) = mpsc::unbounded();
        let channel = live::listen(api.clone(), move |live| tell.unbounded_send(live).is_ok());
        let asks = api.clone();
        let hub = cx.new(|cx: &mut Context<Hub>| {
            cx.spawn(async move |hub, cx| {
                while old.next().await.is_some() {
                    if hub.update(cx, |hub, cx| hub.is_old(&asks, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
            cx.spawn(async move |hub, cx| {
                while let Some(live) = heard.next().await {
                    let told = hub.update(cx, |hub, cx| {
                        hub.connecting = false;
                        let online = !matches!(live, Live::Lost);
                        if hub.online != online {
                            hub.online = online;
                            hub.returns += usize::from(online);
                            cx.emit(News::Online(online));
                            cx.notify();
                        }
                        if let Live::Connected { .. } = live {
                            kept.found();
                            hub.pause = PAUSE.0;
                        }
                        if matches!(live, Live::Services | Live::Connected { .. }) {
                            cx.emit(ServicesChanged);
                        }
                        match live {
                            Live::Event(event) => cx.emit(News::Event(Rc::from(*event))),
                            Live::Reset | Live::Connected { resumed: false } => {
                                hub.looks = None;
                                cx.emit(News::Reread)
                            }
                            Live::Refused => cx.emit(News::SignedOut),
                            // The events that were missed follow, and what changed before them does not.
                            Live::Connected { resumed: true } => hub.is_back(cx),
                            Live::Lost | Live::Services => {}
                        }
                    });
                    if told.is_err() {
                        break;
                    }
                }
            })
            .detach();
            Hub {
                online: true,
                connecting: true,
                returns: 0,
                looks: None,
                pause: PAUSE.0,
                _channel: Some(channel),
            }
        });
        let now = cx.new(|_| Now::default());
        formats::count_in(clock.format());
        cx.set_global(Self {
            api,
            store,
            me,
            clock,
            modules,
            portraits,
            left: None,
            now,
            hub,
            open: Rc::new(open),
            online: None,
            shown: HashSet::new(),
            missing: HashMap::new(),
            files: HashMap::new(),
            over: false,
            signed_out: false,
        });
    }

    /// Changes the language everything is drawn in, and the server answers in. What is shown is read again: notices and
    /// reminders are written by the server, in the language of who reads them.
    pub fn speak(language: Language, cx: &mut App) {
        speak(language, cx);
        let workspace = cx.global_mut::<Self>();
        workspace.clock.language = language;
        workspace.api = workspace.api.speaking(language.tag());
        formats::count_in(workspace.clock.format());
        Self::say_again(cx);
    }
    /// Everything is read and drawn again, for its words are others now.
    pub(crate) fn say_again(cx: &mut App) {
        let hub = Self::of(cx).hub.clone();
        hub.update(cx, |_, cx| cx.emit(News::Reread));
        cx.refresh_windows();
    }

    /// Takes how the person reads times and numbers from here on.
    pub fn tell_time(mut clock: Clock, cx: &mut App) {
        let was = &mut cx.global_mut::<Self>().clock;
        clock.fixed = was.fixed;
        formats::count_in(clock.format());
        *was = clock;
        cx.refresh_windows();
    }

    /// Leaves the workspace: the live channel ends with it.
    pub fn end(cx: &mut App) {
        crate::apart::close_all(cx);
        // The color and the wording were the organization's.
        crate::look::wear(None, cx);
        crate::wording::wear(None, cx);
        if Self::try_of(cx).is_none() {
            return;
        }
        let hub = Self::hub(cx);
        hub.update(cx, |_, cx| cx.emit(News::Left));
        cx.defer(move |cx| {
            let workspace = cx.global_mut::<Self>();
            if workspace.hub != hub {
                return;
            }
            workspace.over = true;
            workspace.online = None;
            workspace.api = workspace.api.left();
            workspace.left = None;
            workspace.shown.clear();
            workspace.missing.clear();
            workspace.files.clear();
            hub.update(cx, |hub, _| (hub.looks, hub._channel) = (None, None));
        });
    }

    /// The workspace, for whatever is drawn or read while the shell is open.
    pub fn of(cx: &App) -> &Self {
        cx.global::<Self>()
    }
    /// The same, unless the person is in none.
    pub fn try_of(cx: &App) -> Option<&Self> {
        cx.try_global::<Self>().filter(|workspace| !workspace.over)
    }
    /// Said by the shell when another app is opened.
    pub fn leave(route: Route, cx: &mut App) {
        cx.global_mut::<Self>().left = Some(route);
    }
    /// Said by the shell when another place is opened.
    pub fn arrive(route: Option<Route>, app: Option<(&'static str, &'static str)>, cx: &mut App) {
        Self::now(cx).update(cx, |now, cx| {
            if now.at != route || now.app != app {
                (now.at, now.app) = (route, app);
                cx.notify();
            }
        });
    }
    /// Said by whoever opens a file and knows what it is, so that it has its name and its frame at once and not when
    /// the server has answered.
    pub fn expect_file(id: &str, name: &str, kind: &str, cx: &mut App) {
        let known = (name.to_owned().into(), kind.to_owned().into());
        cx.global_mut::<Self>().files.insert(id.to_owned(), known);
    }
    /// The name and the kind of a file, as far as they were on the screen.
    pub fn file(id: &str, cx: &App) -> Option<(SharedString, SharedString)> {
        Self::of(cx).files.get(id).cloned()
    }
    /// Where the person is, for what stands beside the app that is open: `cx.observe` it.
    pub fn now(cx: &App) -> Entity<Now> {
        Self::of(cx).now.clone()
    }
    /// The place that is open.
    pub fn at(cx: &App) -> Option<Route> {
        Self::now(cx).read(cx).at.clone()
    }
    pub fn hub(cx: &App) -> Entity<Hub> {
        Self::of(cx).hub.clone()
    }

    /// Whose answers these are in the store.
    pub fn account(&self) -> String {
        account(&self.api, &self.me)
    }
    /// What the person wrote or arranged under a name and the workspace does not have. It outlives the client and every
    /// cleaning, and goes when they sign out.
    pub fn own<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        self.store.own(&self.account(), name)
    }
    pub fn keep_own(&self, name: &str, value: &impl Serialize) {
        if !self.signed_out {
            self.store.keep_own(&self.account(), name, value);
        }
    }
    /// Takes everything of the person off this computer. What a view still writes on its way out, as a composer its
    /// draft, is not kept either.
    pub fn sign_out(cx: &mut App) {
        Self::forget(cx);
        let workspace = cx.global_mut::<Self>();
        workspace.signed_out = true;
        workspace.store.sign_out(&workspace.account());
    }
    /// Takes the answers of the workspace off this computer, with those that are still on their way.
    pub fn forget(cx: &App) {
        let workspace = Self::of(cx);
        if let Some(kept) = workspace.api.kept() {
            kept.end();
        }
        workspace.store.forget(&workspace.account());
    }
    pub fn drop_own(&self, name: &str) {
        self.store.drop_own(&self.account(), name);
    }
    /// Whether something waits here to be sent, which signing out would lose.
    pub fn is_waiting(&self) -> bool {
        !self.store.owned(&self.account(), UNSENT).is_empty()
    }
    pub fn has(&self, module: &str) -> bool {
        self.modules.contains(module)
    }
}

pub(crate) fn account(api: &Api, me: &Me) -> String {
    let organization = me.workspace.as_ref().map_or("", |here| &here.id);
    format!("{} {} {organization}", api.address(), me.user.id)
}

/// Opens a place of the workspace: in the client where it has that place, and in the browser otherwise. A file opens in
/// the client's own window, and beside a window that was taken out of it in another such window.
pub fn open(route: Route, window: &mut Window, cx: &mut App) {
    let apart = crate::apart::is_apart(window, cx);
    if apart && (crate::apart::takes(&route, window, cx) || crate::apart::opens(&route, window, cx))
    {
        return;
    }
    if let Some(open) = Workspace::try_of(cx).map(|workspace| workspace.open.clone()) {
        open(route, window, cx);
    }
}

/// Opens a link from a message, a file or the server: a place of the workspace, or the browser.
pub fn open_link(link: &str, window: &mut Window, cx: &mut App) {
    let address = Workspace::of(cx).api.address().to_string();
    if let Some(route) = Route::parse(link, &address) {
        return open(route, window, cx);
    }
    if let Some(path) = link.strip_prefix('/') {
        browse(&format!("{address}/{path}"), cx);
    } else if ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| link.starts_with(scheme))
    {
        browse(link, cx);
    }
}

/// The page's own form of a place, in the person's browser, where they are signed in already.
pub fn open_in_browser(route: &Route, cx: &App) {
    browse(&format!("{}/{route}", Workspace::of(cx).api.address()), cx);
}

/// Hands an address to the system. The tour, which has no browser, hears it.
fn browse(address: &str, cx: &App) {
    if !Online::Browser.allow(cx) {
        return;
    }
    #[cfg(feature = "testing")]
    crate::tour::heard(address);
    cx.open_url(address);
}

/// An app of the client. The shell makes its page once, when it is first opened, and keeps it.
#[derive(Clone)]
pub struct Entry {
    /// The app's name in the page's addresses, and in the client's own ids.
    pub id: &'static str,
    /// The text id of its name.
    pub name: &'static str,
    /// The module of the workspace it belongs to. The app is there where the module is on.
    pub module: &'static str,
    /// The first parts of the routes it takes: `chat` for `#/chat/…`.
    pub routes: &'static [&'static str],
    /// Whether it stands on the rail before the person chose what does. "All apps" has every one.
    pub pinned: bool,
    pub page: fn(&mut Window, &mut App) -> Box<dyn Opened>,
}

/// A page of the client's settings that an app brings: what is about this computer and that app.
#[derive(Clone)]
pub struct SettingsPart {
    pub id: &'static str,
    /// The text id of its name.
    pub name: &'static str,
    pub icon: &'static str,
    /// The module of the workspace it belongs to.
    pub module: &'static str,
    pub view: fn(&mut Window, &mut App) -> AnyView,
}

#[derive(Default)]
struct SettingsParts(Vec<SettingsPart>);
impl Global for SettingsParts {}

impl SettingsPart {
    /// Adds the page after the client's own. Once, when the client starts.
    pub fn add(self, cx: &mut App) {
        cx.default_global::<SettingsParts>().0.push(self);
    }
    /// The ones of the modules that are on.
    pub fn all(cx: &App) -> Vec<Self> {
        let workspace = Workspace::of(cx);
        let parts = cx.try_global::<SettingsParts>();
        let parts = parts.into_iter().flat_map(|parts| &parts.0);
        let parts = parts.filter(|part| workspace.has(part.module));
        parts.cloned().collect()
    }
}

/// What stands alone at the right of an app, such as a file.
#[derive(Clone, Copy)]
pub struct Neighbor<'a> {
    pub place: &'a Route,
    /// What the app may take of the room both have, so that the other can still be read.
    pub most: Pixels,
    /// The room both have.
    pub room: Pixels,
    /// How wide the person drew the app there.
    pub drawn: Option<Pixels>,
}
impl Neighbor<'_> {
    /// Between `least` and `most` as wide as the person drew it, and `usual` before that.
    pub fn leaves(&self, usual: Pixels, least: f32, most: f32) -> (Pixels, Limits) {
        let limits = Limits::new(least, self.most.min(px(most)));
        (limits.hold(self.drawn.unwrap_or(usual)), limits)
    }
}

/// An app's page. `go` is told where to go: at first, and whenever a link leads into the app.
pub trait Page: gpui::Render + 'static {
    /// Creation is an explicit user action, never a side effect of replaying a link or history.
    fn create(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>);
    /// What waits for the person in the app, for its mark in the rail: nothing as long as the page has not read it.
    /// [`crate::count`] has the number until then.
    fn waiting(&self, _cx: &App) -> Option<usize> {
        Some(0)
    }
    /// Where the next of what waits for the person is: two clicks on the app in the rail go there.
    fn next_waiting(&self, _cx: &App) -> Option<Route> {
        None
    }
    /// What it shows now, for the title of a window that shows nothing else.
    fn title(&self, _cx: &App) -> Option<SharedString> {
        None
    }
    /// The person came to the app, or went elsewhere in the workspace. The page is kept either way.
    fn shown(&mut self, _shown: bool, _window: &mut Window, _cx: &mut Context<Self>) {}
    /// The bar of a window that shows nothing else, where more stands in it than a title: `apart::bar`, and what
    /// belongs under it at the head of the window.
    fn bar(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }
    /// What it has in the client's bar, for a place that has no head of its own to hold it.
    fn aside(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }
    /// Its window is to be closed. What has to be saved first is waited for, and the answer says whether it may be.
    fn leave(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Task<bool>> {
        None
    }
    /// Something that stands alone, such as a file, is open at its right; or nothing is any more. An app whose list leads
    /// from one such place to the next, or that talks about them, answers how wide it stays there and how wide it can be
    /// drawn. None gives the other the whole room.
    fn beside(
        &mut self,
        _other: Option<Neighbor>,
        _cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        None
    }
    /// Whether it shows this place of its own without what is open at its right being closed.
    fn keeps(&self, _route: &Route) -> bool {
        false
    }
    /// Whether it has the whole of its window now, with nothing of the client around it: a slideshow on the full screen.
    fn fills(&self, _window: &Window, _cx: &App) -> bool {
        false
    }
}

pub trait Opened {
    fn create(&self, window: &mut Window, cx: &mut App);
    fn view(&self) -> AnyView;
    fn go(&self, route: &Route, window: &mut Window, cx: &mut App);
    fn waiting(&self, cx: &App) -> Option<usize>;
    fn next_waiting(&self, cx: &App) -> Option<Route>;
    fn title(&self, cx: &App) -> Option<SharedString>;
    fn shown(&self, shown: bool, window: &mut Window, cx: &mut App);
    fn bar(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement>;
    fn aside(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement>;
    fn leave(&self, window: &mut Window, cx: &mut App) -> Option<Task<bool>>;
    fn beside(&self, other: Option<Neighbor>, cx: &mut App) -> Option<(Pixels, Limits)>;
    fn keeps(&self, route: &Route, cx: &App) -> bool;
    fn fills(&self, window: &Window, cx: &App) -> bool;
}
impl<P: Page> Opened for Entity<P> {
    fn create(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |page, cx| page.create(window, cx));
    }
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn go(&self, route: &Route, window: &mut Window, cx: &mut App) {
        self.update(cx, |page, cx| page.go(route, window, cx));
    }
    fn waiting(&self, cx: &App) -> Option<usize> {
        self.read(cx).waiting(cx)
    }
    fn next_waiting(&self, cx: &App) -> Option<Route> {
        self.read(cx).next_waiting(cx)
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        self.read(cx).title(cx)
    }
    fn shown(&self, shown: bool, window: &mut Window, cx: &mut App) {
        self.update(cx, |page, cx| page.shown(shown, window, cx));
    }
    fn bar(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        self.update(cx, |page, cx| page.bar(window, cx))
    }
    fn aside(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        self.update(cx, |page, cx| page.aside(window, cx))
    }
    fn leave(&self, window: &mut Window, cx: &mut App) -> Option<Task<bool>> {
        self.update(cx, |page, cx| page.leave(window, cx))
    }
    fn beside(&self, other: Option<Neighbor>, cx: &mut App) -> Option<(Pixels, Limits)> {
        self.update(cx, |page, cx| page.beside(other, cx))
    }
    fn keeps(&self, route: &Route, cx: &App) -> bool {
        self.read(cx).keeps(route)
    }
    fn fills(&self, window: &Window, cx: &App) -> bool {
        self.read(cx).fills(window, cx)
    }
}

/// Makes a view that is there whichever app is open.
pub type Over = fn(&mut Window, &mut App) -> AnyView;
static OVER: Mutex<Vec<Over>> = Mutex::new(vec![]);

/// Puts a view at the foot of the window, under whichever app is open: for what goes on while the person is
/// elsewhere, such as a call. The shell makes it once for each workspace that is opened. It takes the height it needs,
/// or none, and what it places absolutely stands over the content.
pub fn over(view: Over) {
    let mut all = OVER.lock().unwrap();
    if !all.iter().any(|known| std::ptr::fn_addr_eq(*known, view)) {
        all.push(view);
    }
}
/// The views of `over`, for the shell.
pub fn overs() -> Vec<Over> {
    OVER.lock().unwrap().clone()
}

/// Shows everything about a notice over whatever is open, by the notice's id.
pub type Details = fn(String, &mut Window, &mut App);
static DETAILS: Mutex<Option<Details>> = Mutex::new(None);

/// The app of the notifications says how it shows one, for the others that list what was told.
pub fn details_with(show: Details) {
    *DETAILS.lock().unwrap() = Some(show);
}
/// Shows a notice as the bell does. False where no app does.
pub fn show_details(id: &str, window: &mut Window, cx: &mut App) -> bool {
    let show = *DETAILS.lock().unwrap();
    if let Some(show) = show {
        show(id.to_owned(), window, cx);
    }
    show.is_some()
}

/// `Entry::page` for a page that is made with `new(window, cx)`.
#[macro_export]
macro_rules! page {
    ($page:ty) => {
        |window, cx| Box::new(gpui::AppContext::new(cx, |cx| <$page>::new(window, cx)))
    };
}

/// Something that is read from the workspace.
#[derive(Clone, Debug, Default)]
pub enum Loaded<T> {
    #[default]
    Waiting,
    Ready(T),
    Failed(CallError),
}
impl<T> Loaded<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            _ => None,
        }
    }
    pub fn ready_mut(&mut self) -> Option<&mut T> {
        match self {
            Self::Ready(value) => Some(value),
            _ => None,
        }
    }
    /// Takes an answer. A failure does not wipe out what is shown already.
    pub fn take(&mut self, answer: Answer<T>) {
        match answer {
            Ok(value) => *self = Self::Ready(value),
            Err(error) if self.ready().is_none() => *self = Self::Failed(error),
            Err(_) => {}
        }
    }
}

/// Calls to the workspace from a view. Each comes back on the main thread, and not at all once the view is gone.
pub trait Calls<V: 'static> {
    fn call<C: Capability>(
        &mut self,
        input: C::Input,
        then: impl FnOnce(&mut V, Answer<C::Output>, &mut Context<V>) + 'static,
    );
    /// The same, with the window for what the answer opens or focuses.
    fn call_in<C: Capability>(
        &mut self,
        window: &Window,
        input: C::Input,
        then: impl FnOnce(&mut V, Answer<C::Output>, &mut Window, &mut Context<V>) + 'static,
    );
    /// Shows the last answer at once, and the new one when it comes: `then` may be called twice. When the view reads
    /// the same again, only the new one comes. `name` names the answer in the store, with whatever tells it from
    /// others of the capability. Every other read is kept too, and comes from the store where the workspace cannot be
    /// reached; this one does not wait to find that out.
    fn read<C: Capability>(
        &mut self,
        name: &str,
        input: C::Input,
        then: impl FnMut(&mut V, Answer<C::Output>, &mut Context<V>) + 'static,
    );
    /// Like read, with a local snapshot for the background update. The first callback
    /// argument after the view distinguishes an immediate preview from a verified answer.
    fn read_delta<C: Capability>(
        &mut self,
        name: String,
        input: C::Input,
        retain: fn(&C::Output) -> bool,
        update: impl FnOnce(&Api, C::Input, Option<C::Output>) -> Answer<C::Output> + Send + 'static,
        then: impl FnMut(&mut V, bool, Answer<C::Output>, &mut Context<V>) + 'static,
    ) where
        C::Output: Clone + Serialize;
    /// Reads again when something changed: `again` is called once for a burst of events whose kinds begin with one of
    /// `kinds`, and whenever something may have been missed. It lasts as long as what it answers is kept.
    fn follow(
        &mut self,
        kinds: &'static [&'static str],
        again: impl Fn(&mut V, &mut Context<V>) + 'static,
    ) -> Subscription;
    /// Keeps an optional part of an open page in step with the services it uses.
    fn follow_modules(
        &mut self,
        modules: &'static [&'static str],
        again: impl Fn(&mut V, &mut Context<V>) + 'static,
    ) -> Subscription;
    /// Whether the person can use a capability at this moment. One that asks a model can be there and yet have none to
    /// ask, and is then not offered.
    fn usable(
        &mut self,
        id: &'static str,
        then: impl FnOnce(&mut V, bool, &mut Context<V>) + 'static,
    );
    /// Any blocking work with the workspace, such as several calls in a row or a file.
    fn work<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(Api) -> T + Send + 'static,
        then: impl FnOnce(&mut V, T, &mut Context<V>) + 'static,
    );
    /// The same, with the window for what the answer opens or says.
    fn work_in<T: Send + 'static>(
        &mut self,
        window: &Window,
        work: impl FnOnce(Api) -> T + Send + 'static,
        then: impl FnOnce(&mut V, T, &mut Window, &mut Context<V>) + 'static,
    );
}

/// What a view does with an answer, without and with the window. These and what is made of them know no answer and no
/// view by its type, or only the view: it is written once, and not for each of the thousands of calls.
type Then<V> = Box<dyn FnMut(&mut V, Found, &mut Context<V>)>;
type ThenIn<V> = Box<dyn FnOnce(&mut V, Found, &mut Window, &mut Context<V>)>;
type Again<V> = Rc<dyn Fn(&mut V, &mut Context<V>)>;
type Finds = Box<dyn FnOnce(&mpsc::UnboundedSender<Found>) + Send>;
type Takes = Box<dyn FnMut(Found, &mut AsyncApp) -> bool>;
type TakesIn = Box<dyn FnOnce(Found, &mut AsyncWindowContext)>;

/// Hands every answer on. It ends with the answers, or once `then` says that nobody waits any more.
fn hand(mut answers: mpsc::UnboundedReceiver<Found>, mut then: Takes, cx: &App) {
    cx.spawn(async move |cx| {
        while let Some(answer) = answers.next().await {
            if !then(answer, cx) {
                break;
            }
        }
    })
    .detach();
}
fn hand_in(answer: oneshot::Receiver<Found>, then: TakesIn, window: &Window, cx: &App) {
    window
        .spawn(cx, async move |cx| {
            if let Ok(answer) = answer.await {
                then(answer, cx);
            }
        })
        .detach();
}

/// Does the work aside, and tells the view of everything it finds.
fn tell<V: 'static>(work: Finds, mut then: Then<V>, cx: &Context<V>) {
    let view = cx.weak_entity();
    let (send, answers) = mpsc::unbounded();
    drop(work::aside(
        Box::new(move || work(&send)) as Box<dyn FnOnce() + Send>
    ));
    let then = move |answer, cx: &mut AsyncApp| {
        let told = view.update(cx, |view, cx| {
            then(view, answer, cx);
            cx.notify();
        });
        told.is_ok()
    };
    hand(answers, Box::new(then), cx);
}
fn tell_in<V: 'static>(work: work::Finds, then: ThenIn<V>, window: &Window, cx: &Context<V>) {
    let view = cx.weak_entity();
    let then = move |answer, cx: &mut AsyncWindowContext| {
        let _ = view.update_in(cx, |view, window, cx| {
            then(view, answer, window, cx);
            cx.notify();
        });
    };
    hand_in(work::aside(work), Box::new(then), window, cx);
}

/// How long to group related changes before asking for a fresh view.
pub const REREAD_DELAY: Duration = Duration::from_millis(150);

/// Calls `again` once for a burst of what concerns it.
fn heeds<V: 'static>(
    kinds: &'static [&'static str],
    again: Again<V>,
    cx: &mut Context<V>,
) -> Subscription {
    let soon = Rc::new(Cell::new(false));
    let hub = Workspace::hub(cx);
    cx.subscribe(&hub, move |_, _, news, cx| {
        let concerns = match news {
            News::Event(event) => kinds.iter().any(|kind| event.kind.starts_with(kind)),
            News::Reread => true,
            News::Online(_) | News::SignedOut | News::Left => false,
        };
        if !concerns || soon.replace(true) {
            return;
        }
        let (again, soon) = (again.clone(), soon.clone());
        cx.spawn(async move |view: WeakEntity<V>, cx| {
            cx.background_executor().timer(REREAD_DELAY).await;
            soon.set(false);
            let _ = view.update(cx, |view, cx| again(view, cx));
        })
        .detach();
    })
}

impl<V: 'static> Calls<V> for Context<'_, V> {
    fn call<C: Capability>(
        &mut self,
        input: C::Input,
        then: impl FnOnce(&mut V, Answer<C::Output>, &mut Context<V>) + 'static,
    ) {
        self.work(
            move |api| api.call::<C>(&input),
            move |view, answer, cx| {
                heed(&answer, cx);
                then(view, answer, cx);
            },
        );
    }

    fn call_in<C: Capability>(
        &mut self,
        window: &Window,
        input: C::Input,
        then: impl FnOnce(&mut V, Answer<C::Output>, &mut Window, &mut Context<V>) + 'static,
    ) {
        self.work_in(
            window,
            move |api| api.call::<C>(&input),
            move |view, answer, window, cx| {
                heed(&answer, cx);
                then(view, answer, window, cx);
            },
        );
    }

    fn read<C: Capability>(
        &mut self,
        name: &str,
        input: C::Input,
        mut then: impl FnMut(&mut V, Answer<C::Output>, &mut Context<V>) + 'static,
    ) {
        let api = Workspace::of(self).api.clone();
        let name = name.to_owned();
        let this = (self.entity_id(), format!("{} {name}", C::ID));
        let first = self.global_mut::<Workspace>().shown.insert(this);
        let work = move |send: &mpsc::UnboundedSender<Found>| {
            if first && let Some(last) = api.last::<C>(&name) {
                let _ = send.unbounded_send(Box::new(Answer::Ok(last)));
            }
            let _ = send.unbounded_send(Box::new(api.read::<C>(&name, &input)));
        };
        let then = move |view: &mut V, answer, cx: &mut Context<V>| {
            let answer: Answer<C::Output> = found(answer);
            heed(&answer, cx);
            then(view, answer, cx);
        };
        tell(Box::new(work), Box::new(then), self);
    }

    fn read_delta<C: Capability>(
        &mut self,
        name: String,
        input: C::Input,
        retain: fn(&C::Output) -> bool,
        update: impl FnOnce(&Api, C::Input, Option<C::Output>) -> Answer<C::Output> + Send + 'static,
        mut then: impl FnMut(&mut V, bool, Answer<C::Output>, &mut Context<V>) + 'static,
    ) where
        C::Output: Clone + Serialize,
    {
        let api = Workspace::of(self).api.clone();
        let work = move |send: &mpsc::UnboundedSender<Found>| {
            let previous = api.last::<C>(&name).filter(retain);
            if let Some(last) = &previous {
                let _ = send.unbounded_send(Box::new((true, Answer::Ok(last.clone()))));
            }
            let answer = api.reconcile::<C>(&name, input, previous, update, retain);
            let _ = send.unbounded_send(Box::new((false, answer)));
        };
        let then = move |view: &mut V, answer, cx: &mut Context<V>| {
            let (local, answer): (bool, Answer<C::Output>) = found(answer);
            heed(&answer, cx);
            then(view, local, answer, cx);
        };
        tell(Box::new(work), Box::new(then), self);
    }

    fn follow(
        &mut self,
        kinds: &'static [&'static str],
        again: impl Fn(&mut V, &mut Context<V>) + 'static,
    ) -> Subscription {
        heeds(kinds, Rc::new(again), self)
    }

    fn follow_modules(
        &mut self,
        modules: &'static [&'static str],
        again: impl Fn(&mut V, &mut Context<V>) + 'static,
    ) -> Subscription {
        let hub = Workspace::hub(self);
        self.subscribe(&hub, move |view, _, changed: &ModulesChanged, cx| {
            if modules.iter().any(|id| changed.0.contains(*id)) {
                again(view, cx);
            }
        })
    }

    fn usable(
        &mut self,
        id: &'static str,
        then: impl FnOnce(&mut V, bool, &mut Context<V>) + 'static,
    ) {
        self.work(
            move |api| {
                let path = format!("/workspace-api/capabilities?availability={id}");
                let known: Answer<Vec<serde_json::Value>> = api.get(&path);
                known.is_ok_and(|known| {
                    known
                        .iter()
                        .any(|one| one["id"] == id && one["availability"]["state"] == "ready")
                })
            },
            then,
        );
    }

    fn work<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(Api) -> T + Send + 'static,
        then: impl FnOnce(&mut V, T, &mut Context<V>) + 'static,
    ) {
        let api = Workspace::of(self).api.clone();
        let work = move |send: &mpsc::UnboundedSender<Found>| {
            let _ = send.unbounded_send(Box::new(work(api)));
        };
        let mut then = Some(then);
        let then = move |view: &mut V, answer, cx: &mut Context<V>| {
            if let Some(then) = then.take() {
                then(view, found(answer), cx);
            }
        };
        tell(Box::new(work), Box::new(then), self);
    }

    fn work_in<T: Send + 'static>(
        &mut self,
        window: &Window,
        work: impl FnOnce(Api) -> T + Send + 'static,
        then: impl FnOnce(&mut V, T, &mut Window, &mut Context<V>) + 'static,
    ) {
        let api = Workspace::of(self).api.clone();
        let work = move || Box::new(work(api)) as Found;
        let then = move |view: &mut V, answer, window: &mut Window, cx: &mut Context<V>| {
            then(view, found(answer), window, cx);
        };
        tell_in(Box::new(work), Box::new(then), window, self);
    }
}

/// A call that finds nobody signed in tells the shell, whoever made it.
fn heed<T>(answer: &Answer<T>, cx: &mut App) {
    if matches!(answer, Err(CallError::SignedOut)) && Workspace::try_of(cx).is_some() {
        Workspace::hub(cx).update(cx, |_, cx| cx.emit(News::SignedOut));
    }
}

/// The system's main modifier with a key: Command on a Mac, Control elsewhere. `main_key!("k")`.
#[cfg(target_os = "macos")]
#[macro_export]
macro_rules! main_key {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}
#[cfg(not(target_os = "macos"))]
#[macro_export]
macro_rules! main_key {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

/// The person's language, wherever there is an `App`.
struct Spoken {
    language: Language,
    /// The one the client started with, the computer's.
    first: Language,
    /// The ids by the words of the language that was spoken before, where the person has chosen another.
    before: HashMap<String, String>,
}
impl Global for Spoken {}

/// Sets the language of everything that is drawn, the components' own words included.
pub fn speak(language: Language, cx: &mut App) {
    // The components have few words of their own, and none in some of the languages.
    gpui_component::set_locale(match language {
        Language::Chinese => "zh-CN",
        Language::Taiwanese => "zh-TW",
        Language::HongKong => "zh-HK",
        Language::Japanese => "ja",
        Language::Korean => "ko",
        Language::French => "fr",
        Language::Spanish => "es",
        Language::Italian => "it",
        Language::Portuguese => "pt-BR",
        Language::Russian => "ru",
        Language::Arabic => "ar",
        _ => "en",
    });
    formats::count_in(formats::of(language.tag()));
    crate::sides::turn(language.is_from_the_right(), cx);
    let spoken = cx.try_global::<Spoken>();
    let first = spoken.map_or(language, |spoken| spoken.first);
    let before = spoken.map(|spoken| spoken.language);
    let before = before.filter(|before| *before != language);
    cx.set_global(Spoken {
        language,
        first,
        before: before.map(crate::texts::ids).unwrap_or_default(),
    });
}

/// Begins in a language, before anyone is signed in: the client speaks it to whoever has chosen none for themselves.
pub fn begin_in(language: Language, cx: &mut App) {
    speak(language, cx);
    cx.global_mut::<Spoken>().first = language;
}

/// The language of the computer, which the client speaks where nobody has chosen one.
pub fn computers_language(cx: &App) -> Language {
    let spoken = cx.try_global::<Spoken>();
    spoken.map_or_else(|| cx.language(), |spoken| spoken.first)
}

/// Whether the person has chosen another language since the client was started.
pub(crate) fn has_respoken(cx: &App) -> bool {
    cx.try_global::<Spoken>()
        .is_some_and(|spoken| !spoken.before.is_empty())
}
/// The words that were kept from the language before, in the one that is spoken now.
pub(crate) fn respoken(words: &str, cx: &App) -> Option<SharedString> {
    let spoken = cx.try_global::<Spoken>()?;
    let now = spoken.language.text(spoken.before.get(words)?);
    (now != words).then_some(now)
}

pub trait Words {
    fn language(&self) -> Language;
    fn text(&self, id: &str) -> SharedString {
        self.language().text(id)
    }
    fn text_with(&self, id: &str, given: &[(&str, Given)]) -> SharedString {
        self.language().text_with(id, given)
    }
    /// Why something did not work. What the server says itself is in the person's language already.
    fn problem(&self, error: &CallError) -> SharedString {
        match error {
            CallError::Offline => self.text("ui.error.offline"),
            CallError::SignedOut => self.text("ui.error.signedOut"),
            CallError::Refused(refused) if !refused.message.is_empty() => {
                refused.message.clone().into()
            }
            CallError::Refused(_) | CallError::Unreadable(_) => self.text("ui.error.other"),
        }
    }
}
impl Words for App {
    fn language(&self) -> Language {
        self.try_global::<Spoken>()
            .map_or_else(Language::of_system, |spoken| spoken.language)
    }
}
