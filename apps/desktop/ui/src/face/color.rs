//! The colors of the ribbons, ported from Open Bot Avatar 0.4.0 (`color.ts` and `ribbonPalette` of `render.ts`, MIT):
//! steps lighter and darker than the body, along a scale on which every hue looks equally bright.

use super::motion::{mix, noise};

pub(super) type Rgb = [f64; 3];
/// The colors along a ribbon, from its tail to its head.
type Run = [Rgb; 5];
pub(super) struct Palette([Run; 9]);

/// A color written as `#1f7cf2`, with or without the sign.
pub(super) fn read(hex: &str) -> Option<Rgb> {
    let number = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()?;
    let [_, red, green, blue] = number.to_be_bytes();
    (hex.trim_start_matches('#').len() == 6).then_some([red, green, blue].map(f64::from))
}

const WARM: f64 = 100.;

impl Palette {
    pub fn of(body: Rgb, seed: u32) -> Self {
        const STEP: f64 = 0.09;
        const RANGE: (f64, f64) = (0.36, 0.9);
        let (light, chroma, hue) = lch(body);
        // A white, gray or black body has gray ribbons with a hint of a hue of its own, but no yellow, which gets olive.
        let (base, chroma) = if chroma < 0.04 {
            ((130. + noise(seed, 500) * 310.) % 360., 0.025)
        } else {
            (hue, chroma.max(0.17))
        };
        let from = light.clamp(RANGE.0, RANGE.1);
        let mut steps: Vec<f64> = (1..10u8)
            .flat_map(|step| [f64::from(step), -f64::from(step)])
            .filter(|step| {
                let light = from + step * STEP;
                light >= RANGE.0 - 1e-9 && light <= RANGE.1 + 1e-9
            })
            .take(5)
            .collect();
        steps.resize(5, steps.last().copied().unwrap_or(1.));
        let shade = |step: f64| -> Run {
            let toward = if step > 0. { WARM } else { WARM + 180. };
            let light = from + step * STEP;
            let hue = turned(base, toward, 14. * step.abs());
            [0., 0.25, 0.5, 0.75, 1.].map(|along| {
                let light = (light + step.signum() * 0.13 * along).clamp(0.26, 0.9);
                rgb(light, chroma, turned(hue, toward, 25. * along))
            })
        };
        // Three lanes to a hoop, the lightest inside.
        let bands = [[0, 1, 2], [2, 0, 3], [1, 2, 0]].map(|band| {
            let mut band = band.map(|shade| steps[shade]);
            band.sort_by(|a, b| b.total_cmp(a));
            band.map(shade)
        });
        let [[a, b, c], [d, e, f], [g, h, i]] = bands;
        Self([a, b, c, d, e, f, g, h, i])
    }
    /// The color of a ribbon at a share of its way.
    pub fn at(&self, ribbon: usize, along: f64) -> Rgb {
        let run = &self.0[ribbon];
        let along = along.clamp(0., 1.) * 4.;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "0 to 4"
        )]
        let from = (along.floor() as usize).min(3);
        #[expect(clippy::cast_precision_loss, reason = "0 to 4")]
        let share = along - from as f64;
        std::array::from_fn(|part| mix(run[from][part], run[from + 1][part], share))
    }
}

/// The hue turned toward another by so many degrees at most.
fn turned(hue: f64, toward: f64, by: f64) -> f64 {
    let way = (toward - hue + 540.) % 360. - 180.;
    // Signum of nothing is one here and nothing there, and is times nothing in both.
    (hue + way.signum() * way.abs().min(by) + 360.) % 360.
}

/// Lightness, chroma and hue in degrees (OKLCH).
#[expect(clippy::many_single_char_names, reason = "the names that these have")]
fn lch(color: Rgb) -> (f64, f64, f64) {
    let [r, g, b] = color.map(|part| {
        let part = part / 255.;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let light = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let across = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let down = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    let hue = down.atan2(across).to_degrees();
    (light, across.hypot(down), hue.rem_euclid(360.))
}
/// The same back, with as much chroma as a screen has for that lightness and hue.
fn rgb(light: f64, chroma: f64, hue: f64) -> Rgb {
    let linear = |chroma: f64| {
        let (sin, cos) = hue.to_radians().sin_cos();
        let (a, b) = (chroma * cos, chroma * sin);
        let l = (light + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
        let m = (light - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
        let s = (light - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
        [
            4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
            -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
            -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
        ]
    };
    let fits = |chroma: f64| {
        let parts = linear(chroma);
        parts.iter().all(|part| (-1e-4..=1. + 1e-4).contains(part))
    };
    let (mut low, mut high) = (0., chroma);
    if !fits(high) {
        for _ in 0..20 {
            let middle = f64::midpoint(low, high);
            if fits(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        high = low;
    }
    linear(high).map(|part| {
        255. * if part <= 0.003_130_8 {
            12.92 * part
        } else {
            1.055 * part.powf(1. / 2.4) - 0.055
        }
    })
}
