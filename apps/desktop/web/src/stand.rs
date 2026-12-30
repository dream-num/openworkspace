//! A place of the workspace's page that stands alone, such as a site as its visitors see it: at the right of its app's
//! list in the client's window, or in a window of its own. The client draws its head. A page that has a head of its own
//! keeps it, and what the client adds is then in the client's bar.
//!
//! An app says what its places are with [`Stands`] and brings them with `apart::alone`, where `page!(Stand<…>)` is
//! their page.

use crate::{
    Happened, Part, WebPage,
    loose::{self, Ahead},
};
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, Context, Entity, FocusHandle, Focusable,
    Global, InteractiveElement, IntoElement, ParentElement, Pixels, Render, SharedString, Styled,
    Subscription, Task, WeakEntity, Window, div, ease_in_out, px,
};
use ows_ui::{
    Named, Page, Paints, Route, Sides, Words, apart,
    parts::{bar_button, column, measured, row, waiting_rows},
    place::{self, Head},
    workspace::open_in_browser,
};
use std::{marker::PhantomData, time::Duration};

/// What an app's places of this kind are.
pub trait Stands: 'static {
    /// The app they belong to, whose mark stands before their names.
    const APP: &'static str;

    /// How many parts of an address name one.
    fn parts(_route: &Route) -> usize {
        2
    }
    /// What the page is asked to leave out and to tell.
    fn part() -> Part;
    /// The page that is made ahead for the next one, where they open often enough for that.
    fn ahead() -> Option<Ahead> {
        None
    }
    /// Whose frames the page may show, where it shows any.
    fn frames(_route: &Route, _cx: &mut App) -> Option<Task<Vec<String>>> {
        None
    }
    /// How long the page may keep to itself that something was typed.
    fn holds() -> Option<Duration> {
        None
    }
    /// What it is called until the page says it.
    fn called(route: &Route, cx: &App) -> SharedString;
    /// What can be done with it in its head.
    fn acts(_route: &Route, _cx: &App) -> Vec<AnyElement> {
        vec![]
    }
    /// What stands in its place until it is there.
    fn outline(_cx: &App) -> AnyElement {
        waiting_rows(6).into_any_element()
    }
}

/// How long the outline takes to give way.
const FADES: Duration = Duration::from_millis(180);
/// How long the page that was just drawn is left alone before the next one is made.
const DRAWN: Duration = Duration::from_millis(800);

pub struct Stand<K: Stands> {
    /// Nowhere at first.
    route: Route,
    page: Option<Entity<WebPage>>,
    cover: Cover,
    seen: bool,
    wide: Pixels,
    focus: FocusHandle,
    heard: Vec<Subscription>,
    /// While it is asked whose frames there will be.
    _asks: Option<Task<()>>,
    _goes: Subscription,
    _kind: PhantomData<K>,
}

/// The outline over the page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cover {
    Stands,
    Fades,
    Gone,
}

/// Those that are open, in any window: the one that opens a place takes the page of the one that closes it.
struct Open<K: Stands>(Vec<WeakEntity<Stand<K>>>);
impl<K: Stands> Global for Open<K> {}
impl<K: Stands> Default for Open<K> {
    fn default() -> Self {
        Self(vec![])
    }
}

/// Has a page ready for the first one, some time from now, where the computer has the memory for one that may never be
/// needed.
pub(crate) fn make_ready<K: Stands>(after: Duration, window: &mut Window, cx: &mut App) {
    if let Some(ahead) = K::ahead().filter(|_| apart::awake() > 2) {
        loose::make_ahead(ahead, after, window, cx);
    }
}

