//! How an effect goes, in words: in its panel, and where the panel is not open beside the picture it is about.

use super::{Backgrounds, State};
use gpui::{AnyElement, App, Div, Hsla, div, prelude::*, px};
use gpui_component::{Sizable, spinner::Spinner};
use ows_ui::{
    Named, Sides, Words,
    parts::{Worded, row, small_button, symbol},
};

/// What there is to say now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Something is being made ready.
    Waits(&'static str),
    /// The pictures are fewer or smaller than the camera's.
    Reduced,
    Failed,
}
impl Told {
    pub fn text(self) -> &'static str {
        match self {
            Self::Waits(text) => text,
            Self::Reduced => "meet.effects.reduced",
            Self::Failed => "meet.effects.failed",
        }
    }
    pub fn mark(self, ink: Hsla, wrong: Hsla) -> AnyElement {
        match self {
            Self::Waits(_) => Spinner::new().small().color(ink).into_any_element(),
            Self::Reduced => symbol("info").size(px(18.)).into_any_element(),
            Self::Failed => {
                let mark = symbol("error").size(px(18.));
                mark.text_color(wrong).into_any_element()
            }
        }
    }
    /// For a tour.
    pub fn name(self) -> &'static str {
        match self {
            Self::Waits(_) => "effects wait",
            Self::Reduced => "effects reduced",
            Self::Failed => "effects failed",
        }
    }
}

impl Backgrounds {
    /// Nothing is said while all is well, and nothing of what is over in a moment.
    pub fn told(&self) -> Option<Told> {
        if self.reading.is_some() {
            return Some(Told::Waits("meet.effects.image"));
        }
        match self.state {
            State::Off | State::Ready => None,
            State::Preparing => {
                let long = self.slow.as_ref().is_some_and(gpui::Task::is_ready);
                long.then_some(Told::Waits("meet.effects.initializing"))
            }
            State::Reduced => Some(Told::Reduced),
            State::Failed => Some(Told::Failed),
        }
    }
}

/// A line that says it, with a way to try again where that helps.
pub fn told(what: Told, ink: Hsla, wrong: Hsla, cx: &mut App) -> Div {
    let backgrounds = Backgrounds::of(cx);
    let again = (what == Told::Failed).then(|| {
        div().relative().flex_none().child(
            small_button("effects-again")
                .worded(cx.text("meet.effects.retry"))
                .on_click(move |_, _, cx| backgrounds.update(cx, Backgrounds::again))
                .named("effects-again"),
        )
    });
    row()
        .relative()
        .gap(px(8.))
        .text_color(ink)
        .child(div().flex_none().child(what.mark(ink, wrong)))
        .child(div().min_w_0().says(cx.text(what.text())))
        .children(again)
        .named(what.name())
}
