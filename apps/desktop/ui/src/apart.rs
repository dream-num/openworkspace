//! A place of the workspace in a window of its own, beside the client's window: a file, and what a person keeps in
//! sight while they go on elsewhere, such as a conversation. Such a window goes when the client's own is closed for
//! good, and with the workspace.

use crate::{
    Named, Paints, Route, Words,
    beside::{self, Asked, Beside, Leaves, Now, Visited},
    frame::{WindowBar, inner, on_close, window_bar, window_options},
    parts::{HEAD, bar_button, bar_mark, column, icon_button, icon_mark, row},
    pieces,
    sides::Sides,
    voice::summon::{self, Summon},
    workspace::{Entry, Opened, Workspace},
};
use gpui::{
    AnyElement, AnyView, AnyWindowHandle, App, AppContext, Bounds, Context, Entity, FocusHandle,
    Global, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, Styled, Subscription, TitlebarOptions, WeakEntity, Window, WindowBounds,
    WindowOptions, div, point, prelude::FluentBuilder, px, size,
};
use gpui_component::{ActiveTheme, Root, TitleBar};
use std::{
    collections::HashMap,
    rc::Rc,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub(crate) const CONTEXT: &str = "Apart";

/// How many places that stand alone keep their page in the client's window: the one that is seen and those before it, so
/// that going from one to the other is at once. The page of a document is a program of its own with some hundred
/// megabytes, so that it is the computer's memory that says it.
static AWAKE: AtomicUsize = AtomicUsize::new(2);

/// Says how much memory the computer has, in bytes, when the client starts.
pub fn has_memory(bytes: u64) {
    AWAKE.store(awake_with(bytes), Ordering::Relaxed);
}
/// One for every four gigabytes, two at least and four at most.
fn awake_with(bytes: u64) -> usize {
    (bytes / (4 << 30)).clamp(2, 4) as usize
}
/// How many there are.
pub fn awake() -> usize {
    AWAKE.load(Ordering::Relaxed)
}

/// How far each further window stands from the one before, and after how many they begin again.
const STEP: f32 = 28.;
const STEPS: usize = 6;

/// What kind of window a place gets.
#[derive(Clone, Copy)]
pub struct Kind {
    /// Under which name the client keeps how large the person made the last one.
    pub name: &'static str,
    pub size: (f32, f32),
    pub least: (f32, f32),
    /// Whether the assistant has room beside the page.
    pub beside: bool,
}
impl Kind {
    /// One conversation, one message.
    pub const CONVERSATION: Self = Self {
        name: "conversation",
        size: (460., 640.),
        least: (360., 420.),
        beside: false,
    };
    /// One mail with its answers.
    pub const LETTER: Self = Self {
        name: "letter",
        size: (780., 720.),
        least: (520., 420.),
        beside: false,
    };
    /// A whole app.
    pub const APP: Self = Self {
        name: "app",
        size: (1060., 720.),
        least: (760., 480.),
        beside: true,
    };
    /// A document.
    pub const FILE: Self = Self {
        name: "file",
        size: (1180., 800.),
        least: (680., 420.),
        beside: true,
    };

    fn choice(&self) -> String {
        format!("window.{}", self.name)
    }
}

/// Places that are no part of an app: each stands alone, such as a file. The client's window shows it in the place of
/// the app the person came from, and it can have a window of its own.
#[derive(Clone, Copy)]
pub struct Alone {
    /// How their addresses begin. The part after it says which one it is.
    pub under: &'static [&'static str],
    /// The module of the workspace they belong to.
    pub module: &'static str,
    pub kind: Kind,
    pub page: fn(&mut Window, &mut App) -> Box<dyn Opened>,
}
/// Such places with the app they are of, and the parts after `under` that are places of the app itself.
struct Of {
    one: Alone,
    app: &'static str,
    but: &'static [&'static str],
}
static ALONE: Mutex<Vec<Of>> = Mutex::new(vec![]);

