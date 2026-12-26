//! What the frame of an editor is drawn with: the page's own icons, buttons and lists, in its measures
//! (`interfaces/slack/skin/editor.css`).

use super::Lies;
use gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, Entity, Font, FontWeight, Hsla, InteractiveElement,
    IntoElement, ParentElement, SharedString, Stateful, Styled, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    ActiveTheme, Icon,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{Input, InputState},
};
use ows_ui::{
    MEDIUM, Paints,
    look::{Look, over},
    parts::{base_button, column, row, symbol},
    pieces::soft_tile,
};
use ows_web::frame::Frame;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// The icons of what every frame has itself, by the page's names, with the client's own for each. The page gives them in
/// the drawing for a small size; an older one does not, and the client's stand there.
const OWN: [(&str, &str); 19] = [
    ("Star", "star"),
    ("StarFilled", "star-fill"),
    ("FolderInput", "drive_file_move"),
    ("CloudCheck", "cloud_done"),
    ("CloudUpload", "cloud_upload"),
    ("CircleAlert", "error"),
    ("Eye", "visibility"),
    ("MessageSquareText", "chat"),
    ("History", "history"),
    ("Lock", "lock"),
    ("UserPlus", "person_add"),
    ("Link", "link"),
    ("Ellipsis", "more_horiz"),
    ("Search", "search"),
    ("ChevronUp", "keyboard_arrow_up"),
    ("ChevronDown", "keyboard_arrow_down"),
    ("Minus", "remove"),
    ("Plus", "add"),
    ("Check", "check"),
];

/// An icon by the page's name, in the color of the words around it unless it has an `ink` of its own. `kind:` names the
/// mark of a kind of file.
pub(super) fn drawing(
    icon: &str,
    drawn: Option<&Arc<[u8]>>,
    size: f32,
    ink: Option<Hsla>,
    cx: &App,
) -> Option<AnyElement> {
    if let Some(kind) = icon.strip_prefix("kind:") {
        return Some(ows_ui::kind::mark(kind, size, cx));
    }
    let icon = match drawn {
        Some(drawn) => Icon::empty().data(drawn),
        None => symbol(OWN.iter().find(|(name, _)| *name == icon)?.1),
    };
    let icon = icon.size(px(size)).flex_none();
    let icon = match ink {
        Some(ink) => icon.text_color(ink),
        None => icon,
    };
    Some(icon.into_any_element())
}
/// One of what every frame has itself.
pub(super) fn own(icon: &str, size: f32, frame: &Frame, cx: &App) -> Option<AnyElement> {
    drawing(icon, frame.drawing(icon), size, None, cx)
}

/// The triangle beside what opens a list.
pub(super) fn caret() -> Icon {
    const DRAWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 2.5h10L5 7.5z"/></svg>"#;
    Icon::empty().data(DRAWN).size(px(10.)).flex_none()
}
/// The smaller one in the head, with the room around it.
pub(super) fn small_caret(size: f32) -> Icon {
    const DRAWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><path d="M5 7.5l4 4 4-4z"/></svg>"#;
    Icon::empty().data(DRAWN).size(px(size)).flex_none()
}
/// The triangle of an entry that has more beside it.
pub(super) fn onward() -> Icon {
    const DRAWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M8 6l4 4-4 4z"/></svg>"#;
    Icon::empty().data(DRAWN).size(px(20.)).flex_none()
}

/// The line between two groups.
pub(super) fn upright(room: f32, cx: &App) -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(18.))
        .mx(px(room))
        .bg(cx.paint().outline_variant)
}

/// How a control stands.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Face {
    /// What it stands for holds at the selection.
    pub on: bool,
    /// It cannot be used now.
    pub off: bool,
    /// What it opens is open.
    pub open: bool,
    /// It shows a value, whose color stays the same under the pointer and while its list is open.
    pub calm: bool,
    /// It has a line around it, which stays under the pointer.
    pub lined: bool,
}
/// A button of the frame: without a ground until the pointer is on it, and in the color of what is chosen while it is on.
pub(super) fn quiet_button(id: impl Into<ElementId>, face: Face, cx: &App) -> Button {
    let paint = cx.paint();
    let (ground, ink) = match face {
        Face { off: true, .. } => (gpui::transparent_black(), paint.on_surface_disabled),
        Face {
            open: true,
            calm: true,
            ..
        } => (paint.state_hover, paint.on_surface_variant),
        Face { open: true, .. } => (paint.state_hover, paint.on_surface),
        Face { on: true, .. } => (paint.primary_container, paint.on_primary_container),
        _ => (gpui::transparent_black(), paint.on_surface_variant),
    };
    let own = ButtonCustomVariant::new(cx)
        .color(if face.lined {
            paint.line()
        } else {
            gpui::transparent_black()
        })
        .foreground(ink)
        .hover(paint.state_hover)
        .hover_foreground(if face.calm { ink } else { paint.on_surface })
        .active(paint.state_active);
    base_button(id)
        .custom(own)
        .rounded(px(4.))
        .font_weight(MEDIUM)
        .bg(ground)
        .text_color(ink)
        .p_0()
}
/// A button that is an icon alone.
pub(super) fn square_button(
    id: impl Into<ElementId>,
    size: f32,
    icon: Option<AnyElement>,
    face: Face,
    cx: &App,
) -> Button {
    quiet_button(id, face, cx).size(px(size)).children(icon)
}
/// The words on a button of the frame.
pub(super) fn words(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_size(px(13.))
        .line_height(px(18.))
        .child(text.into())
}

