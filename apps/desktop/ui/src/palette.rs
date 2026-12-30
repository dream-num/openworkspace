//! The colors of the installed interface packs, by role, in light and dark. `build.rs` writes the table.

use std::sync::Mutex;

/// The shades of an organization's color, from 50 to 900, as 0xRRGGBB.
pub type Ramp = [u32; 10];
/// A palette's colors in the color of an organization.
type Worn = fn(&Colors, &Ramp) -> Colors;

pub struct Palette {
    pub id: &'static str,
    pub light: Colors,
    pub dark: Colors,
    /// The main color in its shades, as 0xRRGGBB, the same in light and dark.
    pub accent: &'static [(u16, u32)],
    worn: [Worn; 2],
}

include!(concat!(env!("OUT_DIR"), "/palettes.rs"));

// A guest sees this same color in the Meet lobby before the workspace knows their seat.
const MEETING_COLORS: [u32; 8] = [
    0x1a73e8, 0xe8710a, 0x188038, 0xd93025, 0x9334e6, 0x007b83, 0xc5221f, 0xa142f4,
];

pub(crate) fn meeting_initial(name: &str) -> (char, gpui::Hsla) {
    let index = name.chars().map(|letter| letter as usize).sum::<usize>() % MEETING_COLORS.len();
    let letter = name.trim_start().chars().next().unwrap_or('?');
    (letter, gpui::rgb(MEETING_COLORS[index]).into())
}

impl Palette {
    pub fn colors(&self, dark: bool) -> &Colors {
        if dark { &self.dark } else { &self.light }
    }