/// Brings such places. Once, when the client starts.
pub fn alone(one: Alone) {
    alone_in(one.module, &[], one);
}
/// The same for the places of `app` where that has another name than its module, or where some addresses under them are
/// the app's own: `but` are the parts these have after `under`.
pub fn alone_in(app: &'static str, but: &'static [&'static str], one: Alone) {
    let mut all = ALONE.lock().unwrap();
    if !all.iter().any(|known| known.one.under == one.under) {
        all.push(Of { one, app, but });
    }
}

struct One {
    /// What it was opened for. It stays with everything below that place.
    place: Route,
    /// The first parts of the other addresses it takes, where it shows a whole app.
    routes: &'static [&'static str],
    kind: Kind,
    /// None until the system has opened it.
    window: Option<(AnyWindowHandle, WeakEntity<Apart>, Entity<Now>)>,
}
impl One {
    fn takes(&self, route: &Route) -> bool {
        let first = route.part(0).unwrap_or_default();
        route.path.starts_with(&self.place.path) || self.routes.contains(&first)
    }
}
#[derive(Default)]
struct Windows {
    open: Vec<One>,
    /// The client's own window.
    client: Option<AnyWindowHandle>,
    _closed: Option<Subscription>,
    #[cfg(feature = "testing")]
    out_of_sight: bool,
}
impl Global for Windows {}

impl Windows {
    fn is_seen(&self) -> bool {
        #[cfg(feature = "testing")]
        return !self.out_of_sight;
        #[cfg(not(feature = "testing"))]
        true
    }
}

/// Opens these windows without showing them, for a walk that nobody is to see.
#[cfg(feature = "testing")]
pub fn stay_out_of_sight(cx: &mut App) {
    cx.default_global::<Windows>().out_of_sight = true;
}
/// The windows that are open, for a walk, in the order they were opened.
#[cfg(feature = "testing")]
pub fn windows(cx: &App) -> Vec<(Route, AnyWindowHandle)> {
    let windows = cx.try_global::<Windows>();
    let open = windows.into_iter().flat_map(|windows| &windows.open);
    open.filter_map(|one| Some((one.place.clone(), one.window.as_ref()?.0)))
        .collect()
}

/// The names of the open places for the Window menu.
pub fn titles(cx: &App) -> Vec<(SharedString, AnyWindowHandle)> {
    let windows = cx.try_global::<Windows>();
    windows
        .into_iter()
        .flat_map(|windows| &windows.open)
        .filter_map(|one| {
            let (handle, view, _) = one.window.as_ref()?;
            Some((view.upgrade()?.read(cx).title.clone(), *handle))
        })
        .collect()
}

/// Says which window is the client's own, once the workspace is shown in it.
pub fn stands_in(client: &Window, cx: &mut App) {
    cx.default_global::<Windows>().client = Some(client.window_handle());
}
/// The client's own window, where the workspace is open.
pub fn client(cx: &App) -> Option<AnyWindowHandle> {
    let client = cx.try_global::<Windows>()?.client;
    client.filter(|client| cx.windows().contains(client))
}

/// A kind of file that the client draws itself, by the page of the app it belongs to: a form. It opens where every file
/// does, and nothing of the page is loaded for it.
#[derive(Clone, Copy)]
pub struct Drawn {
    pub kind: &'static str,
    /// How the address of one begins in its app, which takes the id of its file as well as its own.
    pub under: &'static str,
    pub page: fn(&mut Window, &mut App) -> Box<dyn Opened>,
}
impl Drawn {
    /// Where the app has what stands at such a place of a file.
    pub fn route(&self, file: &Route) -> Route {
        let mut route = file.clone();
        if let Some(first) = route.path.first_mut() {
            *first = self.under.to_owned();
        }
        route
    }
}
static DRAWN: Mutex<Vec<Drawn>> = Mutex::new(vec![]);

/// Brings such a kind. Once, when the client starts.
pub fn draws(one: Drawn) {
    let mut all = DRAWN.lock().unwrap();
    if !all.iter().any(|known| known.kind == one.kind) {
        all.push(one);
    }
}
/// Which app draws the files of a kind.
pub fn drawn(kind: &str) -> Option<Drawn> {
    let all = DRAWN.lock().unwrap();
    all.iter().find(|one| one.kind == kind).copied()
}

