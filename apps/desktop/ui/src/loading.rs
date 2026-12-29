//! The bar that runs along the top of what is being read, as `LoadingBar` of the page: three pixels high, there after
//! 180 ms, so that what is quick stays quiet, and in the colors of the palette.

use crate::{
    look::{Look, Paints},
    palette::Paint,
    sides::Sides,
    workspace::Words,
};
use gpui::{
    Animation, AnimationExt, App, Div, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, StatefulInteractiveElement, Styled, Window, div, linear_color_stop,
    linear_gradient, px, relative,
};
use gpui_component::theme::oklch;
use std::time::Duration;

const HIGH: f32 = 3.;
/// How long it is before anything is seen, and how long it takes to come.
const QUIET: f32 = 180.;
const COMES: f32 = 120.;
const SWEEP: Duration = Duration::from_millis(1450);

/// The bar alone, at the top of whatever is `.relative()`.
#[derive(IntoElement, Default)]
pub struct Bar {
    /// It lies on the list on the left, or on the frame, and not on the content.
    on_side: bool,
}
/// The same with the shapes of what a list will hold under it.
#[derive(IntoElement)]
pub struct Shapes {
    rows: usize,
    on_side: bool,
}
impl Bar {
    pub fn on_side(on_side: bool) -> Self {
        Self { on_side }
    }
}
impl Shapes {
    pub fn new(rows: usize, on_side: bool) -> Self {
        Self { rows, on_side }
    }
}

/// Where the bar begins and how wide it is, both in parts of its track, at a moment of its way: it stretches as it gets
/// faster and narrows as it leaves.
fn sweep(way: f32) -> (f32, f32) {
    let between = |from: f32, to: f32, share: f32| from + (to - from) * share;
    if way < 0.52 {
        let share = eased(way / 0.52, (0.45, 0., 0.75, 0.55));
        (between(-0.18, 0.2, share), between(0.18, 0.62, share))
    } else {
        let share = eased((way - 0.52) / 0.48, (0.25, 0.45, 0.55, 1.));
        (between(0.2, 1., share), between(0.62, 0.12, share))
    }
}
/// `cubic-bezier(…)` of CSS.
fn eased(at: f32, (x1, y1, x2, y2): (f32, f32, f32, f32)) -> f32 {
    let curve = |one: f32, two: f32, t: f32| {
        let rest = 1. - t;
        3. * rest * rest * t * one + 3. * rest * t * t * two + t * t * t
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..16 {
        let middle = f32::midpoint(low, high);
        if curve(x1, x2, middle) < at {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(y1, y2, low)
}
/// How much of it is seen at a share of the time it takes to be there.
fn seen(share: f32) -> f32 {
    ((share * (QUIET + COMES) - QUIET) / COMES).clamp(0., 1.)
}

/// The hue and the strength of a color, as OKLCH has them.
fn hue_of(color: Hsla) -> (f32, f32) {
    let color = color.to_rgb();
    let line = |part: f32| match part <= 0.040_45 {
        true => part / 12.92,
        false => ((part + 0.055) / 1.055).powf(2.4),
    };
    let (red, green, blue) = (line(color.r), line(color.g), line(color.b));
    let mix = |r: f32, g: f32, b: f32| (r * red + g * green + b * blue).cbrt();
    let long = mix(0.412_221_46, 0.536_332_55, 0.051_445_995);
    let middle = mix(0.211_903_5, 0.680_699_5, 0.107_396_96);
    let short = mix(0.088_302_46, 0.281_718_85, 0.629_978_7);
    let a = 1.977_998_5 * long - 2.428_592_2 * middle + 0.450_593_7 * short;
    let b = 0.025_904_037 * long + 0.782_771_8 * middle - 0.808_675_77 * short;
    (a.hypot(b), b.atan2(a).to_degrees())
}

/// The colors along the bar and where each stands. One where it has a single color.
fn colors(look: &Look, paint: &Paint) -> Vec<(f32, Hsla)> {
    match look.palette.id.split('.').next().unwrap_or_default() {
        "google" => vec![
            (0.08, paint.rich_text_green),
            (0.32, paint.rich_text_yellow),
            (0.54, paint.rich_text_red),
            (0.84, paint.rich_text_blue),
            (1., paint.primary),
        ],
        // The frame's own hue, light or deep enough to be seen on the content.
        "slack" => {
            let (from, light) = match look.dark {
                true => (paint.chrome_selected, 0.74),
                false => (paint.chrome, 0.52),
            };
            let (strength, hue) = hue_of(from);
            vec![(1., oklch(light, strength, hue))]
        }
        _ => vec![(1., paint.primary)],
    }
}

impl RenderOnce for Bar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (paint, look) = (cx.paint(), *cx.global::<Look>());
        let colors = match self.on_side {
            true => vec![(1., paint.on_chrome_container)],
            false => colors(&look, &paint),
        };
        // The page's gradient has five colors, and the renderer mixes two at a time.
        let mut before: Option<(f32, Hsla)> = None;
        let pieces: Vec<_> = colors
            .iter()
            .map(|&(to, color)| {
                let (from, first) = before.replace((to, color)).unwrap_or((0., color));
                let stops = (linear_color_stop(first, 0.), linear_color_stop(color, 1.));
                div()
                    .h_full()
                    .w(relative(to - from))
                    .bg(linear_gradient(90., stops.0, stops.1))
            })
            .collect();
        let track = match (self.on_side, colors.len()) {
            (false, 2..) => paint.primary,
            _ => colors[0].1,
        };
        let still = cx.reduce_motion();
        let line = div()
            .absolute()
            .top_0()
            .h_full()
            .along()
            .rounded_full()
            .overflow_hidden()
            .children(pieces);
        let line = if still {
            line.at_start().w_full().into_any_element()
        } else {
            line.with_animation("runs", Animation::new(SWEEP).repeat(), |line, way| {
                let (left, wide) = sweep(way);
                line.starts_at(relative(left)).w(relative(wide))
            })
            .into_any_element()
        };
        let bar = div()
            .id("loading")
            .role(Role::ProgressIndicator)
            .aria_label(cx.text("ui.loading"))
            .absolute()
            .top_0()
            .at_start()
            .at_end()
            .h(px(HIGH))
            .overflow_hidden()
            .bg(track.opacity(0.1))
            .child(line);
        comes(bar, still)
    }
}

/// Lets something be seen once there was something to wait for.
fn comes<E: Styled + IntoElement + 'static>(what: E, still: bool) -> gpui::AnyElement {
    if still {
        return what.into_any_element();
    }
    let whole = Duration::from_secs_f32((QUIET + COMES) / 1000.);
    what.with_animation("comes", Animation::new(whole), |what, share| {
        what.opacity(seen(share))
    })
    .into_any_element()
}

