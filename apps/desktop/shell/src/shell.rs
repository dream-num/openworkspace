//! The frame: the bar with search, the state of the connection and notifications; the rail of apps; and the page of
//! the app that is open. A page is made when its app is first opened and kept until the person leaves the workspace.

use crate::{
    computer::restart_button,
    notices::Notices,
    search::Search,
    settings::{Models, Settings, among},
    updates::{State, Updates},
};
use gpui::{
    AnyElement, AnyView, App, Bounds, ClickEvent, Context, DragMoveEvent, Entity, EventEmitter,
    FocusHandle, FontWeight, MouseDownEvent, Pixels, Role, SharedString, Subscription, Window,
    actions, canvas, div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Disableable, menu::ContextMenuExt, popover::Popover, scroll::ScrollableElement,
};
use ows_api::{
    Capability,
    admin::{RoleAssignmentList, RoleAssignmentListInput},
    localization::{PreferencesGet, PreferencesGetOutput},
    organization::{AdminscopeList, AdminscopeListInput},
    workspace::ModuleList,
};
use ows_client::{Api, CallError, Known, Store};
use ows_ui::{
    Entry, Look, Named, News, Paints, Route, Sides, When, Words, Workspace,
    apart::{self, alone_at, has_window},
    beside::{self, Asked, Beside, Leaves, Now, Visited},
    brand::{self, Brand},
    count::Counts,
    edge::{Limits, Moved, Side, edge},
    formats,
    frame::{inner, window_bar},
    look::over,
    offer::{Offer, PreparedPage, asking, prepared},
    palette::PALETTES,
    parts::{
        Pressed, bar_button, bar_mark, card, column, count, heading, lifted, main_head, on_row,
        row, symbol, tiny_icon_button,
    },
    pieces,
    quiet::Quiet,
    sides,
    stopped::{self, Stopped},
    texts::Language,
    tongue::{self, Tongue},
    voice::summon::{self, Summon},
    when::Clock,
    wording,
    workspace::{Here, Me, Opened, open_in_browser, overs, speak},
};
use std::{cell::Cell, collections::HashMap, rc::Rc};

mod again;
mod alone;
mod guides;
mod links;
mod menu;
mod rail;
mod services;
use alone::Alone;
use guides::{Guide, Guides};
pub use menu::signed_out_menus;
use ows_ui::shortcuts::Key;

actions!(shell, [CloseBeside]);
const CONTEXT: &str = "Shell";
const BESIDE: &str = "Beside";

/// The keys of the shell, for the client's start.
pub fn keys(cx: &mut App) {
    menu::keys(cx);
    cx.bind_keys([gpui::KeyBinding::new("escape", CloseBeside, Some(BESIDE))]);
}

/// What the workspace says before the shell opens. It is read off the main thread, and kept, so that the client
/// starts without a network too.
pub struct Begin {
    me: Me,
    portraits: bool,
    modules: Vec<ows_api::workspace::module_list::Module>,
    preferences: PreferencesGetOutput,
    /// Whether the apps that are only for some are for this person.
    offers: HashMap<&'static str, Offer>,
    /// Whether they were given a part of the administration, a department or a role, without being an administrator.
    delegated: bool,
    models: Models,
    /// The app that the person, their groups or the organization chose to start on.
    start: Option<String>,
    prepared: Option<PreparedPage>,
    /// How the organization looks, and what it says in its own words.
    brand: Option<serde_json::Value>,
    wording: Option<wording::Pack>,
    /// The client's texts in a language it does not bring along.
    tongue: Option<Tongue>,
}

/// Whether the person was given any part of the administration. What it is, Admin asks itself, in the browser. Without
/// an answer Admin is not offered, as it is there.
fn is_delegated(api: &Api) -> bool {
    let mine = Some(true);
    let scopes = api.call::<AdminscopeList>(&AdminscopeListInput {
        mine,
        ..Default::default()
    });
    let roles = || {
        api.call::<RoleAssignmentList>(&RoleAssignmentListInput {
            mine,
            ..Default::default()
        })
    };
    scopes.is_ok_and(|given| !given.scopes.is_empty())
        || roles().is_ok_and(|given| !given.assignments.is_empty())
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    principal: Me,
    default_avatar_style: Option<String>,
    models_configured: Option<bool>,
    enabled_suites: Option<Vec<String>>,
}
/// The part of the workspace that learns from the work, as `FEATURE_SUITES` of platform/core names it.
const LEARNS: &str = "ai.operations";

/// The app somebody chose to start on, from what `workspace.startpage.get` answers. Where nobody did, its answer is
/// the page's own beginning, and the client has its own.
fn chosen_start(answer: &serde_json::Value) -> Option<String> {
    let said = |name: &str| answer[name].as_str().filter(|text| !text.is_empty());
    let reason = said("reason").is_some_and(|reason| reason.starts_with("group"));
    let chosen = said("personalChoice").is_some() || said("organizationDefault").is_some();
    let start = said("startPage").filter(|_| chosen || reason);
    start.map(str::to_owned)
}

