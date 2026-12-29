//! What waits for the person, as a place of Studio at `#/flows/approvals`: the page's `ApprovalInbox` without an app.

use crate::{
    about::About,
    inbox::{Inbox, Opened},
};
use gpui::{AppContext, Context, Entity, IntoElement, Render, Subscription, Window};
use ows_ui::{Page, Route, open};

pub struct Waiting {
    inbox: Entity<Inbox>,
    _heard: Subscription,
}
impl Waiting {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let about = About::shared(cx);
        let inbox = cx.new(|cx| Inbox::inside(about, window, cx));
        let heard = cx.subscribe_in(&inbox, window, |_, _, Opened(id), window, cx| {
            open(Route::of(["approvals", id]), window, cx);
        });
        Self {
            inbox,
            _heard: heard,
        }
    }
}
impl Page for Waiting {
    /// An address of one request leads to it.
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = route.part(0) {
            open(Route::of(["approvals", id]), window, cx);
        }
    }
}
impl Render for Waiting {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.inbox.clone()
    }
}