impl RenderOnce for Shapes {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let ink = match self.on_side {
            true => paint.on_chrome_container,
            false => paint.on_surface,
        };
        let row = |at: usize| -> Div {
            // Each is shorter and paler than the one before it, so that they do not look like something that is there.
            let (wide, share) = [(1., 1.), (0.77, 0.7), (0.88, 0.4)][at.min(2)];
            let color = ink.opacity(0.08 * share);
            let line = |wide: f32| div().h(px(8.)).w(relative(wide)).rounded_full().bg(color);
            div()
                .along()
                .w(relative(wide))
                .gap(px(12.))
                .child(div().flex_none().size(px(28.)).rounded(px(4.)).bg(color))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .justify_center()
                        .gap(px(8.))
                        .pe(px(12.))
                        .child(line(0.45))
                        .child(line(0.76)),
                )
        };
        let rows = div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(20.))
            .children((0..self.rows.min(3)).map(row));
        comes(rows, cx.reduce_motion())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stretches_on_its_way_and_narrows_as_it_leaves() {
        let near = |one: (f32, f32), two: (f32, f32)| {
            (one.0 - two.0).abs() < 0.01 && (one.1 - two.1).abs() < 0.01
        };
        assert!(near(sweep(0.), (-0.18, 0.18)));
        assert!(near(sweep(0.52), (0.2, 0.62)));
        assert!(near(sweep(1.), (1., 0.12)));
        assert!(sweep(0.3).1 < sweep(0.5).1 && sweep(0.6).1 > sweep(0.9).1);
    }

    #[test]
    fn what_is_quick_stays_quiet() {
        assert!(seen(0.) == 0. && seen(0.59) == 0. && seen(1.) == 1.);
    }

    #[test]
    fn a_color_keeps_its_hue() {
        let (strength, hue) = hue_of(oklch(0.5, 0.1, 250.));
        assert!((strength - 0.1).abs() < 0.002, "{strength}");
        assert!(((hue + 360.) % 360. - 250.).abs() < 1., "{hue}");
    }

    #[test]
    fn every_palette_has_one_that_is_seen() {
        for palette in &crate::palette::PALETTES {
            for dark in [false, true] {
                let look = Look { palette, dark };
                let paint = Paint::from(look.colors());
                let colors = colors(&look, &paint);
                let (_, last) = *colors.last().unwrap();
                let contrast = crate::look::contrast(last, paint.surface);
                assert!(contrast >= 3., "{} dark={dark}: {contrast}", palette.id);
            }
        }
    }
}