impl<K: Stands> Stand<K> {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let own = cx.weak_entity();
        let open = &mut cx.default_global::<Open<K>>().0;
        open.retain(|one| one.upgrade().is_some());
        open.push(own);
        Self {
            route: Route::default(),
            page: None,
            cover: Cover::Stands,
            seen: false,
            wide: Pixels::ZERO,
            focus: cx.focus_handle(),
            heard: vec![],
            _asks: None,
            _goes: cx.on_release(|this, cx| {
                if let Some(page) = this.page.take() {
                    loose::leave(&this.place(), page, cx);
                }
            }),
            _kind: PhantomData,
        }
    }

    /// Has a page ready for the next one of them, for an app that shows a list of them.
    pub fn make_ready(window: &mut Window, cx: &mut App) {
        make_ready::<K>(DRAWN, window, cx);
    }

    fn place(&self) -> String {
        let parts = self.route.path.iter().take(K::parts(&self.route));
        parts.map(String::as_str).collect::<Vec<_>>().join("/")
    }

    /// The page it has in another window, or had until a moment ago: it goes on in this one with all that was done in
    /// it.
    fn own_page(&self, cx: &mut Context<Self>) -> Option<Entity<WebPage>> {
        let (own, place) = (cx.entity_id(), self.place());
        let open = cx.global::<Open<K>>().0.iter();
        let mut others = open
            .filter(|one| one.entity_id() != own)
            .filter_map(WeakEntity::upgrade);
        let other = others.find(|one| one.read(cx).place() == place);
        let page = other.and_then(|one| {
            let can = one.read(cx).page.as_ref()?.read(cx).can_turn();
            can.then(|| {
                one.update(cx, |one, _| {
                    one.heard.clear();
                    one.cover = Cover::Stands;
                    one.page.take()
                })
            })?
        });
        page.or_else(|| loose::left_by(&place, cx))
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (place, route) = (self.place(), self.route.clone());
        if let Some(page) = self.own_page(cx) {
            page.update(cx, |page, cx| {
                page.moves_to(window, cx);
                page.go(route, window, cx);
            });
            return self.take(page, window, cx);
        }
        let ahead = K::ahead().and_then(|ahead| loose::made_ahead(ahead.kind, cx));
        if let Some(page) = ahead {
            page.update(cx, |page, cx| {
                page.moves_to(window, cx);
                page.turn(&place, route, cx);
            });
            return self.take(page, window, cx);
        }
        let Some(frames) = K::frames(&route, cx) else {
            return self.load(vec![], window, cx);
        };
        self._asks = Some(cx.spawn_in(window, async move |this, cx| {
            let frames = frames.await;
            let _ = this.update_in(cx, |this, window, cx| this.load(frames, window, cx));
        }));
        cx.notify();
    }
    fn load(&mut self, frames: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let (place, route) = (self.place(), self.route.clone());
        let part = K::part();
        let page = cx.new(|cx| WebPage::framing(&[&place], route, frames, part, window, cx));
        self.take(page, window, cx);
    }

    fn take(&mut self, page: Entity<WebPage>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(holds) = K::holds() {
            page.update(cx, |page, _| page.holds_for(holds));
        }
        let told = cx.subscribe_in(&page, window, |this, _, happened, window, cx| {
            match happened {
                Happened::Moved(route) => this.route = route.clone(),
                // The next one will not wait for what these are made of.
                Happened::Drawn => Self::make_ready(window, cx),
                Happened::Titled(_)
                | Happened::Sent(_)
                | Happened::Framed
                | Happened::Rename
                | Happened::PreviewStarted
                | Happened::PreviewOffline => {}
            }
            cx.notify();
        });
        self.heard = vec![told, cx.observe(&page, Self::uncover)];
        if self.seen {
            page.update(cx, |page, cx| page.take_keyboard(window, cx));
        }
        self.cover = match page.read(cx).is_drawn() {
            true => Cover::Gone,
            false => Cover::Stands,
        };
        self.page = Some(page);
        cx.notify();
    }

    /// The outline gives way once the page has drawn, or says what is wrong, and stands again while it loads anew.
    fn uncover(&mut self, page: Entity<WebPage>, cx: &mut Context<Self>) {
        if !page.read(cx).is_drawn() {
            self.cover = Cover::Stands;
        } else if self.cover == Cover::Stands {
            self.cover = Cover::Fades;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FADES).await;
                let _ = this.update(cx, |this, cx| {
                    if this.cover == Cover::Fades {
                        this.cover = Cover::Gone;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn called(&self, cx: &App) -> SharedString {
        K::called(&self.route, cx)
    }
    /// Whether the page draws the head itself.
    fn heads_itself(&self, cx: &App) -> bool {
        let page = self.page.as_ref().map(|page| page.read(cx));
        page.is_some_and(|page| page.heads() == Some(true))
    }

    fn head(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.heads_itself(cx) {
            let end = row()
                .occlude()
                .flex_none()
                .pe(px(8.))
                .gap(px(4.))
                .children(apart::marks(false, window, cx))
                .child(place::browser(self.route.clone(), cx));
            let surface = cx.paint().surface;
            let bar = apart::bar(cx).border_color(surface).child(div().flex_1());
            return bar.child(end).into_any_element();
        }
        let mut head = Head::of(K::APP, self.called(cx));
        head.actions = K::acts(&self.route, cx);
        head.route = Some(self.route.clone());
        head.draw(self.wide, window, cx)
    }
}

impl<K: Stands> Page for Stand<K> {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        self.route = route.clone();
        match self.page.clone() {
            Some(page) => page.update(cx, |page, cx| page.go(route.clone(), window, cx)),
            None => self.open(window, cx),
        }
        cx.notify();
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.seen = shown;
        if !shown {
            return;
        }
        match self.page.clone() {
            Some(page) => page.update(cx, |page, cx| page.take_keyboard(window, cx)),
            // Another window had its page meanwhile.
            None if self._asks.is_none() && !self.route.path.is_empty() => self.open(window, cx),
            None => self.focus.focus(window, cx),
        }
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        Some(self.called(cx))
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.wide = ows_ui::frame::inner(window).size.width;
        Some(self.head(window, cx))
    }
    fn aside(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let at = self.route.clone();
        let browser = bar_button("browser", "open_in_new", cx.text("web.browser"), cx)
            .on_click(move |_, _, cx| open_in_browser(&at, cx))
            .named("browser");
        self.heads_itself(cx).then(|| {
            row()
                .gap(px(4.))
                .child(browser)
                .children(apart::leave(true, window, cx))
                .into_any_element()
        })
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        let page = self.page.clone()?;
        Some(page.update(cx, |page, cx| page.leave(window, cx)))
    }
}

impl<K: Stands> Focusable for Stand<K> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<K: Stands> Render for Stand<K> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let heads = !apart::is_apart(window, cx) && !self.heads_itself(cx);
        let head = heads.then(|| self.head(window, cx));
        let surface = cx.paint().surface;
        let cover = (self.cover != Cover::Gone).then(|| {
            let cover = div().absolute().inset_0().bg(surface).child(K::outline(cx));
            if self.cover == Cover::Stands {
                return cover.occlude().named("outline").into_any_element();
            }
            let gives_way = Animation::new(FADES).with_easing(ease_in_out);
            cover
                .with_animation("outline-fades", gives_way, |cover, at| {
                    cover.opacity(1. - at)
                })
                .into_any_element()
        });
        let wide = |this: &mut Self, place: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.wide, place.width) != place.width {
                cx.notify();
            }
        };
        column()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(surface)
            .child(measured(wide, cx))
            .children(head)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .children(self.page.clone())
                    .children(cover)
                    .named("page"),
            )
    }
}
