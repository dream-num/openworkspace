//! A project that is open, at the right of the projects or in a window of its own.

use gpui::{
    AnyElement, App, AppContext, BorrowAppContext, Context, Entity, Global, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*,
};
use ows_ui::{Page, Route, apart, open};

use crate::{bits::place, dashboard::Dashboard};

/// The project whose schedule or graph has the whole of the client's window: the projects give way to it.
#[derive(Default)]
struct Wide(Option<String>);
impl Global for Wide {}

/// Whether the project that is open at this place has the whole window.
pub fn is_wide(place: &Route, cx: &App) -> bool {
    let wide = cx.try_global::<Wide>().and_then(|wide| wide.0.as_deref());
    wide.is_some() && wide == place.part(2)
}

pub struct One {
    page: Option<Entity<Dashboard>>,
    /// Its schedule or its graph has the whole window.
    wide: bool,
    _heard: Option<Subscription>,
}
impl One {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            page: None,
            wide: false,
            _heard: None,
        }
    }
    fn heard(&mut self, page: Entity<Dashboard>, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let wide = page.read(cx).wide(cx);
        if std::mem::replace(&mut self.wide, wide) == wide || apart::is_apart(window, cx) {
            return;
        }
        self.tell(wide, window, cx);
        if !wide {
            // The projects come back to the left of it.
            let page = page.read(cx);
            open(place(&page.id(cx), page.section), window, cx);
        }
    }
    /// The projects hear of it as the client draws its window again.
    fn tell(&self, wide: bool, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.page.as_ref().map(|page| page.read(cx).id(cx));
        cx.default_global::<Wide>();
        cx.update_global(|all: &mut Wide, _| all.0 = id.filter(|_| wide));
        window.refresh();
    }
}

impl Page for One {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = route.part(2) else { return };
        let known = self.page.clone();
        let page = known
            .filter(|page| page.read(cx).id(cx) == id)
            .unwrap_or_else(|| {
                let page = cx.new(|cx| Dashboard::new(id.to_owned(), window, cx));
                self._heard = Some(cx.observe_in(&page, window, Self::heard));
                self.page = Some(page.clone());
                page
            });
        page.update(cx, |page, cx| page.go(route, window, cx));
        cx.notify();
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        let page = self.page.as_ref()?;
        Some(page.read(cx).called(cx))
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.wide && !apart::is_apart(window, cx) {
            self.tell(shown, window, cx);
        }
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let room = ows_ui::frame::inner(window).size.width;
        let page = self.page.clone()?;
        Some(page.update(cx, |page, cx| {
            page.room = room;
            page.head(window, cx)
        }))
    }
}
impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.page.clone())
    }
}
