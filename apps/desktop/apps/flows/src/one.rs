//! A flow or a run that is open, at the right of the list it is of or in a window of its own.

use crate::{catalog::Catalog, editor::Editor, run::page::RunPage};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription,
    Task, Window, div, prelude::*,
};
use ows_ui::{Page, Route, Words, apart};

enum Shows {
    Flow(Entity<Editor>),
    Run(Entity<RunPage>),
}

pub struct One {
    id: String,
    shows: Option<Shows>,
    /// The person sees it.
    seen: bool,
    /// The person was elsewhere since it was read.
    left: bool,
    _heard: Option<Subscription>,
}
impl One {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            id: String::new(),
            shows: None,
            seen: false,
            left: false,
            _heard: None,
        }
    }
}

/// Which flow or run an address leads to, and whether it is a run. A flow is a file as well: its address there has no
/// more than its id.
pub fn leads_to(route: &Route) -> Option<(bool, &str)> {
    match (route.part(1)?, route.part(2)) {
        ("f", id) => Some((false, id?)),
        ("r", id) => Some((true, id?)),
        (id, _) => Some((false, id)),
    }
}

impl Page for One {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some((run, id)) = leads_to(route) else {
            return;
        };
        let known = self.shows.is_some() && self.id == id;
        if known {
            return;
        }
        self.id = id.to_owned();
        self.left = false;
        self.shows = Some(if run {
            let run = cx.new(|cx| RunPage::new(id, window, cx));
            self._heard = Some(cx.observe(&run, |_, _, cx| cx.notify()));
            Shows::Run(run)
        } else {
            let catalog = Catalog::shared(cx);
            let flow = cx.new(|cx| Editor::new(id, catalog, window, cx));
            self._heard = Some(cx.observe(&flow, |_, _, cx| cx.notify()));
            Shows::Flow(flow)
        });
        cx.notify();
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        let name = match self.shows.as_ref()? {
            Shows::Flow(flow) => flow.read(cx).called(),
            Shows::Run(run) => run.read(cx).called(cx),
        };
        Some(name.unwrap_or_else(|| cx.text("flows.nav.studio")))
    }
    fn shown(&mut self, shown: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.seen = shown;
        let returns = std::mem::replace(&mut self.left, !shown) && shown;
        // The workspace tells of a flow's file alone, not of one that was turned on or off, or whose data changed.
        if returns && let Some(Shows::Flow(flow)) = &self.shows {
            flow.update(cx, Editor::read_all);
        }
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let room = ows_ui::frame::inner(window).size.width;
        Some(match self.shows.as_ref()? {
            Shows::Flow(flow) => flow.update(cx, |flow, cx| flow.head(room, window, cx)),
            Shows::Run(run) => run.update(cx, |run, cx| run.head(room, window, cx)),
        })
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        let asks = self.seen || apart::is_apart(window, cx);
        match self.shows.as_ref()? {
            Shows::Flow(flow) => flow.update(cx, |flow, cx| flow.leave(asks, window, cx)),
            Shows::Run(..) => None,
        }
    }
}

impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shows.as_ref().map(|shows| match shows {
            Shows::Flow(flow) => flow.clone().into_any_element(),
            Shows::Run(run) => run.clone().into_any_element(),
        });
        div().size_full().children(shown)
    }
}