impl Begin {
    /// Asks the workspace, and takes what was kept from the last time where it cannot be reached. `lost` says that it
    /// is known to be out of reach. From then on nothing more is asked: each question would wait until its own
    /// connection is given up, which takes seconds.
    pub fn read(api: &Api, store: &Store, lost: bool) -> Result<Self, CallError> {
        let address = api.address().to_string();
        let lost = Cell::new(lost);
        let kept = |name: &str, ask: &dyn Fn() -> Result<serde_json::Value, CallError>| {
            let last = || store.answer(&address, name).ok_or(CallError::Offline);
            if lost.get() {
                return last();
            }
            match ask() {
                Ok(value) => {
                    store.keep(&address, name, &value);
                    Ok(value)
                }
                Err(error) if error.is_out_of_reach() => {
                    lost.set(true);
                    last()
                }
                Err(error) => Err(error),
            }
        };
        fn read<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, CallError> {
            serde_json::from_value(value).map_err(|error| CallError::Unreadable(error.to_string()))
        }
        let call = |id: &str| api.call_value(id, &serde_json::json!({}));
        let here: Session = read(kept("session", &|| api.get("/workspace-api/session"))?)?;
        // A refusal says no more than that the app is not for the person.
        let offers = asking()
            .into_iter()
            .map(|one| {
                let answer = kept(one.capability, &|| call(one.capability));
                (one.app, answer.map(one.read).unwrap_or_default())
            })
            .collect();
        let preferences: PreferencesGetOutput =
            read(kept(PREFERENCES, &|| call(PreferencesGet::ID))?)?;
        let me = here.principal;
        let role = me.workspace.as_ref().map(|here| here.role.as_str());
        let modules = read(kept("modules", &|| call(ModuleList::ID))?)?;
        let language = chosen_language(&preferences);
        // The first window speaks the computer's, and whoever chose none keeps it.
        let language = language.or_else(|| Language::known(api.language()));
        let tongue = match language.filter(|language| !language.is_brought() && !api.is_offline()) {
            // Without it the client speaks English, and the settings say why.
            Some(language) => tongue::read(api, store, language).ok().flatten(),
            None => None,
        };
        let brand = kept("brand", &|| call(brand::READ)).ok();
        let start = kept("startpage", &|| call("workspace.startpage.get"))
            .ok()
            .and_then(|answer| chosen_start(&answer));
        let prepared = start
            .as_deref()
            .and_then(|app| prepared(app, api, store, &me));
        let may_be_given = !me.administers() && role != Some("guest") && !lost.get();
        Ok(Self {
            delegated: may_be_given && is_delegated(api),
            me,
            portraits: here.default_avatar_style.as_deref() != Some("initials"),
            modules,
            // Without it the client says everything in its own words.
            wording: wording::read(api, store, &preferences.context.catalog_revision)
                .ok()
                .flatten(),
            preferences,
            tongue,
            offers,
            models: Models {
                there: here.models_configured == Some(true),
                learn: here
                    .enabled_suites
                    .is_some_and(|on| on.iter().any(|suite| suite == LEARNS)),
            },
            brand,
            start,
            prepared,
        })
    }

    /// The language that the person or their organization chose, as on the page, or the computer's where nobody did,
    /// and English where the texts of that one could not be had. The workspace says its own messages in the same one.
    pub fn language(&self, cx: &App) -> Language {
        let language = chosen_language(&self.preferences).unwrap_or_else(|| cx.language());
        let is_here = self.tongue.as_ref().map(Tongue::language) == Some(language);
        if language.is_brought() || is_here {
            language
        } else {
            Language::English
        }
    }

    /// Speaks this language, whatever the person chose.
    #[cfg(feature = "testing")]
    pub(crate) fn speak(&mut self, language: Language, api: &Api, store: &Store) {
        let locale = &mut self.preferences.preferences.ui_locale;
        locale.own = None;
        locale.source = "default".into();
        self.tongue = tongue::read(api, store, language).expect("the workspace has the language");
    }
}

/// What the person chose is kept under this name, for a start without a network.
pub(crate) const PREFERENCES: &str = "preferences";

pub(crate) fn chosen_language(seen: &PreferencesGetOutput) -> Option<Language> {
    let locale = &seen.preferences.ui_locale;
    let chosen = locale.own.is_some() || locale.source != "default";
    chosen.then(|| Language::of([locale.value.clone()]))
}

/// How the person reads times, from what they and their organization chose.
pub(crate) fn clock(chosen: &PreferencesGetOutput, language: Language) -> Clock {
    let mut clock = Clock::new(language);
    let context = &chosen.context;
    // This computer's zone holds as on the page: not where the organization settled one for everybody.
    let settled = chosen.preferences.time_zone.locked.is_some();
    if settled || !chosen.preferences.follow_device.value {
        clock.place(&context.time_zone);
    }
    // A region that somebody chose, for this person or for everyone, comes before the way of their language.
    let format = &chosen.preferences.format_locale;
    if format.source != "default" || format.locked.is_some() {
        clock.region = Some(formats::nearest(&context.format_locale));
        clock.twelve_hours = matches!(context.hour_cycle.as_str(), "h11" | "h12");
    }
    clock.begin_week(context.first_day_of_week);
    clock
}

/// The person left the workspace, or their session ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    SignedOut,
    /// They asked to.
    SignOut,
    /// They work in another of their organizations, where this is what they see first.
    Moved(Option<Route>),
    /// They go to another workspace and stay signed in to this one, which is open until the other one is.
    Elsewhere(Elsewhere),
    /// They take the workspace on this computer off it, and with `data` what they made in it.
    LocalRemoved {
        data: bool,
    },
    /// They take everything the client keeps off this computer, and the client ends.
    AllRemoved,
}

/// Where the person goes from the workspace that is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Elsewhere {
    /// They are signed in there already.
    Known(Known),
    /// To one that is not known here yet.
    New,
    /// To the one on this computer, which may have to be fetched first.
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum At {
    App(usize),
    /// A place that is no part of an app, such as a file.
    Alone(Route),
    /// The help centre, or a person's first steps.
    Guide(Guide),
    All,
    Settings,
}

