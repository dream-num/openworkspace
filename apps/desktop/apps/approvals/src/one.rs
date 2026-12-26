//! A request that is open, at the right of the list it is in or in a window of its own.

use crate::{
    about::About,
    request::{RequestView, Said},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription,
    Task, Window, div, prelude::*,
};
use ows_ui::{
    Page, Route, Words, apart, open,
    parts::{toast, toast_with},
};

pub struct One {
    about: Entity<About>,
    id: String,
    request: Option<Entity<RequestView>>,
    /// The person sees it.
    seen: bool,
    _heard: Vec<Subscription>,
}
impl One {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            about: About::shared(cx),
            id: String::new(),
            request: None,
            seen: false,
            _heard: vec![],
        }
    }

    /// Says that a decision is made, with a way on to the next request that waits.
    fn offer_next(
        &mut self,
        id: &str,
        done: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(next) = self.about.read(cx).next_after(id) else {
            return toast(done, window, cx);
        };
        let route = Route::of(["approvals", &next]);
        toast_with(
            format!("{done} {}", cx.text("approvals.next.waits")),
            cx.text("approvals.action.next"),
            move |window, cx| open(route.clone(), window, cx),
            window,
            cx,
        );
    }
}

impl Page for One {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = route.part(1) else { return };
        if self.request.is_some() && self.id == id {
            return;
        }
        self.id = id.to_owned();
        let about = self.about.clone();
        let request = cx.new(|cx| RequestView::new(id.to_owned(), about, window, cx));
        self._heard = vec![
            cx.observe(&request, |_, _, cx| cx.notify()),
            cx.subscribe_in(&request, window, |this, _, said, window, cx| {
                if let Said::Decided(id, done) = said {
                    this.offer_next(id, done.clone(), window, cx);
                }
                this.about.update(cx, About::renew);
            }),
        ];
        self.request = Some(request);
        cx.notify();
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        let request = self.request.as_ref()?.read(cx);
        Some(
            request
                .called()
                .unwrap_or_else(|| cx.text("approvals.name")),
        )
    }
    fn shown(&mut self, shown: bool, _: &mut Window, _: &mut Context<Self>) {
        self.seen = shown;
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let room = ows_ui::frame::inner(window).size.width;
        let request = self.request.as_ref()?;
        Some(request.update(cx, |request, cx| request.head(room, window, cx)))
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        let asks = self.seen || apart::is_apart(window, cx);
        let request = self.request.as_ref()?;
        request.update(cx, |request, cx| request.leave(asks, window, cx))
    }
}

impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.request.clone())
    }
}
