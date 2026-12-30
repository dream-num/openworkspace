//! The recording of the screen that is made for a conversation, while the person is elsewhere in the client: how far it
//! is, what ends it, and the way back to where it waits to be looked at.

use super::{owner, why};
use crate::{composer::Latest, place::Place};
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use ows_ui::{
    Named, Paints, Route, Sides, Words, Workspace,
    capture::roll::{self, Roll, Step, rolls},
    open,
    parts::{SIDE, Worded, glyph, icon_button, lifted, row, small_button},
};

/// How wide the rail is that the person has not changed. It is never so wide that this would lie over it.
const RAIL: f32 = 70.;

/// Stands at the foot of the page, whichever app is open.
pub fn view(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(Dock::new).into()
}
struct Dock {
    _told: [Subscription; 2],
}
impl Dock {
    fn new(cx: &mut Context<Self>) -> Self {
        let (rolls, now) = (rolls(cx), Workspace::now(cx));
        Self {
            _told: [
                cx.observe(&rolls, |_, _, cx| cx.notify()),
                cx.observe(&now, |_, _, cx| cx.notify()),
            ],
        }
    }
    /// Whether the conversation it is made for stands in the window, where its own panel tells all of this.
    fn is_shown(roll: &Roll, window: &Window, cx: &App) -> bool {
        // In a window of its own the conversation is always there.
        if roll.from != window.window_handle() && cx.windows().contains(&roll.from) {
            return true;
        }
        let route = Workspace::at(cx).filter(|route| route.part(0) == Some("chat"));
        let Some(Place::Room(place)) = route.map(|route| Place::read(&route)) else {
            return false;
        };
        let (room, thread) = (&place.room, place.thread.as_deref());
        // A thread stands beside its conversation, so that both are there.
        roll.owner == owner(room, None) || roll.owner == owner(room, thread)
    }
}
/// A red dot, or a grey one while the recording rests.
pub fn dot(paused: bool, cx: &App) -> impl IntoElement {
    let paint = cx.paint();
    let color = if paused {
        paint.on_surface_variant
    } else {
        paint.error
    };
    div().size(px(10.)).flex_none().rounded_full().bg(color)
}
/// The button that pauses a recording or goes on with it.
pub fn pause_button(paused: bool, cx: &App) -> AnyElement {
    let (icon, label) = if paused {
        ("play_arrow", "chat.capture.resume")
    } else {
        ("pause", "chat.capture.pause")
    };
    icon_button("recording-pause", icon, cx.text(label))
        .on_click(move |_, _, cx| {
            if let Some(roll) = roll::now(cx) {
                roll.update(cx, |roll, cx| roll.pause(!paused, cx));
            }
        })
        .named("recording-pause")
        .into_any_element()
}
pub fn stop(cx: &mut App) {
    if let Some(roll) = roll::now(cx) {
        roll.update(cx, Roll::stop);
    }
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let roll = roll::now(cx).map(|roll| roll.read(cx));
        let roll = roll.filter(|roll| roll.is_screen() && !Self::is_shown(roll, window, cx));
        let Some(roll) = roll else {
            return div();
        };
        let count = |left: u8| {
            cx.text_with(
                "chat.capture.countdown",
                &[("seconds", i64::from(left).into())],
            )
        };
        let failed = matches!(roll.step, Step::Failed(_));
        let (lead, words, runs) = match &roll.step {
            Step::Opening | Step::Ready => {
                let icon = glyph("screen_record").into_any_element();
                (icon, cx.text("chat.capture.pickScreen"), false)
            }
            Step::Counting(left) => (dot(false, cx).into_any_element(), count(*left), false),
            Step::Rolling { paused } => (dot(*paused, cx).into_any_element(), roll.clock(), true),
            Step::Ending => (dot(true, cx).into_any_element(), roll.clock(), false),
            Step::Review(_) => {
                let icon = glyph("screen_record").into_any_element();
                (icon, cx.text("chat.capture.ready"), false)
            }
            Step::Failed(trouble) => {
                let why = why(trouble, true, cx);
                (glyph("error").into_any_element(), why, false)
            }
        };
        let paused = matches!(roll.step, Step::Rolling { paused: true });
        let back = Route::parse(&roll.owner, "");
        let paint = cx.paint();
        let discard = icon_button("dock-discard", "delete", cx.text("chat.capture.discard"));
        let back = back.map(|route| {
            small_button("dock-back")
                .icon(glyph("fullscreen"))
                .worded(cx.text("chat.capture.back"))
                .on_click(move |_, window, cx| open(route.clone(), window, cx))
                .named("dock-back")
        });
        let stop = runs.then(|| {
            small_button("dock-stop")
                .danger()
                .icon(glyph("stop_circle"))
                .worded(cx.text("chat.capture.stop"))
                .on_click(|_, _, cx| stop(cx))
                .named("dock-stop")
        });
        // In another conversation it stands above the field, whose buttons are to be reached.
        let field = match Workspace::at(cx).map(|route| Place::read(&route)) {
            Some(Place::Room(_)) => Latest::height(cx),
            _ => px(0.),
        };
        let panel = row()
            .min_w_0()
            .min_h(px(52.))
            .px(px(16.))
            .gap(px(8.))
            .rounded(px(12.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .shadow(lifted())
            .occlude()
            .child(lead)
            .child(
                div()
                    .min_w_0()
                    .me(px(8.))
                    // A clock stays on its line. Why it failed may take two.
                    .when(!failed, |words| words.flex_none().whitespace_nowrap())
                    .when(failed, |words| words.py(px(8.)))
                    .says(words),
            )
            .children(runs.then(|| pause_button(paused, cx)))
            .child(
                discard
                    .on_click(|_, _, cx| roll::discard(cx))
                    .named("dock-discard"),
            )
            .children(back)
            .children(stop);
        // Over the middle of what an app shows, beside the rail and the list of the app.
        let place = row()
            .absolute()
            .starts_at(px(RAIL + SIDE))
            .at_end()
            .bottom(px(16.) + field)
            .px(px(16.))
            .justify_center();
        div().child(place.child(panel.named("recording-dock")))
    }
}