/// Whether there is such a window.
pub fn any(cx: &App) -> bool {
    cx.try_global::<Windows>()
        .is_some_and(|windows| !windows.open.is_empty())
}

/// The place that stands alone to which a route leads, and how it is shown.
pub fn alone_at(route: &Route, cx: &App) -> Option<(Alone, Route)> {
    let one = kind_of(route, |of| of.one)?;
    if !Workspace::of(cx).has(one.module) {
        return None;
    }
    let path = route.path.get(..=one.under.len())?.to_vec();
    let place = Route {
        path,
        query: vec![],
    };
    Some((one, place))
}
fn kind_of<T>(route: &Route, what: impl Fn(&Of) -> T) -> Option<T> {
    let all = ALONE.lock().unwrap();
    let mut all = all.iter();
    let of = all.find(|of| {
        let under = of.one.under;
        let begins = under.iter().enumerate();
        let which = route.part(under.len());
        begins
            .into_iter()
            .all(|(at, part)| route.part(at) == Some(*part))
            && !which.is_some_and(|which| of.but.contains(&which))
    });
    of.map(what)
}
/// The app that such a place belongs to, by its id: `drive` for a file.
pub fn module_of(place: &Route) -> Option<&'static str> {
    kind_of(place, |of| of.app)
}
/// Whether a place has a window of its own now.
pub fn has_window(place: &Route, cx: &App) -> bool {
    let windows = cx.try_global::<Windows>();
    windows.is_some_and(|windows| windows.open.iter().any(|one| one.place.path == place.path))
}

/// Opens a place that stands alone in a window of its own, or brings the window to the front that it has. Says whether
/// it is such a place.
pub fn opens(route: &Route, window: &Window, cx: &mut App) -> bool {
    let Some((one, place)) = alone_at(route, cx) else {
        return false;
    };
    Workspace::now(cx).update(cx, |_, cx| cx.emit(Visited(route.clone())));
    let what = What {
        at: route.clone(),
        name: SharedString::default(),
        routes: &[],
        kind: one.kind,
        place,
    };
    open_what(what, one.page, window, cx);
    true
}

/// Opens a whole app in a window of its own, with a page made anew.
pub fn open_app(entry: &Entry, at: Option<Route>, window: &Window, cx: &mut App) {
    let place = Route::of([entry.routes[0]]);
    let what = What {
        at: at.unwrap_or_else(|| place.clone()),
        name: cx.text(entry.name),
        routes: entry.routes,
        kind: Kind::APP,
        place,
    };
    open_what(what, entry.page, window, cx);
}

/// Opens a place in a window of its own, with a page made for it, or brings the window to the front that has it.
/// `name` stands in its bar until the page has a title.
pub fn open_apart(
    place: Route,
    name: impl Into<SharedString>,
    kind: Kind,
    page: impl FnOnce(&mut Window, &mut App) -> Box<dyn Opened> + 'static,
    window: &Window,
    cx: &mut App,
) {
    let what = What {
        at: place.clone(),
        name: name.into(),
        routes: &[],
        kind,
        place,
    };
    open_what(what, page, window, cx);
}

/// How long until the window that the place comes from is done with it. A web page there that had the keyboard gives it
/// back when it goes, which on X11 can take it from the new window again.
const SETTLES: Duration = Duration::from_millis(200);

/// What a window is opened for.
struct What {
    place: Route,
    /// Where in it the person goes first.
    at: Route,
    /// What it is called until its page has a title.
    name: SharedString,
    routes: &'static [&'static str],
    kind: Kind,
}

