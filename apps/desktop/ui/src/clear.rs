//! Where a notice that comes by itself stands: at one place at the lower right of the window, whatever is open there. It
//! only goes up where it would lie over the field of a conversation, the bar of a call or the answers to a request,
//! which somebody may be about to press. What must stay free says so with [`foot`] as its child, and has to be
//! `.relative()`.

use crate::sides;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Global, IntoElement, Pixels, Size, Styled, Window,
    WindowId, canvas, point, px, size,
};
use std::{cell::RefCell, rc::Rc};

/// How far it stays from the lower edge and from the right, from what it keeps clear of, and how wide it is, as on the
/// page.
const FOOT: f32 = 144.;
const EDGE: f32 = 16.;
const APART: f32 = 12.;
const WIDE: f32 = 384.;

/// What has to stay free in a window, as it was said while the window was drawn, as long as a card needs to know it.
#[derive(Default)]
struct Marks {
    window: Option<WindowId>,
    parts: Vec<Bounds<Pixels>>,
}
#[derive(Clone, Default)]
struct Kept(Rc<RefCell<Marks>>);
impl Global for Kept {}

/// The field of a conversation, the bar of a call, or what is asked and how it is answered.
pub fn foot() -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let Some(kept) = cx.try_global::<Kept>() else {
                return;
            };
            let mut marks = kept.0.borrow_mut();
            let seen = window.content_mask().bounds.intersects(&bounds);
            if seen && marks.window == Some(window.window_handle().window_id()) {
                marks.parts.push(bounds);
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
            let wide = px(WIDE).min(room.width - px(2. * EDGE));
            let most = size(AvailableSpace::Definite(wide), AvailableSpace::MinContent);
            let high = card.layout_as_root(most, window, cx).height;
            let at = place(
                &kept.0.borrow().parts,
                room,
                size(wide, high),
                sides::from_the_right(),
            );
            card.prepaint_at(at.origin, window, cx);
            card
        },
        |_, mut card, window, cx| card.paint(window, cx),
    );
    Some(placed.absolute().inset_0())
}

/// Where a card of that size stands. One that is too high for the window keeps its head in it.
fn place(
    parts: &[Bounds<Pixels>],
    room: Size<Pixels>,
    card: Size<Pixels>,
    from_the_right: bool,
) -> Bounds<Pixels> {
    let left = match from_the_right {
        false => room.width - px(EDGE) - card.width,
        true => px(EDGE),
    };
    let at = |foot: Pixels| {
        let high = card.height.min(room.height - foot - px(EDGE));
        let top = room.height - foot - high;
        Bounds::new(point(left, top), size(card.width, high))
    };
    let most = room.height - px(FOOT);
    let mut foot = px(FOOT).min(most);
    // Over one of them it may lie over the next.
    while foot < most {
        let mut near = at(foot);
        near.size.height += px(APART);
        let Some(top) = parts
            .iter()
            .filter(|part| part.intersects(&near))
            .map(|part| part.top())
            .reduce(Pixels::min)
        else {
            break;
        };
        foot = (room.height - top + px(APART)).max(foot + px(1.)).min(most);
    }
    at(foot)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Size<Pixels> = size(px(1440.), px(900.));
    fn part(left: f32, top: f32, wide: f32, high: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(left), px(top)), size(px(wide), px(high)))
    }
    fn at(parts: &[Bounds<Pixels>]) -> Bounds<Pixels> {
        place(parts, ROOM, size(px(384.), px(200.)), false)
    }

    #[test]
    fn a_notice_has_one_place() {
        let rest = part(1040., 556., 384., 200.);
        assert_eq!(at(&[]), rest);
        // Neither a field of one line, nor what is beside it or above it, moves it.
        assert_eq!(at(&[part(600., 790., 820., 60.)]), rest);
        assert_eq!(at(&[part(300., 500., 700., 300.)]), rest);
        assert_eq!(at(&[part(600., 200., 820., 160.)]), rest);
        // Where one reads from the right it has the other corner.
        let turned = place(&[], ROOM, size(px(384.), px(200.)), true);
        assert_eq!(turned.origin, point(px(16.), px(556.)));
    }

    #[test]
    fn a_notice_covers_no_field_and_no_answer() {
        assert_eq!(at(&[part(600., 600., 820., 250.)]).bottom(), px(588.));
        // Over a field of many lines it would lie over the draft above that.
        let both = [part(600., 600., 820., 250.), part(1000., 420., 400., 160.)];
        assert_eq!(at(&both).bottom(), px(408.));
        // It stays in the window, whatever is asked, and with its head.
        let whole = at(&[part(600., 20., 820., 860.)]);
        assert_eq!((whole.top(), whole.bottom()), (px(16.), px(144.)));
        let low = place(
            &[],
            size(px(800.), px(260.)),
            size(px(384.), px(400.)),
            false,
        );
        assert_eq!((low.top(), low.bottom()), (px(16.), px(144.)));
    }
}
