//! What says that the agent listens: the colors of its star in a wheel that turns, around the button that opens the
//! assistant and around the capsule. The renderer has no such gradient, so a wheel is painted in narrow pieces.

use crate::{
    look::{Look, Paints, hsla},
    pieces::is_dark,
};
use gpui::{
    AnyElement, App, Bounds, Hsla, Image, ImageFormat, ImageSource, IntoElement, PathBuilder,
    Pixels, Point, Styled, Window, canvas, img, point, px,
};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    sync::{Arc, LazyLock, Mutex},
};

/// The colors, which the packs call `agent-rim-…`.
#[derive(Clone, Copy)]
pub struct Rim {
    pub aqua: Hsla,
    pub blue: Hsla,
    pub lilac: Hsla,
    pub tertiary: Hsla,
}
impl Rim {
    /// The pack's, which its palettes have in common.
    pub fn of(cx: &App) -> Self {
        let id = cx.global::<Look>().palette.id;
        let [aqua, blue, lilac] = match (id.starts_with("google"), is_dark(cx)) {
            (true, false) => [0x83d9_f2ff, 0x64aa_ffff, 0xadc7_ffff],
            (true, true) => [0x72c6_e6ff, 0x80b8_faff, 0x9dae_eaff],
            (false, false) => [0x38bd_f8ff, 0x4c8d_f6ff, 0x818c_f8ff],
            (false, true) => [0x67d4_f1ff, 0x7ab8_f5ff, 0xa5b4_fcff],
        }
        .map(hsla);
        let tertiary = cx.paint().tertiary;
        Self {
            aqua,
            blue,
            lilac,
            tertiary,
        }
    }
}

/// Between two colors, as a browser mixes them.
pub fn mix(from: Hsla, to: Hsla, share: f32) -> Hsla {
    let (from, to) = (from.to_rgb(), to.to_rgb());
    let mix = |from: f32, to: f32| from + (to - from) * share;
    gpui::Rgba {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
    .into()
}
/// The colors around a wheel: each with where it stands, from 0 at the top to 1 there again.
pub type Colors = Vec<(f32, Hsla)>;
pub fn color_at(colors: &Colors, at: f32) -> Hsla {
    let at = at.rem_euclid(1.);
    let after = colors.iter().position(|(stands, _)| *stands >= at);
    let after = after.unwrap_or(colors.len() - 1);
    let (to, next) = colors[after];
    let (from, last) = colors[after.saturating_sub(1)];
    match to > from {
        true => mix(last, next, (at - from) / (to - from)),
        false => next,
    }
}

/// Points along the edge of a box with round corners, close enough that nobody sees the corners between them.
fn edge(bounds: Bounds<Pixels>, radius: f32) -> Vec<Point<Pixels>> {
    let (wide, high) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let radius = radius.min(wide / 2.).min(high / 2.);
    let mut points = vec![];
    let turns = (radius / 2.).ceil().max(1.) as usize;
    // Clockwise from the corner at the top right, with the side that begins after each corner.
    for corner in 0..4 {
        let (right, bottom) = (corner < 2, corner == 1 || corner == 2);
        let x = if right { wide - radius } else { radius };
        let y = if bottom { high - radius } else { radius };
        for turn in 0..=turns {
            let angle = (corner as f32 + turn as f32 / turns as f32) * PI / 2.;
            points.push((x + radius * angle.sin(), y - radius * angle.cos()));
        }
        let side = if corner % 2 == 0 { high } else { wide } - 2. * radius;
        let steps = (side / 8.).ceil() as usize;
        let (x, y) = *points.last().unwrap();
        let (right, down) = [(0., 1.), (-1., 0.), (0., -1.), (1., 0.)][corner];
        for step in 1..steps {
            let far = side * step as f32 / steps as f32;
            points.push((x + right * far, y + down * far));
        }
    }
    let begins = bounds.origin;
    let points = points.into_iter();
    points.map(|(x, y)| begins + point(px(x), px(y))).collect()
}

/// Paints the wheel, `turned` by a part of a whole turn: all of it, or the outer `band` of it alone.
pub fn paint_wheel(
    bounds: Bounds<Pixels>,
    radius: f32,
    band: Option<f32>,
    colors: &Colors,
    turned: f32,
    window: &mut Window,
) {
    paint_turned(bounds, radius, band, colors, (turned, 0.), window);
}
/// The same, whose colors are turned by the first and whose shape with them by the second.
fn paint_turned(
    bounds: Bounds<Pixels>,
    radius: f32,
    band: Option<f32>,
    colors: &Colors,
    (turned, spun): (f32, f32),
    window: &mut Window,
) {
    let center = bounds.center();
    let (sin, cos) = (spun * TAU).sin_cos();
    let spin = |at: Point<Pixels>| {
        let far = at - center;
        center + point(far.x * cos - far.y * sin, far.x * sin + far.y * cos)
    };
    let outer = edge(bounds, radius);
    let inner = band.map(|band| edge(bounds.inset(px(band)), (radius - band).max(0.)));
    let count = outer.len();
    // Every piece reaches under the next one, which leaves no line between them.
    for at in 0..count {
        let next = |more: usize| (at + more) % count;
        let middle = (outer[at] + outer[next(1)]) * 0.5 - center;
        let angle = middle.x.as_f32().atan2(-middle.y.as_f32()) / TAU;
        let mut path = PathBuilder::fill();
        path.move_to(spin(outer[at]));
        path.line_to(spin(outer[next(1)]));
        path.line_to(spin(outer[next(2)]));
        match &inner {
            // The two edges have their points side by side only where both have as many.
            Some(inner) if inner.len() == count => {
                path.line_to(spin(inner[next(2)]));
                path.line_to(spin(inner[next(1)]));
                path.line_to(spin(inner[at]));
            }
            Some(_) => {
                let share = band.unwrap_or_default() / (outer[at] - center).magnitude() as f32;
                for more in [2, 1, 0] {
                    let far = outer[next(more)] - center;
                    path.line_to(spin(center + far * (1. - share)));
                }
            }
            None => path.line_to(center),
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color_at(colors, angle - turned));
        }
    }
}

