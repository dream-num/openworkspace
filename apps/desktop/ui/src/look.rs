//! The packs' colors on the components' roles (decision 0139, item 6).

use crate::palette::{Colors, PALETTES, Paint, Palette, Ramp};
use gpui::{Anchor, App, Global, Hsla, WindowAppearance, px, rgba};
use gpui_component::{Theme, ThemeMode};

/// The weight of heads, names and buttons, between the text's and a bold one. A system without such a face draws the
/// text's. macOS says 530 of its own, and asking for 500 there would find the text's 400 first, by the rules of CSS.
pub const MEDIUM: gpui::FontWeight = gpui::FontWeight(if cfg!(target_os = "macos") {
    510.
} else {
    500.
});

/// The palette in use, and light or dark.
#[derive(Clone, Copy)]
pub struct Look {
    pub palette: &'static Palette,
    pub dark: bool,
}
impl Global for Look {}

struct Painted(Paint);
impl Global for Painted {}

/// The color of the organization that is open, which every palette wears.
struct Worn(Ramp);
impl Global for Worn {}

/// Draws the client in an organization's color, or in the palette's own again.
pub fn wear(ramp: Option<Ramp>, cx: &mut App) {
    if cx.try_global::<Worn>().map(|worn| worn.0) == ramp {
        return;
    }
    match ramp {
        Some(ramp) => cx.set_global(Worn(ramp)),
        None => drop(cx.remove_global::<Worn>()),
    }
    if let Some(look) = cx.try_global::<Look>().copied() {
        look.apply(cx);
    }
}
/// A palette as it is drawn now, for whoever shows it.
pub fn worn(palette: &Palette, cx: &App) -> &'static Palette {
    palette.wearing(cx.try_global::<Worn>().map(|worn| &worn.0))
}

/// The colors in use, by role, wherever there is an `App`. Nothing else names a color.
pub trait Paints {
    fn paint(&self) -> Paint;
}
impl Paints for App {
    fn paint(&self) -> Paint {
        self.global::<Painted>().0
    }
}

/// What the packs do not name, and is made of what they do.
impl Paint {
    /// The line around a field, as the page has it.
    pub fn line(&self) -> Hsla {
        self.outline
    }
    /// The line around what is a choice among others, such as a filter: lighter, so that a row of them stays quiet.
    pub fn soft_line(&self) -> Hsla {
        over(self.outline, 0.4, self.surface)
    }
    /// The ground and the line of a field that lies on the frame or on the list on the left, until it is written in. On
    /// a pale one it is the content's white, which lifts it; on a deep one it is that color, lighter by `share`.
    pub fn field(&self, ground: Hsla, on: Hsla, share: f32) -> (Hsla, Hsla) {
        if pale(ground) {
            (self.surface, over(on, 0.12, ground))
        } else {
            (over(on, share, ground), over(on, share + 0.1, ground))
        }
    }
    /// The surface of what lies over others: a menu, a card on a page of its own color.
    pub fn raised(&self) -> Hsla {
        self.card
    }
}
/// Whether black would be read on a color more easily than white.
pub fn pale(color: Hsla) -> bool {
    contrast(gpui::black(), color) > contrast(gpui::white(), color)
}
/// `color` at `share` over an opaque `ground`, as one opaque color.
pub fn over(color: Hsla, share: f32, ground: Hsla) -> Hsla {
    let (color, ground) = (color.to_rgb(), ground.to_rgb());
    let share = share * color.a;
    let mix = |color: f32, ground: f32| color * share + ground * (1. - share);
    gpui::Rgba {
        r: mix(color.r, ground.r),
        g: mix(color.g, ground.g),
        b: mix(color.b, ground.b),
        a: 1.,
    }
    .into()
}

/// WCAG 2's contrast of two opaque colors: 1 where they are the same, 21 for black on white.
pub fn contrast(one: Hsla, two: Hsla) -> f32 {
    let light = |color: Hsla| {
        let color = color.to_rgb();
        let part = |part: f32| match part <= 0.040_45 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
    };
    let (one, two) = (light(one), light(two));
    (one.max(two) + 0.05) / (one.min(two) + 0.05)
}

/// The ground and the letter of somebody without a picture, out of a color of theirs. Pale, with the letter in the
/// color: a column of full colors would be louder than what stands beside it.
pub fn of_person(color: u32, dark: bool) -> (Hsla, Hsla) {
    let color = hsla(color);
    match dark {
        true => (
            over(color, 0.5, gpui::black()),
            over(gpui::white(), 0.78, color),
        ),
        false => (
            over(color, 0.16, gpui::white()),
            over(color, 0.88, gpui::black()),
        ),
    }
}
pub fn hsla(color: u32) -> Hsla {
    rgba(color).into()
}

impl Look {
    /// A palette by its id, or the first where there is none of that name.
    pub fn new(palette: &str, dark: bool) -> Self {
        let palette = Palette::named(palette);
        Self { palette, dark }
    }