pub struct Shell {
    pub(crate) demo: Option<crate::demo::Banner>,
    services: services::Services,
    entries: Rc<Vec<Entry>>,
    pages: HashMap<usize, Box<dyn Opened>>,
    counts: Entity<Counts>,
    /// The places that stand alone and have a page still, the one that was looked at last at the end.
    alone: Vec<Alone>,
    /// The app that stays at the left of such a place, so that the person goes on from there.
    with: Option<usize>,
    /// How wide the person drew the apps there, by their ids.
    company: HashMap<String, f32>,
    /// How narrow and how wide the one that is there now can be drawn.
    stands: Cell<Option<Limits>>,
    /// Such a place that a press has just opened. The second press of a double click gives it a window.
    pressed: Option<apart::Pressed<Route>>,
    at: At,
    /// The address each app was last opened with.
    places: HashMap<usize, Route>,
    prepared: Option<(usize, PreparedPage)>,
    /// Where the person was, and where in that they are.
    trail: Vec<(At, Option<Route>)>,
    step: usize,
    /// Whether a page is being told its address now.
    telling: Rc<Cell<bool>>,
    search: Entity<Search>,
    /// Where the bar's field stands: the search opens in its place.
    field: Rc<Cell<Bounds<Pixels>>>,
    notices: Entity<Notices>,
    settings: Entity<Settings>,
    guides: Guides,
    models: Models,
    updates: Entity<Updates>,
    notices_open: bool,
    /// The panels that stand beside an app, those of them that were opened, and how wide one is.
    besides: Vec<Beside>,
    panels: HashMap<&'static str, Box<dyn Opened>>,
    beside: Option<&'static str>,
    /// What is clicked in the panel has its keys, also where no field is: Escape closes it.
    beside_focus: FocusHandle,
    width: Pixels,
    /// How wide the rail of apps was drawn.
    rail: Pixels,
    /// The apps the person put on it, where they chose.
    chosen: Option<Vec<String>>,
    /// Whether Admin is offered, which is a page of the browser.
    administers: bool,
    /// What stands under every app, such as a call that goes on.
    over: Vec<AnyView>,
    /// What has the focus where nothing else has it: without one, no key of the client is heard.
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<Ended> for Shell {}

impl Shell {
    /// Opens the workspace for whoever `begin` says is signed in.
    pub fn new(
        api: Api,
        store: Store,
        begin: Begin,
        entries: Vec<Entry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        menu::attach(window, cx);
        let language = if api.is_offline() {
            cx.language()
        } else {
            begin.language(cx)
        };
        begin.tongue.into_iter().for_each(tongue::take);
        speak(language, cx);
        wording::wear(begin.wording, cx);
        let clock = clock(&begin.preferences, language);
        let modules = services::enabled(begin.modules);
        let (shell, own) = (cx.weak_entity(), window.window_handle());
        apart::stands_in(window, cx);
        let telling = Rc::new(Cell::new(false));
        let told = telling.clone();
        Workspace::begin(
            Here {
                api,
                store,
                me: begin.me,
                clock,
                modules,
                portraits: begin.portraits,
            },
            move |route, window, cx| {
                let shell = shell.clone();
                let leads_on = told.get();
                let go = move |window: &mut Window, cx: &mut App| {
                    let _ = shell.update(cx, |shell, cx| {
                        if leads_on {
                            shell.forget(&route);
                        }
                        shell.go(route, window, cx);
                    });
                };
                // An app may open a place from inside its own update.
                if window.window_handle() == own {
                    return window.defer(cx, go);
                }
                // A window of its own, such as that of a call, leads to a place in this one.
                cx.defer(move |cx| {
                    let _ = own.update(cx, |_, window, cx| {
                        window.activate_window();
                        go(window, cx);
                    });
                });
            },
            cx,
        );
        Brand::begin(begin.brand, cx);
        let workspace = Workspace::of(cx);
        let administers = workspace.me.administers() || begin.delegated;
        let services = services::Services::new(entries, begin.offers);
        let entries = services.entries(workspace);
        let hub = Workspace::hub(cx);
        let search =
            cx.new(|cx| Search::new(entries.clone(), administers, begin.models, window, cx));
        let notices = cx.new(|cx| Notices::new(window, cx));
        let settings = cx
            .new(|cx| Settings::new(begin.preferences, entries.clone(), begin.models, window, cx));
        let updates = Updates::of(cx);
        let quiet = Quiet::of(cx);
        let counts = cx.new(Counts::new);
        let stopped = Stopped::begin(administers, cx);
        let _subscriptions = vec![
            cx.subscribe_in(
                &hub,
                window,
                |this, _, _: &ows_ui::workspace::ServicesChanged, window, cx| {
                    this.check_services(window, cx);
                },
            ),
            cx.observe(&updates, |_, _, cx| cx.notify()),
            cx.subscribe(&hub, |_, _, news: &News, cx| match news {
                News::SignedOut => cx.emit(Ended::SignedOut),
                News::Online(_) => cx.notify(),
                _ => {}
            }),
            cx.subscribe(&settings, |_, _, ended: &Ended, cx| cx.emit(ended.clone())),
            cx.observe(&notices, |_, _, cx| cx.notify()),
            cx.observe(&quiet, |_, _, cx| cx.notify()),
            cx.observe(&counts, |_, _, cx| cx.notify()),
            cx.observe_window_activation(window, again::on_return(stopped, settings.clone(), cx)),
            cx.observe_in(&Workspace::now(cx), window, |this, now, window, cx| {
                let Now { at, beside, .. } = now.read(cx);
                let mut besides = this.besides.iter();
                let panel = besides.find(|one| Some(one.id) == *beside);
                let open = *beside;
                // A place that shows the same, and more of it, has no panel beside it.
                if let (Some(panel), Some(at)) = (panel, at)
                    && (panel.whole)(at)
                {
                    return now.update(cx, |now, cx| {
                        now.beside = None;
                        cx.notify();
                    });
                }
                this.put_beside(open, window, cx);
            }),
            cx.subscribe_in(
                &Workspace::now(cx),
                window,
                |this, now, asked: &Asked, window, cx| {
                    let open = now.read(cx).beside;
                    this.put_beside(open, window, cx);
                    if let Some(panel) = open.and_then(|open| this.panels.get(open)) {
                        panel.go(&asked.0, window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &Workspace::now(cx),
                window,
                |this, _, _: &Leaves, window, cx| this.close_alone(window, cx),
            ),
            cx.subscribe_in(
                &Workspace::now(cx),
                window,
                |this, _, visited: &Visited, window, cx| this.is_out(&visited.0, window, cx),
            ),
            // The field that had it is gone with its page, and the page that came has none.
            cx.on_focus_lost(window, |this, window, cx| this.focus.focus(window, cx)),
        ];
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut this = Self {
            services,
            entries,
            pages: HashMap::new(),
            counts,
            alone: vec![],
            with: None,
            company: alone::kept(cx),
            stands: Cell::default(),
            pressed: None,
            at: At::All,
            places: HashMap::new(),
            prepared: None,
            trail: vec![],
            step: 0,
            telling,
            search,
            field: Rc::default(),
            notices,
            settings,
            guides: Guides::default(),
            models: begin.models,
            updates,
            notices_open: false,
            besides: beside::all(cx),
            panels: HashMap::new(),
            beside: None,
            beside_focus: cx.focus_handle(),
            width: beside::kept(cx),
            rail: rail::kept(&Workspace::of(cx).store),
            chosen: rail::chosen(&Workspace::of(cx).store),
            administers,
            over: vec![],
            demo: None,
            focus,
            _subscriptions,
        };
        this.over = overs().into_iter().map(|make| make(window, cx)).collect();
        let offered = |entry: &Entry| {
            this.services
                .offers
                .get(entry.id)
                .is_some_and(|offer| offer.first)
        };
        let chosen = |entry: &Entry| begin.start.as_deref() == Some(entry.id);
        let first = this.entries.iter().position(chosen);
        this.prepared = first.zip(begin.prepared);
        let first = first.or_else(|| this.entries.iter().position(offered));
        match first.or_else(|| this.entries.iter().position(|entry| entry.pinned)) {
            Some(first) => this.open(At::App(first), None, window, cx),
            None => this.open(At::All, None, window, cx),
        }
        this
    }

    /// Where a page of the browser's settings is here, that has an address of its own there.
    fn moved(&self, route: Route) -> Route {
        let has = |id: &str| self.entries.iter().any(|entry| entry.id == id);
        match (route.part(0), route.part(1)) {
            // The local examples are uploads which Drive can show without a web editor.
            (Some("file"), Some(id)) if self.demo.is_some() => Route::of(["drive", "preview", id]),
            (Some("message-style"), _) => Route::of(["settings", "message-style"]),
            // Task reminders retain this address even on a workspace without Calendar.
            (Some("calendar"), Some("tasks")) => {
                let mut route = route;
                route.path.remove(0);
                route
            }
            (Some("notifications"), Some("settings")) => Route::of(["settings", "notices"]),
            (Some("connections"), _) if has("flows") => Route::of(["settings", "connections"]),
            // The conversation with the person's own agent is one of Chat's.
            (Some("agent"), Some("talk")) if has("chat") => {
                let mut route = route;
                route.path = vec!["chat".into(), "agent".into()];
                route
            }
            (Some("chat"), Some("agent")) if !has("chat") => {
                let mut route = route;
                route.path = vec!["agent".into(), "talk".into()];
                route
            }
            _ => route,
        }
    }

    /// Goes to a place of the workspace. One the client has no app for opens in the browser, where the person is
    /// signed in too.
    pub fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        let route = self.moved(route);
        if let Some((_, place)) = alone_at(&route, cx) {
            // One that was taken out stays there, also where a notice or a link leads to it.
            if has_window(&place, cx) {
                apart::opens(&route, window, cx);
                self.notices_open = false;
                return cx.notify();
            }
            self.pressed = Some(apart::Pressed::now(route.clone()));
            return self.open(At::Alone(place), Some(route), window, cx);
        }
        if let Some(guide) = Guide::of(&route) {
            return self.open(At::Guide(guide), Some(route), window, cx);
        }
        let first = route.part(0).unwrap_or_default().to_owned();
        if first == "settings" {
            let part = route.part(1).unwrap_or_default();
            self.settings
                .update(cx, |settings, cx| settings.show(part, window, cx));
            return self.open(At::Settings, None, window, cx);
        }
        let entry = self
            .entries
            .iter()
            .position(|entry| entry.routes.contains(&first.as_str()));
        match entry {
            Some(entry) if self.stays_beside(entry, &route, cx) => {
                self.lead_beside(entry, route, window, cx);
            }
            Some(entry) => self.open(At::App(entry), Some(route), window, cx),
            None => {
                // The list of notices would otherwise stay over the window that the person leaves for the browser.
                self.notices_open = false;
                open_in_browser(&route, cx);
                cx.notify();
            }
        }
    }

    /// Whether an app is nothing but settings.
    fn is_setting(&self, entry: usize) -> bool {
        among(self.entries[entry].id)
    }

    /// Opens an app in a window of its own, at the place where the person is in it.
    fn open_apart(&mut self, app: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.entries.iter().position(|entry| entry.id == app) else {
            return;
        };
        let place = self.places.get(&at).cloned();
        apart::open_app(&self.entries[at], place, window, cx);
    }

    /// A page that was told its address leads on to `route`, since what was there has moved. The address is left out of
    /// where the person was: going back to it would lead on once more, and they would never get past it.
    fn forget(&mut self, route: &Route) {
        // Where the person was in the app that stands beside a file is no step of its own.
        if matches!(self.at, At::Alone(_)) {
            return;
        }
        let first = route.part(0).unwrap_or_default();
        if (self.entries.iter()).any(|entry| entry.routes.contains(&first)) {
            self.trail.truncate(self.step);
        }
    }

    fn open(&mut self, at: At, route: Option<Route>, window: &mut Window, cx: &mut Context<Self>) {
        self.trail.truncate(self.step + 1);
        if self.trail.last() != Some(&(at.clone(), route.clone())) {
            self.trail.push((at.clone(), route.clone()));
        }
        self.step = self.trail.len() - 1;
        self.show(at, route, window, cx);
    }

    fn show(&mut self, at: At, route: Option<Route>, window: &mut Window, cx: &mut Context<Self>) {
        if self.at != at {
            self.leave(window, cx);
        }
        self.at = at;
        self.notices_open = false;
        self.accompany(window, cx);
        let place = match self.at.clone() {
            At::App(entry) => {
                let listed = self.is_setting(entry);
                Workspace::now(cx).update(cx, |now, _| now.listed = listed);
                let page = self.lead(entry, route, window, cx);
                page.shown(true, window, cx);
                let view = page.view();
                let place = self.places.get(&entry).cloned();
                if let Some(place) = place.as_ref().filter(|_| listed) {
                    self.settings
                        .update(cx, |settings, cx| settings.hold(place, view, cx));
                }
                place
            }
            At::Alone(place) => self.show_alone(place, route, window, cx),
            At::Guide(guide) => {
                self.show_guide(guide, route.as_ref(), window, cx);
                Some(guide.place())
            }
            At::Settings => {
                self.settings.update(cx, |settings, cx| settings.alone(cx));
                None
            }
            At::All => None,
        };
        let first = place.as_ref().and_then(|place| place.part(0));
        let mut entries = self.entries.iter();
        let app = entries.find(|entry| first.is_some_and(|first| entry.routes.contains(&first)));
        let app = app.map(|entry| (entry.id, entry.name));
        Workspace::arrive(place, app, cx);
        cx.notify();
    }

    /// The page of an app, which is made when it is first asked for, at a place in it.
    fn lead(
        &mut self,
        entry: usize,
        route: Option<Route>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> &dyn Opened {
        let page = self.entries[entry].page;
        let new = !self.pages.contains_key(&entry);
        let page = self.pages.entry(entry).or_insert_with(|| {
            match self.prepared.take_if(|(at, _)| *at == entry) {
                Some((_, make)) => make(window, cx),
                None => page(window, cx),
            }
        });
        if new {
            let app = self.entries[entry].id;
            self.counts.update(cx, |counts, _| counts.is_open(app));
        }
        if new || route.is_some() {
            let route = route.unwrap_or_else(|| Route::of([self.entries[entry].routes[0]]));
            self.telling.set(true);
            page.go(&route, window, cx);
            self.telling.set(false);
            self.places.insert(entry, route);
        }
        &**page
    }

    /// What waits for the person in an app, whether or not they have opened it.
    fn waits(&self, entry: usize, cx: &App) -> usize {
        let own = self.pages.get(&entry).and_then(|page| page.waiting(cx));
        self.counts.read(cx).of(self.entries[entry].id, own)
    }

    /// Opens a panel beside the app that is open, or closes the one that stands there.
    fn put_beside(
        &mut self,
        open: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.beside == open {
            return;
        }
        let before = std::mem::replace(&mut self.beside, open);
        if let Some(panel) = before.and_then(|id| self.panels.get(id)) {
            panel.shown(false, window, cx);
            // Where the focus was is gone with it.
            self.focus.focus(window, cx);
        }
        let brought = self.besides.iter().find(|one| Some(one.id) == open);
        if let Some(Beside { id, page, .. }) = brought.copied() {
            let new = !self.panels.contains_key(id);
            let panel = self.panels.entry(id).or_insert_with(|| page(window, cx));
            if new {
                panel.go(&Route::of([id]), window, cx);
            }
            self.beside_focus.focus(window, cx);
            panel.shown(true, window, cx);
        }
        cx.notify();
    }

    fn walk(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.step.checked_add_signed(by) else {
            return;
        };
        if let Some((at, route)) = self.trail.get(step).cloned() {
            self.step = step;
            self.show(at, route, window, cx);
        }
    }

    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Search::open(&self.search, self.field.clone(), window, cx);
    }

    fn bar(
        &self,
        room: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<ows_ui::shortcuts::Heading>, impl IntoElement + use<>) {
        let paint = cx.paint();
        let online = Workspace::hub(cx).read(cx).online;
        let unread = self.notices.read(cx).unread;
        // As the page's: filled while something is unread, and a moon while Do not disturb lasts.
        let holds = Quiet::of(cx).read(cx).until(cx.clock()).is_some();
        let bell = match (holds, unread) {
            (true, _) => "bedtime-fill",
            (_, 0) => "notifications",
            _ => "notifications-fill",
        };
        let shell = cx.entity();
        let notices = self.notices.clone();
        let on = paint.on_chrome;
        let step = |id: &'static str, icon: &str, label: SharedString, by: isize, ends: bool| {
            let go = cx.listener(move |this, _: &ClickEvent, window, cx| this.walk(by, window, cx));
            let button = bar_button(id, icon, label, cx).disabled(ends).on_click(go);
            div().relative().occlude().child(button).named(id)
        };
        let back = step(
            "back",
            "arrow_back",
            Key::Back.tip(&cx.text(Key::Back.label())),
            -1,
            self.step == 0,
        );
        let ends = self.step + 1 >= self.trail.len();
        let forward = step(
            "forward",
            "arrow_forward",
            Key::Forward.tip(&cx.text(Key::Forward.label())),
            1,
            ends,
        );
        let aside = match &self.at {
            At::Alone(place) => self.alone_of(place).map(Alone::page),
            _ => None,
        };
        let aside = aside.and_then(|page| page.aside(window, cx));
        let field = self.field.clone();
        let (ground, line) = paint.field(paint.chrome, on, 0.18);
        let buttons = self.beside_buttons(cx);
        // Reserve the navigation pair, window controls, bell and a draggable gap
        // before sharing the remaining width between the menu and the search field.
        let mut space = room - px(360.);
        let mut first = None;
        let menus = (!cfg!(target_os = "macos")).then(|| {
            space -= px(36. * buttons.len().saturating_sub(1) as f32);
            if aside.is_some() || !online {
                space -= px(100.);
            }
            let (width, heading, menus) =
                ows_ui::shortcuts::menu_bar(space - px(240.), on, window, cx);
            first = Some(heading);
            space -= width;
            menus
        });
        let bar = window_bar(BAR, paint.chrome, on)
            .when_some(menus, |bar, menus| bar.menus(menus))
            .child(
                row()
                    .flex_1()
                    .justify_to_end()
                    .gap(px(4.))
                    .pe(px(8.))
                    .child(back)
                    .child(forward),
            )
            .child(
                row()
                    .id("find")
                    .role(Role::Search)
                    .aria_label(cx.text("shell.find"))
                    .relative()
                    .occlude()
                    .flex_none()
                    .w(space.max(px(220.)).min(px(643.)))
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(line)
                    .cursor_pointer()
                    .bg(ground)
                    .hover(|field| field.bg(over(on, 0.06, ground)))
                    .text_size(px(13.))
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                // The search that lies there was drawn for the place before.
                                if field.replace(bounds) != bounds {
                                    window.on_next_frame(|window, _| window.refresh());
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(symbol("search").size(px(16.)))
                    .child(div().flex_1().says(cx.text("shell.find")))
                    .child(
                        div()
                            .opacity(0.72)
                            .text_size(px(12.))
                            .says(Key::Search.hint()),
                    )
                    .named("find")
                    .on_click(cx.listener(|this, _, window, cx| this.find(window, cx))),
            )
            .child(
                row()
                    .flex_1()
                    .justify_to_end()
                    .gap(px(8.))
                    .ps(px(8.))
                    // Room for the count, which stands out over the bell's right side.
                    .pe(px(20.))
                    // A newer client is there: one click, whenever it suits the person.
                    .children(
                        matches!(self.updates.read(cx).state, State::Ready { .. }).then(|| {
                            let restart = restart_button(&self.updates, cx);
                            div().relative().occlude().child(restart)
                        }),
                    )
                    .child(self.connection(online, cx))
                    .children(aside.map(|aside| div().relative().occlude().child(aside)))
                    .children(buttons)
                    .children(Workspace::of(cx).has("notifications").then(|| {
                        div()
                            .relative()
                            .occlude()
                            .child(
                                Popover::new("notices")
                                    .anchor(gpui::Anchor::TopRight)
                                    .open(self.notices_open)
                                    .p_0()
                                    .on_open_change(move |open, _, cx| {
                                        shell.update(cx, |shell, cx| {
                                            shell.notices_open = *open;
                                            if *open {
                                                shell
                                                    .notices
                                                    .update(cx, |notices, cx| notices.read(cx));
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .trigger(
                                        bar_button("bell", bell, cx.text("shell.notices"), cx)
                                            .named("bell"),
                                    )
                                    .content(move |_, _, _| notices.clone()),
                            )
                            // Beside the bell's shoulder, and never over the bell itself.
                            .children(
                                self.badge(unread, cx)
                                    .map(|count| count.absolute().top(px(-4.)).starts_at(px(15.))),
                            )
                    })),
            );
        (first, bar)
    }

    /// The buttons of the panels, on every page but those that show the same as the panel.
    fn beside_buttons(&self, cx: &mut Context<Self>) -> Vec<gpui::Div> {
        let on = cx.paint().on_chrome;
        let now = Workspace::now(cx).read(cx);
        let there = self.besides.iter().copied();
        let there: Vec<_> = there.filter(|one| !now.has_in_it(one)).collect();
        there
            .into_iter()
            .map(|one| {
                let open = self.beside == Some(one.id);
                let name = (one.name)(cx);
                // The star can be held too, and one speaks to the agent.
                let is_star = one.id == summon::PANEL;
                let hint = summon::shown(cx).hint.filter(|_| is_star);
                let says = hint.map_or(name.clone(), |hint| format!("{name} · {hint}").into());
                let says = if is_star {
                    Key::Assistant.tip(&says)
                } else {
                    says
                };
                let mark = match is_star {
                    true => summon::star(20., cx),
                    false => pieces::app_mark(one.id, 20., cx),
                };
                let turn = cx.listener(move |_, _: &ClickEvent, _, cx| {
                    if is_star && Summon::was_held(cx) {
                        return;
                    }
                    Workspace::now(cx).update(cx, |now, cx| {
                        now.beside = (!open).then_some(one.id);
                        cx.notify();
                    });
                });
                div()
                    .relative()
                    .occlude()
                    .rounded(px(6.))
                    .when(open, |button| button.bg(on.opacity(0.2)))
                    .child(
                        bar_mark(one.id, mark, says, cx)
                            .accessibility_label(name)
                            .on_click(turn),
                    )
                    .children(is_star.then(|| summon::frame(6., cx)).flatten())
                    .children(is_star.then(|| summon::holds(cx)))
                    .named(format!("beside {}", one.id))
            })
            .collect()
    }
    /// Goes back to the last place that is none of these. Says whether there was one.
    fn back_past(
        &mut self,
        these: impl Fn(&At) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let before = &self.trail[..=self.step];
        let Some(step) = before.iter().rposition(|(at, _)| !these(at)) else {
            return false;
        };
        let (at, route) = self.trail[step].clone();
        self.step = step;
        self.show(at, route, window, cx);
        true
    }
    /// Whether the workspace can be reached. It is worth a word only while it cannot.
    fn connection(&self, online: bool, cx: &App) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let say = cx.text(if online {
            "shell.connected"
        } else {
            "shell.offline"
        });
        row()
            .id("state")
            .role(Role::Status)
            .aria_label(say.clone())
            .relative()
            .map(|state| {
                if online {
                    return state.size(px(2.)).named("online");
                }
                state
                    .h(px(24.))
                    .gap(px(6.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(paint.warning_container)
                    .text_color(paint.on_warning_container)
                    .text_size(px(12.))
                    .font_weight(ows_ui::MEDIUM)
                    .child(symbol("cloud_off").size(px(16.)))
                    .says(say)
                    .named("offline")
            })
    }

    /// How many wait, on the frame: a rim of the frame's color sets it off from the icon under it.
    fn badge(&self, waiting: usize, cx: &App) -> Option<gpui::Div> {
        let rim = cx.paint().chrome;
        let badge = count(waiting, cx)?;
        Some(div().p(px(2.)).rounded_full().bg(rim).child(badge))
    }

    /// Every app, by what one does with it.
    fn all(&self, room: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        // As many columns as fit, and all of them as wide as the room gives.
        let columns = (f32::from(room - px(32.)) / 216.).floor().clamp(1., 6.) as u16;
        let group = |id: &str| {
            let place = GROUPS.iter().position(|(_, apps)| apps.contains(&id));
            place.unwrap_or(GROUPS.len() - 1)
        };
        let (shell, on_rail) = (cx.entity(), self.on_rail());
        let groups = GROUPS.iter().enumerate().map(|(place, (title, _))| {
            let apps = self.entries.iter().enumerate();
            let apps = apps.filter(|(_, entry)| group(entry.id) == place && !among(entry.id));
            let mut cards: Vec<_> = apps
                .map(|(at, entry)| (entry.id, cx.text(entry.name), Some(at)))
                .collect();
            // Admin is about the whole organization, and is the page's alone.
            if self.administers && place == group("admin") {
                cards.insert(0, ("admin", cx.text("shell.admin"), None));
            }
            let cards: Vec<_> = cards
                .into_iter()
                .map(|(id, name, at)| {
                    let stands = on_rail.iter().any(|one| one == id);
                    let (icon, label) = match stands {
                        true => ("keep_off", "shell.rail.takeOff"),
                        false => ("keep", "shell.rail.putOn"),
                    };
                    let pin =
                        tiny_icon_button(("pin", at.unwrap_or_default()), icon, cx.text(label))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.put_on_rail(id, !stands, window, cx);
                            }))
                            .named(format!("pin {id}"));
                    let shell = shell.clone();
                    let waits = at.map_or(0, |at| self.waits(at, cx));
                    let card = card(cx)
                        .id(id)
                        .group(id)
                        .along()
                        .items_center()
                        .role(Role::Button)
                        .aria_label(name.clone())
                        .relative()
                        .min_w_0()
                        .h(px(56.))
                        .gap(px(12.))
                        .px(px(12.))
                        .pressed(paint.focus_ring)
                        .hover(|card| card.bg(paint.card_hover).shadow(lifted()))
                        .child(pieces::app_tile(id, 36., cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                // A long name takes a second line.
                                .line_clamp(2)
                                .text_ellipsis()
                                .font_weight(ows_ui::MEDIUM)
                                .says(name),
                        )
                        .children(count(waits, cx))
                        .children(at.is_none().then(|| {
                            symbol("open_in_new")
                                .size(px(16.))
                                .text_color(paint.on_surface_variant)
                        }))
                        .named(format!("card {id}"))
                        .on_click(cx.listener(move |this, _, window, cx| match at {
                            Some(at) if this.entries.get(at).is_some_and(|one| one.id == id) => {
                                this.open(At::App(at), None, window, cx)
                            }
                            Some(_) => {}
                            None => open_in_browser(&Route::of([id]), cx),
                        }));
                    if at.is_none() {
                        return card.into_any_element();
                    }
                    card.child(on_row(("pin-place", at.unwrap_or_default()), id, |focus| {
                        pin.track_focus(focus).into_any_element()
                    }))
                    .context_menu(move |menu, _, cx| Self::menu_of_app(menu, &shell, id, cx))
                    .into_any_element()
                })
                .collect();
            (!cards.is_empty()).then(|| {
                column()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .says(cx.text(title)),
                    )
                    .child(div().tiles(columns, cards).gap(px(12.)))
            })
        });
        let groups: Vec<_> = groups.flatten().collect();
        let links = self.links(columns, cx);
        column()
            .size_full()
            .bg(paint.content)
            .child(
                main_head(cx)
                    .bg(paint.surface)
                    .child(heading(cx.text("shell.all"))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    div().size_full().overflow_y_scrollbar().child(
                        column()
                            .p(px(16.))
                            .gap(px(28.))
                            .children(groups)
                            .children(links),
                    ),
                ),
            )
    }
}

/// How the launcher sorts the apps. One that stands in no group is in the last.
const GROUPS: [(&str, &[&str]); 5] = [
    (
        "shell.all.talk",
        &["chat", "mail", "meet", "calendar", "contacts", "groups"],
    ),
    (
        "shell.all.content",
        &[
            "drive", "doc", "smartdoc", "sheet", "slide", "base", "board", "pdf", "forms", "sites",
            "company",
        ],
    ),
    (
        "shell.all.work",
        &[
            "workbench",
            "tasks",
            "projects",
            "approvals",
            "flows",
            "notifications",
        ],
    ),
    (
        "shell.all.agents",
        &["copilot", "agent", "agents", "connect", "my-learning"],
    ),
    ("shell.all.manage", &["admin", "security"]),
];

impl Shell {
    /// The room under the bar, which hears how the panel in it is drawn wider.
    fn with_panel(&self, room: Pixels, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .relative()
            .along()
            .flex_1()
            .min_h_0()
            .on_drag_move(
                cx.listener(move |this, drag: &DragMoveEvent<Grip>, window, cx| {
                    let (at, whole) = (drag.event.position.x, inner(window).size.width);
                    match drag.drag(cx) {
                        Grip::Rail => {
                            this.draw_rail(sides::after_start(at, drag.bounds), whole, cx)
                        }
                        Grip::Panel => {
                            let wide = sides::before_end(at, drag.bounds) - px(RIM);
                            this.width = beside::fitting(wide, room);
                            cx.notify();
                        }
                        Grip::App(app) => {
                            let rail = whole - room;
                            let wide = sides::after_start(at, drag.bounds) - rail;
                            this.draw_company(*app, wide, cx);
                        }
                    }
                }),
            )
            .on_drop(cx.listener(|this, grip: &Grip, _, cx| match grip {
                Grip::Rail => this.keep_rail(cx),
                Grip::Panel => beside::keep(Some(this.width), cx),
                Grip::App(_) => this.keep_company(cx),
            }))
    }

    /// The panel that is open. It stands beside the page where there is room for both, and over it otherwise.
    fn panel(&self, room: Pixels, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let open = self.beside?;
        let view = self.panels.get(open)?.view();
        let width = beside::fitting(self.width, room);
        let shell = cx.entity();
        let moved = move |moved, _: &mut Window, cx: &mut App| {
            shell.update(cx, |this, cx| {
                match moved {
                    Moved::To(wide) => {
                        this.width = wide;
                        beside::keep(Some(wide), cx);
                    }
                    Moved::Back => {
                        beside::keep(None, cx);
                        this.width = beside::kept(cx);
                    }
                }
                cx.notify();
            });
        };
        let label = cx.text("shell.beside.width");
        let drawn = (width, beside::limits(room), Side::After);
        let primary = cx.paint().primary;
        let grip = edge("beside-grip", label, drawn, primary, Grip::Panel, moved, cx)
            .starts_at(px(-RIM - 2.))
            .named("beside-grip");
        let panel = div()
            .key_context(BESIDE)
            .track_focus(&self.beside_focus)
            .on_action(cx.listener(|_, _: &CloseBeside, window, cx| beside::close(window, cx)))
            .relative()
            .along()
            .flex_none()
            .w(width)
            .h_full()
            .child(sheet(view.into_any_element(), cx))
            .child(grip);
        let covers = room - width < px(APP);
        Some(panel.when(covers, |panel| {
            panel
                .absolute()
                .top_0()
                .bottom_0()
                .at_end()
                .shadow(lifted())
        }))
    }
}

/// What is dragged to draw the panel wider, the rail, or the app that stands beside a document.
#[derive(Clone, Copy)]
enum Grip {
    Panel,
    Rail,
    App(usize),
}

/// The page of an app: one sheet with round corners, in a rim of the frame's color. The renderer clips to rectangles
/// alone, so the rim lies over the page and its inner corners round it off.
fn sheet(page: AnyElement, cx: &App) -> impl IntoElement {
    let paint = cx.paint();
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .pe(px(RIM))
        .pb(px(RIM))
        .child(div().size_full().bg(paint.surface).child(page))
        .child(
            div()
                .absolute()
                .top(px(-RIM))
                .starts_at(px(-RIM))
                .at_end()
                .bottom_0()
                .border(px(RIM))
                .border_color(paint.chrome)
                .rounded(px(RIM + 6.)),
        )
}

/// How high the bar is, and the rim around the page of an app (`docs/ui/slack/shell.md`).
const BAR: f32 = 40.;
const RIM: f32 = 4.;
/// The least an app can be used in beside a panel.
const APP: f32 = 560.;

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let whole = inner(window).size.width;
        let rail = rail::fitting(self.rail, whole);
        let room = whole - rail;
        // A panel that has no room beside the page lies over it.
        let panel = self.beside.map(|_| beside::fitting(self.width, room));
        let panel = panel.filter(|panel| room - *panel >= px(APP));
        let taken = panel.unwrap_or_default();
        let page: Option<AnyElement> = match &self.at {
            // What is nothing but settings stands beside their list.
            At::App(entry) if self.is_setting(*entry) => {
                Some(self.settings.clone().into_any_element())
            }
            At::App(entry) => self
                .pages
                .get(entry)
                .map(|page| page.view().into_any_element()),
            At::Alone(place) => {
                let (place, free) = (place.clone(), room - taken - px(RIM));
                self.draw_alone(&place, free, cx)
            }
            At::Guide(guide) => (self.guides.view(*guide)).map(IntoElement::into_any_element),
            At::Settings => Some(self.settings.clone().into_any_element()),
            At::All => None,
        };
        let filling = match &self.at {
            At::App(entry) => self.pages.get(entry),
            _ => None,
        };
        let filling = filling.filter(|page| page.fills(window, cx));
        let filling = filling.map(|page| page.view());
        let bar = filling.is_none().then(|| self.bar(whole, window, cx));
        let first = bar.as_ref().and_then(|(first, _)| *first);
        summon::hears(column(), cx)
            .key_context(CONTEXT)
            .on_action(ows_ui::shortcuts::window_keys(first))
            .children(ows_ui::shortcuts::layer(window, cx))
            .size_full()
            .bg(paint.chrome)
            .text_color(paint.on_surface)
            .font_family(cx.theme().font_family.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            // A place of its own, without a size: a click beside a field leaves the focus where it is.
            .child(div().absolute().track_focus(&self.focus))
            .child(second_press(cx.entity()))
            .map(|shell| match filling {
                Some(page) => shell.child(div().flex_1().min_h_0().child(page)),
                None => shell
                    .children(bar.map(|(_, bar)| bar))
                    .children(self.demo.as_ref().map(|banner| banner.draw(cx)))
                    .children(stopped::banner(cx))
                    .child(
                        self.with_panel(room, cx)
                            .child(self.rail(rail, inner(window).size.height, cx))
                            .child(sheet(
                                match page {
                                    Some(page) => page,
                                    None => self.all(room - taken, cx).into_any_element(),
                                },
                                cx,
                            ))
                            .children(self.panel(room, cx))
                            .child(self.rail_edge(rail, whole, cx)),
                    ),
            })
            .children(self.over.clone())
            .child(ows_ui::who::layer(window, cx))
    }
}

/// Hears the second press of a double click wherever it lands: what the search found is in a layer over the client, which
/// keeps presses from what lies under it.
fn second_press(shell: Entity<Shell>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |press: &MouseDownEvent, phase, window, cx| {
                if !phase.capture() {
                    return;
                }
                shell.update(cx, |this, cx| {
                    if apart::Pressed::again(&mut this.pressed, press).is_some() {
                        cx.stop_propagation();
                        this.take_out(window, cx);
                    }
                });
            });
        },
    )
    .absolute()
}

/// The palettes, light and dark, with their names, for settings and commands.
pub fn palettes(cx: &App) -> Vec<(&'static str, SharedString)> {
    PALETTES
        .iter()
        .map(|palette| {
            let id = palette.id.replace('.', "-");
            (palette.id, cx.text(&format!("shell.palette.{id}")))
        })
        .collect()
}

/// How the client looks on this computer: a palette, and light, dark or as the system is.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct Appearance {
    pub palette: String,
    /// None follows the system.
    pub dark: Option<bool>,
}
impl Appearance {
    const NAME: &str = "appearance";
    pub fn kept(store: &Store) -> Self {
        store.choice(Self::NAME).unwrap_or(Self {
            palette: PALETTES[0].id.to_owned(),
            dark: None,
        })
    }
    pub fn keep(&self, store: &Store) {
        store.choose(Self::NAME, self);
    }
    pub fn apply(&self, cx: &mut App) {
        menu::invalidate(cx);
        let system = Look::of_system(cx.window_appearance()).dark;
        Look::new(&self.palette, self.dark.unwrap_or(system)).apply(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::localization::PreferencesGetOutput;
    use ows_client::{Address, Client};
    use serde_json::json;
    use std::{
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    #[test]
    fn a_zone_the_organization_settled_comes_before_this_computers() {
        let mut chosen = PreferencesGetOutput::default();
        chosen.context.time_zone = "Pacific/Chatham".into();
        chosen.preferences.follow_device.value = true;
        let zone = |chosen: &PreferencesGetOutput| {
            let clock = clock(chosen, Language::English);
            clock.zone.iana_name().map(str::to_owned)
        };
        assert_ne!(zone(&chosen).as_deref(), Some("Pacific/Chatham"));
        chosen.preferences.time_zone.locked = Some(Default::default());
        assert_eq!(zone(&chosen).as_deref(), Some("Pacific/Chatham"));
        chosen.preferences.time_zone.locked = None;
        chosen.preferences.follow_device.value = false;
        assert_eq!(zone(&chosen).as_deref(), Some("Pacific/Chatham"));
    }

    #[test]
    fn a_start_without_an_answer_asks_once_and_shows_what_was_kept() {
        // Something that takes each connection and says nothing.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = Address::parse(&listener.local_addr().unwrap().to_string()).unwrap();
        let tried = Arc::new(AtomicUsize::new(0));
        let counts = tried.clone();
        std::thread::spawn(move || {
            for connection in listener.incoming() {
                counts.fetch_add(1, Ordering::SeqCst);
                drop(connection);
            }
        });
        let address = address.unencrypted();
        let api = Api::with_cookie(&Client::default(), address, "ow_session=token", "en-US");
        let store = Store::in_memory();
        let read = |lost| Begin::read(&api, &store, lost).map(|begin| begin.me.user.name);
        assert_eq!(read(false), Err(CallError::Offline));

        let account = api.address().to_string();
        let grace = json!({ "principal": { "user": { "id": "g", "name": "Grace Hopper" } } });
        store.keep(&account, "session", &grace);
        store.keep(&account, PREFERENCES, &PreferencesGetOutput::default());
        store.keep(&account, "modules", &json!([]));
        tried.store(0, Ordering::SeqCst);
        assert_eq!(read(false).unwrap(), "Grace Hopper");
        assert_eq!(tried.load(Ordering::SeqCst), 1);
        // Known beforehand, it is not asked at all.
        assert_eq!(read(true).unwrap(), "Grace Hopper");
        assert_eq!(tried.load(Ordering::SeqCst), 1);
    }
}