/// The wheel as an element, in the place it is given.
pub fn wheel(radius: f32, band: Option<f32>, colors: Colors, turned: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            paint_wheel(bounds, radius, band, &colors, turned, window);
        },
    )
    .absolute()
    .inset_0()
}

/// A frame that turns as a whole, its corners with its colors.
pub fn frame(radius: f32, band: f32, colors: Colors, spun: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            paint_turned(bounds, radius, Some(band), &colors, (0., spun), window);
        },
    )
    .absolute()
    .inset_0()
}

/// The star of the agents, turned by some degrees. The renderer turns no picture, so each step is a picture of its own,
/// which is made once.
pub fn star(size: f32, degrees: f32) -> AnyElement {
    const STEP: f32 = 3.;
    static STARS: LazyLock<Mutex<HashMap<u16, Arc<Image>>>> = LazyLock::new(Mutex::default);
    let step = (degrees.rem_euclid(360.) / STEP) as u16;
    let mut stars = STARS.lock().unwrap();
    let star = stars.entry(step).or_insert_with(|| {
        let art = include_str!("../../icons/app-agent-color.svg");
        let turn = f32::from(step) * STEP;
        let art = art
            .replacen("<svg ", "<svg width=\"48\" height=\"48\" ", 1)
            .replacen(
                "</defs>",
                &format!("</defs><g transform=\"rotate({turn} 700 -760)\">"),
                1,
            )
            .replacen("</svg>", "</g></svg>", 1);
        Arc::new(Image::from_bytes(ImageFormat::Svg, art.into_bytes()))
    });
    img(ImageSource::Image(star.clone()))
        .size(px(size))
        .flex_none()
        .into_any_element()
}

/// How far something is that goes there and back in this time, softly at both ends, `way` being its part.
pub fn there_and_back(way: f32) -> f32 {
    (1. - (way * TAU).cos()) / 2.
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn the_edge_goes_once_around_and_stays_on_it() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(560.), px(80.)));
        let points = edge(bounds, 28.);
        for at in 0..points.len() {
            let (one, next) = (points[at], points[(at + 1) % points.len()]);
            assert!((next - one).magnitude() < 9., "{one:?} {next:?}");
            assert!(bounds.dilate(px(0.01)).contains(&one), "{one:?}");
            let far = one - bounds.center();
            // On a side, or on the round of a corner.
            let (x, y) = (far.x.as_f32().abs() - 252., far.y.as_f32().abs() - 12.);
            let far = x.max(0.).hypot(y.max(0.));
            assert!((far - 28.).abs() < 0.01, "{one:?}");
        }
    }

    #[test]
    fn a_wheel_goes_from_color_to_color_and_ends_where_it_began() {
        let (red, blue) = (gpui::red(), gpui::blue());
        let colors = vec![(0., red), (0.5, blue), (1., red)];
        assert_eq!(color_at(&colors, 0.5), blue);
        assert_eq!(color_at(&colors, 0.), color_at(&colors, 1.));
        assert_eq!(color_at(&colors, -0.25), color_at(&colors, 0.75));
        let between = color_at(&colors, 0.25).to_rgb();
        assert!((between.r - between.b).abs() < 0.01);
    }
}
