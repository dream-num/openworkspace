//! The list behind the bell, which the app of the notices draws, and how much of it is unread. Who is told of what is new,
//! and where, is `announce.rs`.

use crate::announce::Announcer;
use gpui::{
    AnyWindowHandle, Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*,
};
use ows_api::notifications::{NotificationCount, NotificationCountInput};
use ows_ui::{Calls, Named, News, Workspace, inside, workspace::Opened};
use std::rc::Rc;

pub struct Notices {
    pub unread: usize,
    /// What opens under the bell.
    list: Option<Rc<dyn Opened>>,
    window: AnyWindowHandle,
    announcer: Entity<Announcer>,
    _heard: Subscription,
}

impl Notices {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = Workspace::hub(cx);
        let _heard = cx.subscribe(&hub, |this, _, news: &News, cx| match news {
            News::Reread => this.count(cx),
            // What is put aside, brought back or decided is no longer unread, or is again.
            News::Event(event)
                if event.kind.starts_with("notifications.notification.")
                    || event.kind == "notifications.attention.updated" =>
            {
                this.count(cx)
            }
            _ => {}
        });
        let there = Workspace::of(cx).has("notifications");
        let list = inside::page("shell", "bell").filter(|_| there);
        let list = list.map(|page| Rc::from(page(window, cx)));
        let mut this = Self {
            unread: 0,
            list,
            window: window.window_handle(),
            announcer: cx.new(|cx| Announcer::new(window, cx)),
            _heard,
        };
        this.count(cx);
        this
    }

    /// The bell was pressed.
    pub fn read(&mut self, cx: &mut Context<Self>) {
        self.count(cx);
        let (list, window) = (self.list.clone(), self.window);
        cx.defer(move |cx| {
            let Some(list) = list else { return };
            let _ = window.update(cx, |_, window, cx| list.shown(true, window, cx));
        });
    }
    fn count(&mut self, cx: &mut Context<Self>) {
        cx.read::<NotificationCount>("", NotificationCountInput::default(), |this, count, cx| {
            if let Ok(count) = count {
                this.unread = count.unread as usize;
                let unread = this.unread;
                this.announcer
                    .update(cx, |announcer, cx| announcer.count(unread, cx));
            }
        });
    }
}

impl Render for Notices {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let list = self.list.as_ref().map(|list| list.view());
        div().relative().children(list).named("notices")
    }
}
