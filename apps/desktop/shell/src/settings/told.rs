//! What this computer does with what the person is told: whether its system lets the client show notices, and what they
//! show. It stands over the settings of the notices, which their app draws, and by itself where that app is not there.

use crate::{
    announce::{CHOICE, NUMBER, System, WORDS},
    computer::line,
};
use gpui::{AnyElement, Context, Render, Window, div, prelude::*};
use ows_computer::notify::Allowed;
use ows_ui::{
    Named, Page, Route, Words, Workspace,
    parts::{Worded, small_button, switch},
    pieces,
};

/// The part the app of the notices asks for by this name.
pub const NAME: &str = "system";

pub struct Told;
impl Told {
    pub fn new(cx: &mut Context<Self>) -> Self {
        if let Some(system) = System::of(cx) {
            cx.observe(&system, |_, _, cx| cx.notify()).detach();
        }
        Self
    }

    fn system_lines(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let system = System::of(cx);
        let there = system
            .as_ref()
            .filter(|system| system.read(cx).is_there())
            .cloned();
        let allowed = there.as_ref().and_then(|system| system.read(cx).allowed());
        let lead = match (&there, allowed) {
            (None, _) if system.is_some() => "shell.notices.system.none",
            (_, Some(Allowed::Unasked)) => "shell.notices.system.unasked",
            (_, Some(Allowed::No)) => "shell.notices.system.off",
            _ => "shell.notices.system.lead",
        };
        let choice =
            |id: &'static str, text: &str, lead: &str, name: &str, cx: &mut Context<Self>| {
                let store = Workspace::of(cx).store.clone();
                let label = cx.text(text);
                let switch = switch(name.to_owned(), cx)
                    .checked(store.choice(id).unwrap_or(true))
                    .accessibility_label(label.clone())
                    .on_click(cx.listener(move |_, on: &bool, _, cx| {
                        store.choose(id, on);
                        // What tells the person hears it from there.
                        if let Some(system) = System::of(cx) {
                            system.update(cx, |_, cx| cx.notify());
                        }
                        cx.notify();
                    }));
                let lead = Some(cx.text(lead));
                line(label, lead, switch, format!("switch {name}"), cx).into_any_element()
            };
        // Until the system lets the client there is nothing to turn off: a button leads to where it does.
        let first = match (there, allowed) {
            (Some(system), Some(state @ (Allowed::Unasked | Allowed::No))) => {
                let asks = state == Allowed::Unasked;
                let words = if asks {
                    "shell.notices.allow"
                } else {
                    "shell.notices.settings"
                };
                let button = (asks || system.read(cx).has_settings()).then(|| {
                    small_button("notices-allow")
                        .worded(cx.text(words))
                        .on_click(move |_, _, cx| {
                            system.update(cx, |system, cx| {
                                if asks {
                                    system.ask(cx);
                                } else {
                                    system.open_settings(cx);
                                }
                            });
                        })
                        .named("notices allow")
                });
                let label = cx.text("shell.notices.system");
                let control = div().children(button);
                line(label, Some(cx.text(lead)), control, "switch system", cx).into_any_element()
            }
            _ => choice(CHOICE, "shell.notices.system", lead, "system", cx),
        };
        vec![
            first,
            choice(
                WORDS,
                "shell.notices.words",
                "shell.notices.words.lead",
                "words",
                cx,
            ),
            choice(
                NUMBER,
                "shell.notices.number",
                "shell.notices.number.lead",
                "number",
                cx,
            ),
        ]
    }
}
impl Page for Told {
    fn go(&mut self, _: &Route, _: &mut Window, _: &mut Context<Self>) {}
}
impl Render for Told {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.system_lines(cx);
        pieces::group(Some(cx.text("shell.notices.here")), lines, cx)
    }
}