fn open_what(
    what: What,
    page: impl FnOnce(&mut Window, &mut App) -> Box<dyn Opened> + 'static,
    window: &Window,
    cx: &mut App,
) {
    let (place, at, kind) = (what.place.clone(), what.at.clone(), what.kind);
    let windows = cx.default_global::<Windows>();
    let seen = windows.is_seen();
    if let Some(one) = windows.open.iter().find(|one| one.place.path == place.path) {
        if let Some((there, view, _)) = one.window.clone() {
            cx.defer(move |cx| {
                let _ = there.update(cx, |_, window, cx| {
                    if seen {
                        window.activate_window();
                    }
                    if at != place
                        && let Some(view) = view.upgrade()
                    {
                        go(&view, at, window, cx);
                    }
                });
            });
        }
        return;
    }
    let count = (windows.open.len() % STEPS) as f32;
    windows.open.push(One {
        place: place.clone(),
        routes: what.routes,
        kind,
        window: None,
    });
    if windows._closed.is_none() {
        let closed = cx.on_window_closed(|cx, id| {
            let windows = cx.global_mut::<Windows>();
            let gone = |one: &One| {
                let window = one.window.as_ref();
                window.is_some_and(|(window, ..)| window.window_id() == id)
            };
            windows.open.retain(|one| !gone(one));
            if windows.client.is_some_and(|own| own.window_id() == id) {
                close_all(cx);
            }
        });
        cx.global_mut::<Windows>()._closed = Some(closed);
    }

    let kept: Option<(f32, f32)> = Workspace::of(cx).store.choice(&kind.choice());
    let (width, height) = kept.unwrap_or(kind.size);
    let display = window.display(cx);
    // Under the menu bar of the system, and with an edge to take hold of.
    let most = display.as_ref().map(|display| {
        let room = display.bounds().size;
        size(room.width - px(40.), room.height - px(90.))
    });
    let large = size(px(width.max(kind.least.0)), px(height.max(kind.least.1)));
    let large = most.map_or(large, |most| large.min(&most));
    let mut bounds = Bounds::centered(display.as_ref().map(|display| display.id()), large, cx);
    bounds.origin += point(px(STEP * count), px(STEP * count));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(kind.least.0), px(kind.least.1))),
        display_id: display.map(|display| display.id()),
        show: seen,
        focus: seen,
        titlebar: Some(TitlebarOptions {
            // In the middle of the bar, which is higher than the components'.
            traffic_light_position: Some(point(px(20.), px(21.))),
            ..TitleBar::title_bar_options()
        }),
        ..window_options()
    };
    let opened = cx.open_window(options, move |window, cx| {
        let page: Rc<dyn Opened> = Rc::from(page(window, cx));
        let now = cx.new(|_| Now {
            at: Some(at.clone()),
            ..Now::default()
        });
        let view = cx.new(|cx| Apart::new(what, page.clone(), now.clone(), window, cx));
        let own = (window.window_handle(), view.downgrade(), now);
        let mut all = cx.global_mut::<Windows>().open.iter_mut();
        if let Some(one) = all.find(|one| one.place == place) {
            one.window = Some(own);
        }
        if kind.beside && beside::all(cx).iter().any(|one| one.id == summon::PANEL) {
            let capsule = summon::capsule(window, cx);
            view.update(cx, |view, _| view.capsule = capsule);
        }
        page.go(&at, window, cx);
        page.shown(true, window, cx);
        let this = view.downgrade();
        on_close(window, cx, move |window, cx| {
            let this = this.upgrade();
            this.is_none_or(|this| this.update(cx, |this, cx| this.may_close(window, cx)))
        });
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| {
        // Where no window can be opened, the place can be asked for again.
        let Ok(window) = opened.await else {
            return cx.update(|cx| {
                let windows = cx.global_mut::<Windows>();
                windows.open.retain(|one| one.window.is_some());
            });
        };
        if cfg!(target_os = "linux") && seen {
            cx.background_executor().timer(SETTLES).await;
            let _ = window.update(cx, |_, window, _| {
                if !window.is_window_active() {
                    window.activate_window();
                }
            });
        }
    })
    .detach();
}

/// The one that this window is.
fn one_of<'a>(window: &Window, cx: &'a App) -> Option<&'a One> {
    let own = window.window_handle();
    let mut open = cx.try_global::<Windows>()?.open.iter();
    open.find(|one| matches!(&one.window, Some((window, ..)) if *window == own))
}

