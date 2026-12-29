//! A chart of lines, as the page's `AnswerVisual.tsx` draws it: every series on one scale, so that a crossing shows, and
//! over it the values of the label that is looked at. Drawn here because a chart of `gpui-component` holds one series
//! and writes its axis as it counts.

use crate::{
    shown::{Shown, tone},
    visual::{Series, amount},
};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, PathBuilder, SharedString, Styled,
    canvas, div, point, prelude::*, px, relative, size,
};
use ows_ui::{
    Paints, Sides,
    parts::{column, row},
    tip::Tip,
};

/// The page's own measures: it draws on 300 by 126, whatever the room is, and leaves 8 around the lines.
const WIDE: f32 = 300.;
const HIGH: f32 = 126.;
const EDGE: f32 = 8.;

/// Where the label of a place stands from the left.
fn across(at: usize, count: usize) -> f32 {
    match count {
        1 => WIDE / 2.,
        _ => EDGE + at as f32 * (WIDE - 2. * EDGE) / (count - 1) as f32,
    }
}
/// Where the part of the drawing begins that belongs to a label: halfway to the one before it.
fn begins(at: usize, count: usize) -> f32 {
    match at {
        0 => 0.,
        at if at == count => WIDE,
        at => (across(at - 1, count) + across(at, count)) / 2.,
    }
}
/// The lowest and the highest value there is, with zero between them or at one end.
pub fn range(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((0., 0.), |(low, high), value| {
        (low.min(value), high.max(value))
    })
}

/// `active` is the label whose values are written out, `chosen` the series that stands out.
pub fn lines(
    labels: &[String],
    series: &[Series],
    chosen: usize,
    active: usize,
    unit: &str,
    cx: &mut Context<Shown>,
) -> AnyElement {
    let paint = cx.paint();
    let (low, high) = range(series.iter().flat_map(|one| one.values.iter().copied()));
    let whole = if high > low { high - low } else { 1. };
    let height = move |value: f64| 118. - 110. * ((value - low) / whole) as f32;
    let count = labels.len();

    let readout = row()
        .flex_wrap()
        .gap(px(8.))
        .child(div().me_auto().child(labels[active].clone()));
    let readout = match series {
        [one] => readout.child(
            div()
                .text_size(px(18.))
                .line_height(px(20.))
                .text_color(paint.primary)
                .child(amount(one.values[active], unit)),
        ),
        _ => readout.children(series.iter().enumerate().map(|(at, one)| {
            let dash = |wide: f32| div().w(px(wide)).h(px(3.)).bg(tone(at, cx));
            let line = match at == chosen {
                true => row().child(dash(16.)),
                false => row().gap(px(4.)).children([dash(6.), dash(6.)]),
            };
            row().gap(px(5.)).child(line).child(one.name.clone()).child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(amount(one.values[active], unit)),
            )
        })),
    };

    let small = |text: String| {
        div()
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(paint.on_surface_variant)
            .says(text)
    };
    let scale = column()
        .flex_none()
        .max_w(relative(0.26))
        .justify_between()
        .py(px(4.))
        .child(small(amount(high, unit)))
        .child(small(amount(low, unit)));

    let drawn: Vec<_> = (series.iter().enumerate())
        .map(|(at, one)| {
            let heights: Vec<_> = one.values.iter().map(|value| height(*value)).collect();
            (heights, tone(at, cx), at == chosen)
        })
        .collect();
    let (rule, zero, ground) = (paint.outline_variant, paint.outline, paint.surface);
    let curves = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let unit = f32::from(bounds.size.width) / WIDE;
            let at = |x: f32, y: f32| bounds.origin + point(px(x * unit), px(y * unit));
            let mut stroke = |points: &[(f32, f32)], width: f32, dashes: bool, ink| {
                let mut path = PathBuilder::stroke(px(width * unit));
                if dashes {
                    path = path.dash_array(&[px(5. * unit), px(3. * unit)]);
                }
                for (place, (x, y)) in points.iter().enumerate() {
                    match place {
                        0 => path.move_to(at(*x, *y)),
                        _ => path.line_to(at(*x, *y)),
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            };
            for y in [8., 35.5, 63., 90.5, 118.] {
                stroke(&[(EDGE, y), (WIDE - EDGE, y)], 0.6, false, rule);
            }
            let y = height(0.);
            stroke(&[(EDGE, y), (WIDE - EDGE, y)], 1., false, zero);
            for (heights, ink, stands_out) in &drawn {
                let points = heights.iter().enumerate();
                let points = points.map(|(place, y)| (across(place, heights.len()), *y));
                let points: Vec<_> = points.collect();
                let width = if *stands_out { 2.5 } else { 2. };
                stroke(&points, width, !stands_out, *ink);
            }
            for (heights, ink, _) in &drawn {
                for (place, y) in heights.iter().enumerate() {
                    let radius = if place == active { 4. } else { 2.5 };
                    let to = at(across(place, heights.len()), *y);
                    // The line around a point has the color of the ground, so that points on each other are told apart.
                    for (radius, ink) in [(radius + 0.625, ground), (radius - 0.625, *ink)] {
                        let radius = px(radius * unit);
                        let dot = gpui::Bounds::centered_at(to, size(radius * 2., radius * 2.));
                        window.paint_quad(gpui::fill(dot, ink).corner_radii(radius));
                    }
                }
            }
        },
    )
    .absolute()
    .size_full();
    let parts = labels.iter().enumerate().map(|(at, label)| {
        let values =
            (series.iter()).map(|one| format!("{} {}", one.name, amount(one.values[at], unit)));
        let values = values.collect::<Vec<_>>().join(", ");
        let said: SharedString = format!("{label} \u{b7} {values}").into();
        let (from, to) = (begins(at, count), begins(at + 1, count));
        div()
            .id(("label", at))
            .absolute()
            .h_full()
            .starts_at(relative(from / WIDE))
            .w(relative((to - from) / WIDE))
            .cursor_pointer()
            .on_hover(cx.listener(move |this, over, window, cx| {
                if *over {
                    this.look_at(at, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, window, cx| this.look_at(at, window, cx)))
            .tip(said)
    });
    let parts: Vec<_> = parts.collect();
    let plot = div()
        .relative()
        .flex_1()
        .min_w_0()
        .aspect_ratio(WIDE / HIGH)
        .child(curves)
        .children(parts);
    let last = (count > 1).then(|| small(labels[count - 1].clone()));
    let axis = row()
        .justify_between()
        .gap(px(8.))
        .child(small(labels[0].clone()))
        .children(last);
    column()
        .child(readout)
        .child(
            row()
                .items_stretch()
                .gap(px(4.))
                .mt(px(12.))
                .mb(px(4.))
                .child(scale)
                .child(plot),
        )
        .child(axis)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_holds_zero_and_all_values() {
        let of = |values: &[f64]| range(values.iter().copied());
        assert_eq!(of(&[3.1, 2.8, 2.1]), (0., 3.1));
        assert_eq!(of(&[-20., 180.]), (-20., 180.));
        assert_eq!(of(&[-3., -1.]), (-3., 0.));
        assert_eq!(of(&[0.]), (0., 0.));
    }

    #[test]
    fn each_label_has_the_part_around_it() {
        assert_eq!((across(0, 1), begins(0, 1), begins(1, 1)), (150., 0., 300.));
        assert_eq!((across(0, 3), across(1, 3), across(2, 3)), (8., 150., 292.));
        let parts: Vec<_> = (0..=3).map(|at| begins(at, 3)).collect();
        assert_eq!(parts, [0., 79., 221., 300.]);
    }
}