    /// The first palette, light or dark as the system is.
    pub fn of_system(appearance: WindowAppearance) -> Self {
        let dark = matches!(
            appearance,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        Self {
            palette: &PALETTES[0],
            dark,
        }
    }

    /// `slack.plum:dark`, as the start's `--look` gives it.
    pub fn parse(look: &str) -> Option<Self> {
        let (id, mode) = look.split_once(':')?;
        let dark = match mode {
            "light" => false,
            "dark" => true,
            _ => return None,
        };
        Some(Self {
            palette: PALETTES.iter().find(|palette| palette.id == id)?,
            dark,
        })
    }

    pub fn colors(&self) -> &'static Colors {
        self.palette.colors(self.dark)
    }

    pub fn apply(mut self, cx: &mut App) {
        self.palette = worn(self.palette, cx);
        Theme::change(
            if self.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        let colors = self.colors();
        let paint = Paint::from(colors);
        Theme::update(cx, |theme| {
            let mut tokens = theme.semantic_tokens();
            let roles = &mut tokens.colors;
            roles.background = hsla(colors.surface);
            roles.foreground = hsla(colors.on_surface);
            roles.surface = paint.raised();
            roles.surface_foreground = hsla(colors.on_surface);
            roles.primary = hsla(colors.primary);
            roles.primary_foreground = hsla(colors.on_primary);
            roles.secondary = hsla(colors.surface_hover);
            // The ink of a button that is an icon alone, as the page's. Under the pointer it has that of the text.
            roles.secondary_foreground = hsla(colors.on_surface_variant);
            roles.muted = hsla(colors.surface_hover);
            roles.muted_foreground = hsla(colors.on_surface_variant);
            roles.accent = hsla(colors.state_hover);
            roles.accent_foreground = hsla(colors.on_surface);
            roles.destructive = hsla(colors.error);
            roles.border = hsla(colors.outline_variant);
            // Buttons and what looks like them. A field has a line of its own: `parts::input`.
            // The page's own palettes have its line around a button. The client's is pale, and a row of buttons with such
            // a line would be the heaviest thing on it.
            roles.input = if self.palette.id == "clear" {
                paint.soft_line()
            } else {
                paint.line()
            };
            roles.ring = hsla(colors.focus_ring);
            theme.apply_semantic_tokens(&tokens);
            // The primary button has roles of its own beside the shared ones.
            theme.button_primary = hsla(colors.primary);
            theme.button_primary_hover = over(hsla(colors.primary), 0.92, gpui::black());
            theme.button_primary_active = over(hsla(colors.primary), 0.86, gpui::black());
            theme.button_primary_foreground = hsla(colors.on_primary);
            // A button of no variant is the page's outlined one: a line around the surface, and a row's color under the
            // pointer. The components' own `outline()` mixes these from the line's color, which is far too dark: no
            // button of ours asks for it.
            theme.button = hsla(colors.surface);
            theme.button_foreground = hsla(colors.on_surface);
            // The sign on the red under the window's close button, which is pale in the dark.
            theme.danger_foreground = hsla(colors.on_error);
            theme.danger_active = over(hsla(colors.error), 0.86, gpui::black());
            // What destroys is filled, as on the page: the components' pale one looks as if it could not be pressed.
            theme.button_danger = hsla(colors.error);
            theme.button_danger_hover = over(hsla(colors.error), 0.92, gpui::black());
            theme.button_danger_active = over(hsla(colors.error), 0.86, gpui::black());
            theme.button_danger_foreground = hsla(colors.on_error);
            // A dialog lies over the page as a menu does. What the components take for it is said nowhere else.
            theme.tokens.background = paint.raised().into();
            theme.link = hsla(colors.primary);
            theme.link_hover = hsla(colors.primary);
            theme.link_active = hsla(colors.primary);
            theme.caret = hsla(colors.primary);
            theme.button_hover = over(paint.state_hover, 1., paint.surface);
            theme.button_active = over(paint.state_active, 1., paint.surface);
            // A field shows its focus once: by its border (docs/ui/frontend-standards.md).
            theme.focus_ring = false;
            // The components measure in this size, and the pack's controls and letters fit theirs at 16: the client's
            // own text is 14, and the shell says so.
            theme.font_size = px(16.);
            theme.radius = px(6.);
            theme.radius_lg = px(12.);
            theme.switch = over(paint.on_surface, 0.3, paint.surface);
            theme.switch_thumb = gpui::white();
            // It shows while something scrolls, over what is read: seen, and not the darkest mark there.
            theme.scrollbar_thumb = paint.on_surface.opacity(0.22);
            theme.scrollbar_thumb_hover = paint.on_surface.opacity(0.42);
            theme.skeleton = paint.surface_container_highest;
            theme.overlay = paint.scrim;
            // What was done is said at the foot of the side, as on the page: over the content's head it would cover its
            // buttons, and at the right of its foot the one that sends what is being written. It leaves the rail free.
            theme.notification.placement = Anchor::BottomLeft;
            theme.notification.margins.left = px(70. + 16.);
            theme.notification.width = px(360.);
            theme.selection = hsla(colors.primary).opacity(0.22);
        });
        cx.set_global(self);
        cx.set_global(Painted(paint));
        crate::markdown::install(cx);
        cx.refresh_windows();
    }
}