/// Whether this is a window of its own, and not the client's.
pub fn is_apart(window: &Window, cx: &App) -> bool {
    one_of(window, cx).is_some()
}

/// The page and current route of this window, including a conversation or letter
/// that has no room for a panel beside it.
pub fn current_page(window: &Window, cx: &App) -> Option<(Route, Rc<dyn Opened>)> {
    let (_, view, now) = one_of(window, cx)?.window.as_ref()?;
    let page = view.upgrade()?.read(cx).page.clone();
    Some((now.read(cx).at.clone()?, page))
}

/// Goes to a place in the window that asks for it, where that window is there for the place. Says whether it did.
pub(crate) fn takes(route: &Route, window: &mut Window, cx: &mut App) -> bool {
    let Some(one) = one_of(window, cx).filter(|one| one.takes(route)) else {
        return false;
    };
    // What stands alone is no part of the app that this window shows.
    if alone_at(route, cx).is_some_and(|(_, place)| place.path != one.place.path) {
        return false;
    }
    let view = one.window.as_ref().and_then(|(_, view, _)| view.upgrade());
    let Some(view) = view else { return false };
    let route = route.clone();
    // An app may open a place from inside its own update.
    window.defer(cx, move |window, cx| go(&view, route, window, cx));
    true
}
fn go(view: &Entity<Apart>, route: Route, window: &mut Window, cx: &mut App) {
    let Apart { page, now, .. } = view.read(cx);
    let (page, now) = (page.clone(), now.clone());
    page.go(&route, window, cx);
    now.update(cx, |now, cx| {
        now.at = Some(route);
        cx.notify();
    });
}

/// Where the person is in this window, where it is one of these with room for a panel beside its page.
pub(crate) fn now(window: &Window, cx: &App) -> Option<Entity<Now>> {
    let one = one_of(window, cx).filter(|one| one.kind.beside)?;
    Some(one.window.as_ref()?.2.clone())
}
/// Brings the client's own window to the front, where something is to be shown there for another one.
pub(crate) fn turn_to_client(from: &Window, cx: &mut App) {
    let own = from.window_handle();
    let seen = cx.default_global::<Windows>().is_seen();
    let Some(client) = client(cx).filter(|client| *client != own && seen) else {
        return;
    };
    cx.defer(move |cx| {
        let _ = client.update(cx, |_, window, _| window.activate_window());
    });
}

/// Closes these windows, before the workspace ends that they show.
pub(crate) fn close_all(cx: &mut App) {
    if !cx.has_global::<Windows>() {
        return;
    }
    let windows = std::mem::take(&mut cx.global_mut::<Windows>().open);
    for (window, ..) in windows.into_iter().filter_map(|one| one.window) {
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }
}

struct Apart {
    what: What,
    page: Rc<dyn Opened>,
    title: SharedString,
    focus: FocusHandle,
    now: Entity<Now>,
    /// The panels that were opened beside the page, by their ids.
    panels: HashMap<&'static str, Box<dyn Opened>>,
    beside: Option<&'static str>,
    /// Where one talks to one's agent, in a window with room for it.
    capsule: Option<AnyView>,
    _heard: [Subscription; 2],
}

