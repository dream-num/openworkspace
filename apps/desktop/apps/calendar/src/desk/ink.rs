//! The colors of an event on a card. It keeps the one it has in Calendar, as a light ground with a strong edge
//! (`modules/calendar/client/agenda-widget.css`).

use gpui::{App, FontFeatures, Hsla, Styled};
use ows_ui::{
    Look,
    desk::{Tints, mixed, shaded},
};
use std::sync::Arc;

/// The edge, the dot and the strip.
pub fn mark(color: Hsla) -> Hsla {
    shaded(color, |light, chroma| (light.clamp(0.55, 0.72), chroma))
}
/// The ground under its words.
pub fn ground(color: Hsla, tints: &Tints, cx: &App) -> Hsla {
    let share = if cx.global::<Look>().dark { 0.34 } else { 0.17 };
    mixed(color, share, tints.tile)
}
/// Today's own ground: the app's color, deep enough for white words.
pub fn panel(app: Hsla) -> Hsla {
    shaded(app, |_, chroma| (0.46, chroma.max(0.13)))
}
/// What stands on [`panel`].
pub fn on_panel(app: Hsla, solid: Tints) -> Tints {
    let (mut tints, white) = (solid, gpui::white());
    tints.tile = panel(app);
    tints.soft = white.opacity(0.88);
    tints.fill = white.opacity(0.16);
    tints.press = white.opacity(0.22);
    tints
}

/// Digits of one width, so that times stand under one another.
pub trait Tabular: Styled + Sized {
    fn tabular(self) -> Self {
        self.font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
    }
}
impl<T: Styled> Tabular for T {}
