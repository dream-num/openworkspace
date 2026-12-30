//! The colors inside of a widget. Its app's color is the only one it brings; every ink and tint of it is worked out here,
//! as the page's kit does (`platform/client-core/src/widget-kit.css`), so that it is read on both grounds.

use crate::look::{Look, Paints, over};
use gpui::{App, Hsla, Rgba, white};

/// The page's six hues for the several things of one widget: the lightness, the chroma, and which of the faces' colors.
const HUES: [(f32, f32, usize); 6] = [
    (0.585, 0.175, 0),
    (0.63, 0.18, 4),
    (0.69, 0.17, 1),
    (0.66, 0.15, 2),
    (0.765, 0.155, 3),
    (0.655, 0.105, 5),
];

/// What a widget is drawn in.
#[derive(Clone, Copy, Debug)]
pub struct Tints {
    /// The card itself.
    pub tile: Hsla,
    pub on: Hsla,
    /// For what is said second.
    pub soft: Hsla,
    /// The ground of a quiet button, of a field and of a row under the pointer.
    pub fill: Hsla,
    /// The same while it is pressed, or a field under the pointer.
    pub press: Hsla,
    pub line: Hsla,
    /// The app's color as ink.
    pub ink: Hsla,
    /// The app's color as a mark: a ring, a check, a bar.
    pub mark: Hsla,
    /// The app's color as the card, and white on it.
    pub solid: bool,
    /// The widget is only looked at, with made-up content: the keyboard does not stop at what is in it.
    pub sample: bool,
    pub(super) hues: [Hsla; 6],
}

impl Tints {
    pub(super) fn plain(app: Hsla, cx: &App) -> Self {
        let paint = cx.paint();
        let dark = cx.global::<Look>().dark;
        let on = paint.on_surface;
        let (tile, fill, press, line) = if dark {
            (over(on, 0.08, paint.surface), 0.09, 0.15, 0.14)
        } else {
            (paint.surface, 0.06, 0.11, 0.1)
        };
        Self {
            tile,
            on,
            soft: paint.on_surface_variant,
            fill: on.opacity(fill),
            press: on.opacity(press),
            line: on.opacity(line),
            ink: if dark {
                shaded(app, |light, chroma| (light.max(0.8), chroma.min(0.12)))
            } else {
                shaded(app, |light, chroma| (light.min(0.47), chroma))
            },
            mark: shaded(app, |light, chroma| (light.clamp(0.5, 0.64), chroma)),
            solid: false,
            sample: false,
            hues: HUES.map(|(light, chroma, at)| {
                shaded(crate::look::hsla(crate::palette::AVATARS[at]), |_, _| {
                    (light, chroma)
                })
            }),
        }
    }
    /// For the one thing that waits or is under way: the app's color itself is the card.
    pub(super) fn solid(app: Hsla, cx: &App) -> Self {
        Self {
            tile: shaded(app, |light, chroma| (light.min(0.46), chroma)),
            on: white(),
            soft: white().opacity(0.9),
            fill: white().opacity(0.16),
            press: white().opacity(0.26),
            line: white().opacity(0.24),
            ink: white(),
            solid: true,
            sample: false,
            ..Self::plain(app, cx)
        }
    }
    /// The hue of one of several things, always in this order.
    pub fn hue(&self, at: usize) -> Hsla {
        self.hues[at % self.hues.len()]
    }
}