impl Apart {
    fn new(
        what: What,
        page: Rc<dyn Opened>,
        now: Entity<Now>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let turned = cx.observe_in(&now, window, |this, now, window, cx| {
            let open = now.read(cx).beside;
            this.put_beside(open, window, cx);
        });
        let asked = cx.subscribe_in(&now, window, |this, now, asked: &Asked, window, cx| {
            let open = now.read(cx).beside;
            this.put_beside(open, window, cx);
            if let Some(panel) = open.and_then(|id| this.panels.get(id)) {
                panel.go(&asked.0, window, cx);
            }
        });
        // The window's keys are heard from the start on, also before its page takes the keyboard.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            what,
            page,
            title: SharedString::default(),
            focus,
            now,
            panels: HashMap::new(),
            beside: None,
            capsule: None,
            _heard: [turned, asked],
        }
    }

    /// Opens a panel beside the page, or closes the one that stands there.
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
        }
        let brought = beside::all(cx).into_iter().find(|one| Some(one.id) == open);
        if let Some(Beside { id, page, .. }) = brought {
            let new = !self.panels.contains_key(id);
            let panel = self.panels.entry(id).or_insert_with(|| page(window, cx));
            if new {
                panel.go(&Route::of([id]), window, cx);
            }
            panel.shown(true, window, cx);
        }
        cx.notify();
    }

    /// Whether the window may close now. Where the page has something to save first, it closes once that is done.
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !window.is_fullscreen() && !window.is_maximized() {
            let large = window.bounds().size;
            let large = (f32::from(large.width), f32::from(large.height));
            let store = &Workspace::of(cx).store;
            store.choose(&self.what.kind.choice(), &Some(large));
        }
        let Some(leaves) = self.page.leave(window, cx) else {
            return true;
        };
        cx.spawn_in(window, async move |_, cx| {
            if leaves.await {
                let _ = cx.update(|window, _| window.remove_window());
            }
        })
        .detach();
        false
    }

    fn bar(
        &self,
        title: SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (Option<crate::shortcuts::Heading>, AnyElement) {
        // Over an app stands the same bar as in the client's window, in the palette's color.
        let app = !self.what.routes.is_empty();
        let paint = cx.paint();
        let marks = marks(app, window, cx);
        let mut first = None;
        let bar = bar(cx)
            .when(!cfg!(target_os = "macos"), |bar| {
                let ink = if app {
                    paint.on_chrome
                } else {
                    paint.on_surface
                };
                // Leave room for the title, the panel buttons and the window controls.
                let room = inner(window).size.width - px(360. + 32. * marks.len() as f32);
                let (_, heading, menus) = crate::shortcuts::menu_bar(room, ink, window, cx);
                first = Some(heading);
                bar.menus(menus)
            })
            .when(app, |bar| {
                bar.bg(paint.chrome)
                    .border_color(paint.chrome)
                    .text_color(paint.on_chrome)
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(crate::MEDIUM)
                    .child(crate::cut::cut(title)),
            )
            .child(
                row()
                    .pe(px(8.))
                    .gap(px(4.))
                    .relative()
                    .occlude()
                    .children(marks),
            )
            .into_any_element();
        (first, bar)
    }

    fn panel(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let view = self.panels.get(self.beside?)?.view();
        let width = beside::fitting(beside::kept(cx), inner(window).size.width);
        let panel = div()
            .along()
            .flex_none()
            .w(width)
            .h_full()
            .border_s_1()
            .border_color(cx.paint().outline_variant);
        Some(panel.child(view).into_any_element())
    }
}

/// What a press in a list has just opened. The second press of a double click takes it into a window of its own, and
/// the place where it stood closes. By then the list may stand elsewhere, so the app hears of it wherever it lands.
pub struct Pressed<T> {
    what: T,
    at: Instant,
}
impl<T> Pressed<T> {
    pub fn now(what: T) -> Self {
        let at = Instant::now();
        Self { what, at }
    }
    /// What the second press is of, where this one is it.
    pub fn again(pressed: &mut Option<Self>, press: &MouseDownEvent) -> Option<T> {
        let is_second = press.button == MouseButton::Left && press.click_count == 2;
        let first = pressed.take_if(|_| is_second)?;
        (first.at.elapsed() < Duration::from_secs(1)).then_some(first.what)
    }
}

/// The bar of a window of its own, which moves it: see [`window_bar`].
pub fn bar(cx: &App) -> WindowBar {
    let paint = cx.paint();
    window_bar(HEAD, paint.surface, paint.on_surface).border_color(paint.outline_variant)
}

/// The button that closes a place which stands alone in the client's window, at the end of its head or of the client's
/// bar. `chrome` says that it stands in the color of that bar.
pub fn leave(chrome: bool, window: &Window, cx: &App) -> Option<AnyElement> {
    if is_apart(window, cx) {
        return None;
    }
    let label = cx.text("ui.window.leave");
    let leave = if chrome {
        bar_button("leave-place", "close", label, cx)
    } else {
        icon_button("leave-place", "close", label)
    };
    let leave = leave.on_click(|_, _, cx| Workspace::now(cx).update(cx, |_, cx| cx.emit(Leaves)));
    Some(leave.named("leave-place").into_any_element())
}

/// Closes the place that stands alone in this window, once what it showed is there no more: at the right of its app the
/// place is closed, and otherwise its window.
pub fn closes(window: &mut Window, cx: &mut App) {
    if is_apart(window, cx) {
        return window.remove_window();
    }
    Workspace::now(cx).update(cx, |_, cx| cx.emit(Leaves));
}

/// The buttons of what can stand beside the page of this window, such as the agents' star, for its bar. `chrome` says
/// that the bar has the palette's color.
pub fn marks(chrome: bool, window: &Window, cx: &App) -> Vec<AnyElement> {
    let (Some(one), Some(now)) = (one_of(window, cx), now(window, cx)) else {
        return vec![];
    };
    let (place, paint) = (&one.place, cx.paint());
    let (open, here) = (now.read(cx).beside, now.read(cx));
    let all = beside::all(cx).into_iter();
    let all = all.filter(|one| !here.has_in_it(one));
    all.filter(|one| place.part(0) != Some(one.id) && !(one.whole)(place))
        .map(|one| {
            let now = now.clone();
            let name = (one.name)(cx);
            // The star can be held too, as in the client's bar.
            let is_star = one.id == summon::PANEL;
            let hint = summon::shown(cx).hint.filter(|_| is_star);
            let says = hint.map_or(name.clone(), |hint| format!("{name} · {hint}").into());
            let mark = if is_star {
                summon::star(20., cx)
            } else {
                pieces::app_mark(one.id, 20., cx)
            };
            let button = if chrome {
                bar_mark(one.id, mark, says, cx)
            } else {
                icon_mark(one.id, mark, says)
            };
            let button = button.accessibility_label(name);
            let ground = if chrome {
                paint.on_chrome.opacity(0.2)
            } else {
                paint.state_hover
            };
            div()
                .relative()
                .rounded(px(6.))
                .when(open == Some(one.id), |place| place.bg(ground))
                .child(button.on_click(move |_, _, cx| {
                    if is_star && Summon::was_held(cx) {
                        return;
                    }
                    now.update(cx, |now, cx| {
                        now.beside = (now.beside != Some(one.id)).then_some(one.id);
                        cx.notify();
                    });
                }))
                .children(is_star.then(|| summon::frame(6., cx)).flatten())
                .children(is_star.then(|| summon::holds(cx)))
                .named(format!("beside {}", one.id))
                .into_any_element()
        })
        .collect()
}

impl Render for Apart {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let title = self.page.title(cx);
        let title = title.unwrap_or_else(|| self.what.name.clone());
        if title != self.title {
            window.set_window_title(&title);
            self.title = title.clone();
        }
        let (first, bar) = match self.page.bar(window, cx) {
            Some(bar) => (None, bar),
            None => self.bar(title, window, cx),
        };
        summon::hears(column(), cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(crate::shortcuts::window_keys(first))
            .children(crate::shortcuts::layer(window, cx))
            .size_full()
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .font_family(cx.theme().font_family.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            .child(bar)
            .children(crate::stopped::banner(cx))
            .child(
                div()
                    .along()
                    .flex_1()
                    .min_h_0()
                    .child(div().flex_1().min_w_0().h_full().child(self.page.view()))
                    .children(self.panel(window, cx)),
            )
            .children(self.capsule.clone())
            .child(crate::who::layer(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::awake_with;

    #[test]
    fn the_memory_says_how_many_pages_stay() {
        let with = |gigabytes: u64| awake_with(gigabytes << 30);
        assert_eq!([4, 8, 12, 16, 64].map(with), [2, 2, 3, 4, 4]);
    }
}
