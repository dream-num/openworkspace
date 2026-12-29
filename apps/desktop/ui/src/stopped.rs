//! The emergency stop: while an administrator holds every agent of the organization, each window says so over whatever
//! is open in it. The page's is `EmergencyStopBanner.tsx` of `platform/client-core`. An event tells that it was pulled or
//! lifted; it is read again too when the person comes back to the window, for a line that cannot stay open.

use crate::{
    Calls, Named, Paints, Route, Words, Workspace,
    flow::Rich,
    look::over,
    parts::{Pressed, row, symbol},
    sides::Sides,
    workspace::open_in_browser,
};
use gpui::{
    App, Context, Entity, EntityId, Global, HighlightStyle, Role, SharedString, Subscription, div,
    prelude::*, px,
};
use serde::Deserialize;

/// What everyone in the organization may read. The capability of the same name is the administrators'.
const ROUTE: &str = "/workspace-api/emergency-stop";

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct State {
    active: bool,
    reason: Option<String>,
}

pub struct Stopped {
    state: State,
    /// Whether the person can do something about it in Admin.
    manages: bool,
    _followed: Subscription,
}
/// The one of the workspace that is open.
struct Kept(EntityId, Entity<Stopped>);
impl Global for Kept {}

impl Stopped {
    /// Begins to follow it, once for each workspace that is opened.
    pub fn begin(manages: bool, cx: &mut App) -> Entity<Self> {
        let stopped = cx.new(|cx| {
            let _followed = cx.follow(&["admin.emergencystop."], Self::read);
            let mut this = Self {
                state: State::default(),
                manages,
                _followed,
            };
            this.read(cx);
            this
        });
        let hub = Workspace::hub(cx).entity_id();
        cx.set_global(Kept(hub, stopped.clone()));
        stopped
    }
    fn of(cx: &App) -> Option<Entity<Self>> {
        let hub = Workspace::try_of(cx).map(|_| Workspace::hub(cx).entity_id())?;
        let kept = cx.try_global::<Kept>().filter(|kept| kept.0 == hub);
        kept.map(|kept| kept.1.clone())
    }
    /// Asks again. Without an answer it stays as it was.
    pub fn read(&mut self, cx: &mut Context<Self>) {
        if Workspace::of(cx).me.workspace.is_none() {
            return;
        }
        cx.work(
            |api| api.get::<State>(ROUTE),
            |this, answer, cx| {
                if let Ok(state) = answer
                    && state != this.state
                {
                    this.state = state;
                    // It stands over every window, whatever is open there.
                    cx.refresh_windows();
                }
            },
        );
    }
}

/// The strip, while everything is held.
pub fn banner(cx: &App) -> Option<impl IntoElement + use<>> {
    let stopped = Stopped::of(cx)?;
    let Stopped { state, manages, .. } = stopped.read(cx);
    if !state.active {
        return None;
    }
    let paint = cx.paint();
    let (ground, ink) = (paint.error_container, paint.on_error_container);
    let title = cx.text("ui.stopped");
    let (words, strong) = said(
        &title,
        state.reason.as_deref(),
        &cx.text("ui.stopped.detail"),
    );
    let marks = strong.into_iter().map(|(part, weight)| {
        let style = HighlightStyle {
            font_weight: Some(weight),
            ..Default::default()
        };
        (part, style)
    });
    let manage = manages.then(|| {
        row()
            .id("stopped-manage")
            .role(Role::Link)
            .aria_label(cx.text("ui.stopped.manage"))
            .relative()
            .flex_none()
            .h(px(28.))
            .gap(px(6.))
            .px(px(12.))
            .rounded_full()
            .border_1()
            .border_color(ink)
            .font_weight(crate::MEDIUM)
            .pressed(ink)
            .hover(|link| link.bg(over(ink, 0.1, ground)))
            .says(cx.text("ui.stopped.manage"))
            .child(symbol("open_in_new").size(px(14.)))
            .named("stopped-manage")
            .on_click(|_, _, cx| {
                open_in_browser(&Route::of(["admin", "p", "console.alerts"]), cx);
            })
    });
    let strip = row()
        .id("stopped")
        .role(Role::Alert)
        .relative()
        .flex_none()
        .w_full()
        .gap(px(10.))
        .px(px(16.))
        .py(px(8.))
        .bg(ground)
        .text_color(ink)
        .text_size(px(13.))
        .line_height(px(18.))
        .child(symbol("warning").size(px(18.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Rich::new(words).with_highlights(marks)),
        )
        .children(manage);
    Some(strip.named("stopped"))
}

type Strong = (std::ops::Range<usize>, gpui::FontWeight);
/// The whole sentence, and which parts of it stand out: what is so, and why.
fn said(title: &str, reason: Option<&str>, detail: &str) -> (SharedString, Vec<Strong>) {
    let mut words = title.to_owned();
    let mut strong = vec![(0..words.len(), gpui::FontWeight::BOLD)];
    let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());
    if let Some(reason) = reason {
        let from = words.len();
        words += &format!(" \u{2014} {}", reason.replace(['\r', '\n'], " "));
        strong.push((from..words.len(), crate::MEDIUM));
    }
    words += &format!(" \u{b7} {detail}");
    (words.into(), strong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_is_so_and_why() {
        let (words, strong) = said("Stopped", Some(" a key\nleaked "), "Nothing runs.");
        assert_eq!(
            &*words,
            "Stopped \u{2014} a key leaked \u{b7} Nothing runs."
        );
        let parts: Vec<_> = strong
            .iter()
            .map(|(part, _)| &words[part.clone()])
            .collect();
        assert_eq!(parts, ["Stopped", " \u{2014} a key leaked"]);
        let (words, strong) = said("Stopped", Some(" "), "Nothing runs.");
        assert_eq!(&*words, "Stopped \u{b7} Nothing runs.");
        assert_eq!(strong.len(), 1);
    }
}
