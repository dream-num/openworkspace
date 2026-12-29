//! A line of the list beside what is open: a flow, or a run.

use crate::{chart::state_colors, draw::mark};
use gpui::{AnyElement, App, Context, SharedString, prelude::*, px};
use ows_ui::{Named, Paints, Route, lists, open, parts::symbol, pieces::soft_tile};

/// What stands before its words.
pub enum Sign {
    /// What starts a flow, by its icon.
    Of(&'static str),
    /// What became of a run.
    Became(String),
}

pub struct Short {
    pub id: String,
    pub name: SharedString,
    pub lead: SharedString,
    pub sign: Sign,
    /// It asks for its person.
    pub troubled: bool,
}
impl Short {
    pub fn draw<V: 'static>(&self, is_open: bool, cx: &mut Context<V>) -> AnyElement {
        let (to, name) = match self.sign {
            Sign::Of(_) => (
                Route::of(["flows", "f", &self.id]),
                format!("flow {}", self.name),
            ),
            Sign::Became(_) => (
                Route::of(["flows", "r", &self.id]),
                format!("run {}", self.name),
            ),
        };
        let trouble = self.troubled.then(|| {
            let sign = symbol("error").size(px(16.)).flex_none();
            sign.text_color(cx.paint().error)
        });
        lists::item(SharedString::from(&self.id), is_open, cx)
            .aria_label(self.name.clone())
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .child(self.sign(cx))
            .child(lists::words(self.name.clone(), self.lead.clone(), cx))
            .children(trouble)
            .named(name)
            .into_any_element()
    }
    fn sign(&self, cx: &App) -> impl IntoElement + use<> {
        match &self.sign {
            Sign::Of(icon) => mark(icon, 32., cx),
            Sign::Became(state) => {
                let icon = match state.as_str() {
                    "done" => "check",
                    "failed" => "error",
                    "waiting" | "confirm" => "back_hand",
                    "retrying" => "restart_alt",
                    "running" => "play_arrow",
                    "queued" => "schedule",
                    _ => "close",
                };
                soft_tile(icon, state_colors(state, &cx.paint()).1, 32., cx)
            }
        }
    }
}
