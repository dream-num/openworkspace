//! Where a notice that comes by itself stands: at the lower right of the window, over the field of a conversation, the
//! bar of a call and the answers to a request, which it must never cover, and left of a panel at the right. What must
//! stay free says so with [`foot`], [`side`] or [`beside`] as its child, and has to be `.relative()`.

use crate::sides;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Global, IntoElement, Pixels, Size, Styled, Window,
    WindowId, canvas, point, px, size,
};
use std::{cell::RefCell, rc::Rc};

/// The least that is free under it and at its right, how far it stays from what it keeps clear of, and what is left of
/// the window over it, as on the page.
const FOOT: f32 = 144.;
const EDGE: f32 = 16.;
const APART: f32 = 12.;
const WIDE: f32 = 384.;

/// What stays free.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Something to write or to press at the foot of the content.
    Foot,
    /// A panel of an app at the right of its content.
    Side,
    /// The panel of the assistant beside every app.
    Beside,
}
/// What the parts of a window said while it was drawn, as long as a card needs to know it.
#[derive(Default)]
struct Marks {
    window: Option<WindowId>,
    parts: Vec<(Part, Bounds<Pixels>)>,
}
#[derive(Clone, Default)]
struct Kept(Rc<RefCell<Marks>>);
impl Global for Kept {}

/// The field of a conversation, the bar of a call, or what is asked and how it is answered.
pub fn foot() -> impl IntoElement {
    mark(Part::Foot)
}
/// A panel at the right of an app's content.
pub fn side() -> impl IntoElement {
    mark(Part::Side)
}
/// The panel that stands beside every app.
pub fn beside() -> impl IntoElement {
    mark(Part::Beside)
}
fn mark(part: Part) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let Some(kept) = cx.try_global::<Kept>() else {
                return;
            };
            let mut marks = kept.0.borrow_mut();
            let seen = window.content_mask().bounds.intersects(&bounds);
            if seen && marks.window == Some(window.window_handle().window_id()) {
                marks.parts.push((part, bounds));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// The card at its place in the window, over all that was drawn before it. `None` when there is none to show: then
/// nothing is kept in mind.
pub fn over(card: Option<AnyElement>, window: &Window, cx: &mut App) -> Option<impl IntoElement> {
    let kept = cx.default_global::<Kept>().clone();
    *kept.0.borrow_mut() = Marks {
        window: card.is_some().then(|| window.window_handle().window_id()),
        parts: vec![],
    };
    let mut card = card?;
    let placed = canvas(
        move |_, window, cx| {
            let room = window.viewport_size();
            let (right, bottom) = place(&kept.0.borrow().parts, room);
            let wide = px(WIDE).min(room.width - px(2. * EDGE));
            let high = room.height - bottom - px(EDGE);
            let most = size(AvailableSpace::Definite(wide), AvailableSpace::MinContent);
            let drawn = card.layout_as_root(most, window, cx);
            let left = match sides::from_the_right() {
                false => room.width - right - wide,
                true => right,
            };
            let top = room.height - bottom - drawn.height.min(high);
            card.prepaint_at(point(left, top), window, cx);
            card
        },
        |_, mut card, window, cx| card.paint(window, cx),
    );
    Some(placed.absolute().inset_0())
}

/// How far the card stands from the right and from the lower edge of the window.
fn place(parts: &[(Part, Bounds<Pixels>)], room: Size<Pixels>) -> (Pixels, Pixels) {
    let of = |part| parts.iter().filter(move |(one, _)| *one == part);
    let foot = of(Part::Foot).map(|(_, at)| room.height - at.top());
    let foot = foot.fold(px(0.), Pixels::max) + px(APART);
    let foot = foot.min(room.height - px(FOOT)).max(px(FOOT));
    // The assistant's panel counts before one of the app under it.
    let part = if of(Part::Beside).next().is_some() {
        Part::Beside
    } else {
        Part::Side
    };
    // Of two beside each other it stands at the last, as a thread beside a conversation is.
    let side = of(part)
        .next_back()
        .map(|(_, at)| match sides::from_the_right() {
            false => room.width - at.left(),
            true => at.right(),
        });
    let side = side.unwrap_or_default() + px(EDGE);
    let side = side.min(room.width - px(WIDE + EDGE)).max(px(EDGE));
    (side, foot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(part: Part, left: f32, top: f32) -> (Part, Bounds<Pixels>) {
        let area = size(px(200.), px(60.));
        (part, Bounds::new(point(px(left), px(top)), area))
    }

    #[test]
    fn a_notice_covers_no_field_and_no_answer() {
        let room = size(px(1440.), px(900.));
        let at = |parts: &[_]| place(parts, room);
        assert_eq!(at(&[]), (px(16.), px(144.)));
        // A field of one line is lower than that, one of many is not.
        assert_eq!(at(&[part(Part::Foot, 600., 800.)]).1, px(144.));
        assert_eq!(at(&[part(Part::Foot, 600., 600.)]).1, px(312.));
        // It stays in the window, whatever is asked.
        assert_eq!(at(&[part(Part::Foot, 600., 20.)]).1, px(756.));
    }

    #[test]
    fn a_notice_stands_left_of_a_panel() {
        let room = size(px(1440.), px(900.));
        let (app, own) = (part(Part::Side, 1000., 52.), part(Part::Beside, 1080., 52.));
        assert_eq!(place(&[app], room).0, px(456.));
        assert_eq!(place(&[app, own], room).0, px(376.));
        assert_eq!(place(&[own, app], room).0, px(376.));
        let beside = part(Part::Side, 500., 52.);
        assert_eq!(place(&[beside, app], room).0, px(456.));
        let narrow = size(px(800.), px(600.));
        assert_eq!(place(&[part(Part::Side, 200., 52.)], narrow).0, px(400.));
    }
}
