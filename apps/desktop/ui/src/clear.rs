//! A floating notice stays at the lower right of the window, over any open panel.
//! Only a conversation composer that grows into its space can raise it.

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
const APART: f32 = 4.;
const WIDE: f32 = 384.;

/// Visible composers in the window being drawn while a notice is open.
#[derive(Default)]
struct Marks {
    window: Option<WindowId>,
    composers: Vec<Bounds<Pixels>>,
}
#[derive(Clone, Default)]
struct Kept(Rc<RefCell<Marks>>);
impl Global for Kept {}

/// Place inside the composer's `.relative()` frame so nearby requests cannot move the notice.
pub fn composer() -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let Some(kept) = cx.try_global::<Kept>() else {
                return;
            };
            let mut marks = kept.0.borrow_mut();
            let seen = window.content_mask().bounds.intersects(&bounds);
            if seen && marks.window == Some(window.window_handle().window_id()) {
                marks.composers.push(bounds);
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
        composers: vec![],
    };
    let mut card = card?;
    let placed = canvas(
        move |_, window, cx| {
            let room = window.viewport_size();
            let wide = px(WIDE).min(room.width - px(2. * EDGE));
            let most = size(AvailableSpace::Definite(wide), AvailableSpace::MinContent);
            let high = card.layout_as_root(most, window, cx).height;
            let at = place(
                &kept.0.borrow().composers,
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
    composers: &[Bounds<Pixels>],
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
    let mut near = at(px(FOOT).min(most));
    near.size.height += px(APART);
    let foot = composers
        .iter()
        .filter(|field| field.intersects(&near))
        .map(|field| room.height - field.top() + px(APART))
        .fold(px(FOOT), Pixels::max);
    at(foot.min(most))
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
        assert_eq!(at(&[part(1096., 764., 328., 88.)]), rest);
        assert_eq!(at(&[part(1092., 760., 328., 88.)]), rest);
        assert_eq!(at(&[part(300., 500., 700., 300.)]), rest);
        assert_eq!(at(&[part(600., 200., 820., 160.)]), rest);
        // Where one reads from the right it has the other corner.
        let turned = place(&[], ROOM, size(px(384.), px(200.)), true);
        assert_eq!(turned.origin, point(px(16.), px(556.)));
    }

    #[test]
    fn a_notice_rises_only_for_composers_in_its_corner() {
        assert_eq!(at(&[part(600., 600., 820., 250.)]).bottom(), px(596.));
        // A taller Chat field beside the assistant cannot push the card above the assistant's field.
        let both = [part(300., 520., 720., 330.), part(1080., 680., 340., 172.)];
        assert_eq!(at(&both).bottom(), px(676.));
        // The card keeps its head in the window even with very little room.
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
