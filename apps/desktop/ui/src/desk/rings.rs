//! Shares of a whole as rings.

use super::{Tints, u};
use gpui::{
    Div, Hsla, LineCap, ParentElement, PathBuilder, PathStyle, SharedString, StrokeOptions, Styled,
    canvas, div, point, prelude::*, px,
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The usual distance between two rings, in hundredths of their size.
const GAP: f32 = 3.;

/// Rings, the outermost first: how much of each is filled, and its color. `width` is a ring's, in hundredths of `size`;
/// eleven is the usual. What is given as a child stands in the middle.
pub fn rings(
    shares: impl IntoIterator<Item = (f32, Hsla)>,
    size: f32,
    width: f32,
    label: impl Into<SharedString>,
    tints: &Tints,
) -> Div {
    rings_apart(shares, size, width, GAP, label, tints)
}
/// The same with another distance between them.
pub fn rings_apart(
    shares: impl IntoIterator<Item = (f32, Hsla)>,
    size: f32,
    width: f32,
    gap: f32,
    label: impl Into<SharedString>,
    tints: &Tints,
) -> Div {
    let shares: Vec<_> = shares.into_iter().collect();
    let track = tints.line;
    let drawn = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let unit = bounds.size.width / 100.;
            let middle = bounds.center();
            let mut ring = |radius: f32, share: f32, ink: Hsla| {
                let style = StrokeOptions {
                    line_width: f32::from(unit * width),
                    line_cap: LineCap::Round,
                    ..StrokeOptions::default()
                };
                let mut path = PathBuilder::default().with_style(PathStyle::Stroke(style));
                let steps = (share * 96.).ceil().max(1.) as usize;
                for step in 0..=steps {
                    let angle = TAU * share * step as f32 / steps as f32 - FRAC_PI_2;
                    let to = point(
                        middle.x + unit * (radius * angle.cos()),
                        middle.y + unit * (radius * angle.sin()),
                    );
                    if step == 0 {
                        path.move_to(to);
                    } else {
                        path.line_to(to);
                    }
                }
                if share >= 1. {
                    path.close();
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            };
            for (at, (share, ink)) in shares.iter().enumerate() {
                let radius = 50. - width / 2. - at as f32 * (width + gap);
                ring(radius, 1., track);
                if *share > 0. {
                    // A share too small to see is a dot, and one that is nearly all does not close.
                    ring(radius, share.clamp(0.002, 1.), *ink);
                }
            }
        },
    )
    .absolute()
    .size_full();
    let said = div()
        .id("rings")
        .role(gpui::Role::Image)
        .aria_label(label)
        .absolute()
        .size_full()
        .child(drawn);
    div()
        .relative()
        .flex_none()
        .size(u(size))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_center()
        .min_w(px(0.))
        .child(said)
}