/// A color with another lightness and chroma of OKLCH, and the hue it has.
pub fn shaded(color: Hsla, to: impl FnOnce(f32, f32) -> (f32, f32)) -> Hsla {
    turned(color, 0., to)
}
/// The same with its hue turned by some degrees. What a screen cannot show loses each part that is too much, as in
/// Chrome, and not its chroma.
pub fn turned(color: Hsla, by: f32, to: impl FnOnce(f32, f32) -> (f32, f32)) -> Hsla {
    let (light, a, b) = oklab(color.to_rgb());
    let (light, chroma) = to(light, a.hypot(b));
    let hue = b.atan2(a) + by.to_radians();
    seen(
        linear(light, chroma * hue.cos(), chroma * hue.sin()),
        color.a,
    )
}
/// A share of a color in an opaque one as the page mixes them, in OKLab: a mix in sRGB is lighter and grayer.
pub fn mixed(color: Hsla, share: f32, ground: Hsla) -> Hsla {
    let (one, two) = (oklab(color.to_rgb()), oklab(ground.to_rgb()));
    let mix = |one: f32, two: f32| one * share + two * (1. - share);
    let parts = linear(mix(one.0, two.0), mix(one.1, two.1), mix(one.2, two.2));
    seen(parts, 1.)
}
/// Linear light as a color of the screen.
fn seen(parts: [f32; 3], a: f32) -> Hsla {
    let [r, g, b] = parts.map(|part| {
        let part = part.clamp(0., 1.);
        match part <= 0.003_130_8 {
            true => part * 12.92,
            false => 1.055 * part.powf(1. / 2.4) - 0.055,
        }
    });
    Rgba { r, g, b, a }.into()
}
fn oklab(color: Rgba) -> (f32, f32, f32) {
    let [r, g, b] = [color.r, color.g, color.b].map(|part| match part <= 0.040_45 {
        true => part / 12.92,
        false => ((part + 0.055) / 1.055).powf(2.4),
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}
fn linear(light: f32, a: f32, b: f32) -> [f32; 3] {
    let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::hsla;

    #[test]
    fn a_color_that_is_not_changed_comes_back() {
        for color in [0x1967d2ff, 0x188038ff, 0xd93025ff, 0x000000ff, 0xffffffff] {
            let there = Rgba::from(shaded(hsla(color), |light, chroma| (light, chroma)));
            let here = gpui::rgba(color);
            for (one, two) in [(there.r, here.r), (there.g, here.g), (there.b, here.b)] {
                assert!((one - two).abs() < 0.004, "{color:#x}: {there:?} {here:?}");
            }
        }
    }
    /// What Chrome paints for `oklch(from #1a73e8 min(l, .46) c h)` and its kind.
    #[test]
    fn what_a_screen_cannot_show_is_cut_off_as_in_a_browser() {
        for (color, page) in [(0x1a73e8ff, 0x004fc1ff), (0x1967d2ff, 0x0051baff)] {
            let there = Rgba::from(shaded(hsla(color), |own, chroma| (own.min(0.46), chroma)));
            let page = gpui::rgba(page);
            for (one, two) in [(there.r, page.r), (there.g, page.g), (there.b, page.b)] {
                assert!((one - two).abs() < 0.005, "{there:?} {page:?}");
            }
        }
    }
    /// What Chrome paints for `color-mix(in oklab, #1264a3 7%, #f2f3f5)`.
    #[test]
    fn colors_are_mixed_as_in_a_browser() {
        let there = Rgba::from(mixed(hsla(0x1264a3ff), 0.07, hsla(0xf2f3f5ff)));
        for (one, two) in [(there.r, 227.), (there.g, 233.), (there.b, 240.)] {
            assert!((one * 255. - two).abs() < 1., "{there:?}");
        }
    }
    #[test]
    fn every_app_is_read_as_ink_and_as_a_card() {
        for color in [
            0x1967d2ff, 0x3267daff, 0x188038ff, 0xd93025ff, 0x0b57d0ff, 0x0097a7ff,
        ] {
            let ink = shaded(hsla(color), |light, chroma| (light.min(0.47), chroma));
            assert!(crate::look::contrast(ink, white()) > 4.5, "{color:#x}");
            let pale = shaded(hsla(color), |light, chroma| {
                (light.max(0.8), chroma.min(0.12))
            });
            assert!(
                crate::look::contrast(pale, gpui::rgb(0x2b2d31).into()) > 4.5,
                "{color:#x}"
            );
        }
    }
}