    /// The palette of this name, or the first where there is none of it.
    pub fn named(id: &str) -> &'static Self {
        let palette = PALETTES.iter().find(|known| known.id == id);
        palette.unwrap_or(&PALETTES[0])
    }

    /// The palette with an organization's color in the place of its main one, as on the page. It is made once and kept
    /// for good: there are as many as somebody chose palettes in organizations with a color.
    pub fn wearing(&self, ramp: Option<&Ramp>) -> &'static Self {
        static MADE: Mutex<Vec<(Ramp, &'static Palette)>> = Mutex::new(vec![]);
        let own = Self::named(self.id);
        let Some(ramp) = ramp else { return own };
        let mut made = MADE.lock().unwrap();
        let known = made
            .iter()
            .find(|(known, palette)| known == ramp && palette.id == own.id);
        if let Some((_, palette)) = known {
            return palette;
        }
        let steps = own.accent.iter().zip(ramp);
        let accent: Vec<_> = steps.map(|((step, _), color)| (*step, *color)).collect();
        let palette = Box::leak(Box::new(Self {
            id: own.id,
            light: own.worn[0](&own.light, ramp),
            dark: own.worn[1](&own.dark, ramp),
            accent: accent.leak(),
            worn: own.worn,
        }));
        made.push((*ramp, palette));
        palette
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meeting_initial_matches_the_lobby_including_non_ascii_names() {
        let page = ows_page::flat(include_str!("../../../../modules/meet/client/common.tsx"));
        let mut rest = page.as_str();
        for color in MEETING_COLORS {
            let (_, after) = rest
                .split_once(&format!("#{color:06x}"))
                .expect("the lobby colors in order");
            rest = after;
        }
        assert_eq!(meeting_initial("Jordan"), ('J', gpui::rgb(0xc5221f).into()));
        assert_eq!(meeting_initial("  \u{1f31f} Lee").0, '\u{1f31f}');
        assert_eq!(
            meeting_initial("\u{6797}").1,
            gpui::rgb(MEETING_COLORS[7]).into()
        );
    }

    /// WCAG 2's contrast of two opaque colors.
    fn contrast(one: u32, two: u32) -> f64 {
        let light = |color: u32| {
            let part = |shift: u32| {
                let part = f64::from(color >> shift & 0xff) / 255.0;
                if part <= 0.04045 {
                    part / 12.92
                } else {
                    ((part + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(24) + 0.7152 * part(16) + 0.0722 * part(8)
        };
        let (one, two) = (light(one) + 0.05, light(two) + 0.05);
        one.max(two) / one.min(two)
    }

    /// Fails where one of a palette's pairs is not told apart.
    fn is_read(palette: &Palette) {
        for dark in [false, true] {
            let colors = palette.colors(dark);
            for (text, ground) in [
                (colors.on_surface, colors.surface),
                (colors.on_surface_variant, colors.surface),
                (colors.on_surface_variant, colors.page),
                (colors.on_primary, colors.primary),
                (colors.primary, colors.surface),
                (colors.on_error, colors.error),
                (colors.on_error_container, colors.error_container),
                (colors.on_primary_container, colors.primary_container),
                (colors.on_chrome, colors.chrome),
                (colors.on_chrome_selected, colors.chrome_selected),
                (colors.on_chrome_container, colors.chrome_container),
                (colors.on_side_selected, colors.side_selected),
                (colors.on_surface_variant, colors.content),
                (colors.on_surface_muted, colors.surface),
                (colors.primary, colors.card),
            ] {
                assert!(
                    contrast(text, ground) >= 4.5,
                    "{} dark={dark}: {text:08x} on {ground:08x}",
                    palette.id
                );
            }
            assert!(
                contrast(colors.outline, colors.surface) >= 3.0,
                "{} dark={dark}",
                palette.id
            );
        }
    }

    /// Every shade of an organization's color but its own, 600, has the lightness that the server gives it whatever the
    /// color is (`TONES` of `platform/server-core/src/config/brand.ts`), and contrast is of lightness alone: greys stand
    /// for all of them, with 600 as light as the server lets it be, and as dark.
    #[test]
    fn every_palette_can_be_read_in_every_organizations_color() {
        let grey = |light: f64| {
            let part = match light <= 0.0031308 {
                true => light * 12.92,
                false => 1.055 * light.powf(1.0 / 2.4) - 0.055,
            };
            let part = (part * 255.0).round() as u32;
            part << 16 | part << 8 | part
        };
        let lightest = (0.7588 + 0.05) / 4.5 - 0.05;
        for own in [lightest - 0.001, 0.1144, 0.0] {
            let lights = [
                0.8663, 0.7588, 0.5607, 0.4057, 0.2446, 0.1831, own, 0.0649, 0.0314, 0.0144,
            ];
            let ramp = lights.map(grey);
            for palette in &PALETTES {
                let worn = palette.wearing(Some(&ramp));
                assert_eq!(worn.id, palette.id);
                assert_eq!(worn.light.primary >> 8, ramp[6]);
                assert_eq!(worn.accent[6], (600, ramp[6]));
                is_read(worn);
                // Another time it is the same one, and without a color the palette's own is back.
                assert!(std::ptr::eq(worn, worn.wearing(Some(&ramp))));
                assert_eq!(worn.wearing(None).light, palette.light);
            }
        }
    }

    /// Nothing of the palette's own hue is left beside another one.
    #[test]
    fn an_organizations_color_reaches_what_is_chosen() {
        let red = [
            0xfff0f0, 0xffdede, 0xf0a0a0, 0xe07070, 0xd04040, 0xc03030, 0xb02020, 0x801818,
            0x501010, 0x300808,
        ];
        for palette in &PALETTES {
            let worn = palette.wearing(Some(&red));
            for colors in [&worn.light, &worn.dark] {
                for color in [
                    colors.primary,
                    colors.primary_container,
                    colors.chrome,
                    colors.chrome_selected,
                    colors.on_chrome_selected,
                    colors.side_selected,
                    colors.on_side_selected,
                    colors.focus_ring,
                ] {
                    let (red, blue) = (color >> 24, color >> 8 & 0xff);
                    // A frame's grey may lean to blue a little.
                    assert!(red + 24 >= blue, "{}: {color:08x}", palette.id);
                }
            }
        }
    }

    #[test]
    fn every_palette_can_be_read_in_light_and_dark() {
        PALETTES.iter().for_each(is_read);
        for color in AVATARS {
            for dark in [false, true] {
                let (ground, ink) = crate::look::of_person(color, dark);
                let (ground, ink) = (u32::from(ground.to_rgb()), u32::from(ink.to_rgb()));
                assert!(contrast(ink, ground) >= 4.5, "{color:08x} dark={dark}");
            }
        }
        let mut ids: Vec<_> = PALETTES.iter().map(|palette| palette.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), PALETTES.len());
    }
}
