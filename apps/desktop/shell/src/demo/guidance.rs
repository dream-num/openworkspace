//! Only the visit owns the wording and the way back to the address field.
use super::{Finish, Shell};
use futures_util::StreamExt;
use gpui::{App, Context, SharedString, Task, WeakEntity, Window, div, prelude::*, px};
use ows_ui::{
    Named, Sides,
    parts::{Ask, column, quiet},
    workspace::Online,
};
use serde::Deserialize;
use std::rc::{Rc, Weak};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Guidance {
    pub(super) title: SharedString,
    call: SharedString,
    mail: SharedString,
    assistant: SharedString,
    upload: SharedString,
    browser: SharedString,
    leave: SharedString,
    stay: SharedString,
    connect: SharedString,
}

impl Guidance {
    pub(super) fn listen(self, window: &Window, cx: &mut Context<Shell>) -> Task<()> {
        let mut requests = Online::requests(cx);
        cx.spawn_in(window, async move |shell, cx| {
            // The dialog owns its text until closed by any means, including Escape.
            let mut showing = Weak::new();
            while let Some(action) = requests.next().await {
                if showing.upgrade().is_some() {
                    continue;
                }
                let lead = match action {
                    Online::Call => &self.call,
                    Online::SendMail => &self.mail,
                    Online::AskAssistant => &self.assistant,
                    Online::Upload => &self.upload,
                    Online::Browser => &self.browser,
                };
                let lead = Rc::new(lead.clone());
                showing = Rc::downgrade(&lead);
                let _ = cx.update(|window, cx| self.show(lead, shell.clone(), window, cx));
            }
        })
    }

    fn show(
        &self,
        lead: Rc<SharedString>,
        shell: WeakEntity<Shell>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let leave = self.leave.clone();
        let mut ask = Ask::new(self.title.clone(), self.connect.clone())
            .keeps(self.stay.clone())
            .width(520.);
        // A repeated Enter from the composer must never discard a visit.
        ask.careful = true;
        ask.open(
            move |_, cx| {
                column()
                    .gap(px(12.))
                    .child(div().says((*lead).clone()))
                    .child(quiet(leave.clone(), cx))
                    .debug_selector(|| "connection-required".into())
                    .named("connection-required")
                    .into_any_element()
            },
            move |window, cx| {
                let shell = shell.clone();
                window.defer(cx, move |_, cx| {
                    let _ = shell.update(cx, |_, cx| cx.emit(Finish::Exit));
                });
                true
            },
            window,
            cx,
        );
    }
}