/// The file's mark on a tint of its color. The page draws it larger over an editor than the client's other tiles have it.
pub(crate) fn tile(name: &str, color: Hsla, size: f32, cx: &App) -> Div {
    if name.starts_with("file-") {
        return soft_tile(name, color, size, cx);
    }
    let paint = cx.paint();
    let (corner, sign) = match size {
        ..26. => (6., 16.),
        ..34. => (6., 20.),
        _ => (8., 24.),
    };
    let shade = if cx.global::<Look>().dark {
        gpui::white()
    } else {
        gpui::black()
    };
    row()
        .flex_none()
        .justify_center()
        .size(px(size))
        .rounded(px(corner))
        .bg(over(color, 0.14, paint.surface))
        .border_1()
        .border_color(color.opacity(0.16))
        .text_color(over(color, 0.82, shade))
        .child(symbol(name).size(px(sign)))
}

/// A field without a ground or a line: what it stands in has them.
pub(crate) fn bare(field: &Entity<InputState>, size: f32, line: f32) -> Input {
    Styled::h(Input::new(field), px(line))
        .appearance(false)
        .p_0()
        .text_size(px(size))
        .line_height(px(line))
}

/// What the frame opens over the document.
pub(super) fn popup(cx: &App) -> Div {
    let paint = cx.paint();
    let ground = if cx.global::<Look>().dark {
        paint.surface_container_high
    } else {
        paint.surface
    };
    let shadow = |y: f32, share: f32, blur: f32| {
        // Half of what the page says: it means where the shadow ends, and the framework how it fades.
        BoxShadow::new(px(0.), px(y), gpui::black().opacity(share)).blur_radius(px(blur / 2.))
    };
    column()
        .relative()
        .occlude()
        .rounded(px(8.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(ground)
        .shadow(vec![shadow(4., 0.24, 12.), shadow(0., 0.12, 1.)])
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(paint.on_surface)
}
/// The same for one whose place a press beside it must know.
pub(super) fn popup_at(lies: &Lies, cx: &App) -> Div {
    popup(cx).child(super::lies_here(lies))
}

/// The colors of a line in a list: of its name, its icon and what stands at its end.
pub(super) struct Inks {
    pub name: Hsla,
    pub icon: Hsla,
    pub end: Hsla,
}
pub(super) fn inks(chosen: bool, off: bool, cx: &App) -> Inks {
    let paint = cx.paint();
    if chosen && !off {
        let ink = paint.on_primary;
        return Inks {
            name: ink,
            icon: ink,
            end: ink,
        };
    }
    Inks {
        name: if off {
            paint.on_surface_disabled
        } else {
            paint.on_surface
        },
        icon: paint.on_surface_variant,
        end: paint.on_surface_muted,
    }
}
/// A line of a list, over its whole width, in the color of what is chosen while it is.
pub(super) fn line(id: impl Into<ElementId>, chosen: bool, off: bool, cx: &App) -> Stateful<Div> {
    row()
        .id(id)
        .relative()
        .flex_none()
        .min_h(px(30.))
        .text_color(inks(chosen, off, cx).name)
        .when(chosen && !off, |line| line.bg(cx.paint().primary))
}

thread_local! {
    /// How wide each letter is, by its size and its weight.
    static LETTERS: RefCell<HashMap<(char, u32, u32), f32>> = RefCell::default();
}
/// How wide a text of the frame is drawn, to know how much has room.
pub(super) fn wide(text: &str, size: f32, weight: FontWeight, cx: &App) -> f32 {
    let system = cx.text_system();
    let font = Font {
        weight,
        ..gpui::font(cx.theme().font_family.clone())
    };
    let font = system.resolve_font(&font);
    LETTERS.with_borrow_mut(|letters| {
        text.chars()
            .map(|letter| {
                let key = (letter, size.to_bits(), weight.0.to_bits());
                *letters
                    .entry(key)
                    .or_insert_with(|| f32::from(system.layout_width(font, px(size), letter)))
            })
            .sum()
    })
}
