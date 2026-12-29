//! Which side a line begins on. Arabic and Persian read from the right, and the page turns its arrangement around for
//! them: the list is at the right, a row begins there, and the arrow back points the other way.
//!
//! GPUI has no direction of layout, so whoever draws says "at the beginning" and "at the end" and not "left" and
//! "right". `parts::row` begins on the right side by itself. What is a place on a scale and is found again under the
//! pointer, as the hours of a week or a drawing, is made while [`fixed`] is held, and nothing in it is turned around.

use crate::flow;
use gpui::{
    AbsoluteLength, AlignItems, AlignSelf, App, Bounds, DefiniteLength, Div, FlexDirection,
    InteractiveElement, IntoElement, JustifyContent, Length, ParentElement, Pixels, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, point, px,
};
use std::cell::Cell;

thread_local! {
    static FROM_THE_RIGHT: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is drawn now begins at the right.
pub fn from_the_right() -> bool {
    FROM_THE_RIGHT.get()
}

/// Turns the arrangement for a language, that of the components too.
pub(crate) fn turn(from_the_right: bool, cx: &mut App) {
    use gpui_base::LayoutDirection::{Ltr, Rtl};
    FROM_THE_RIGHT.set(from_the_right);
    // Without a word they would take the direction of the computer's language, whichever the client speaks.
    if from_the_right { Rtl } else { Ltr }.set_global(cx);
}

/// While it is held, what is made is arranged as in a language from the left, whatever is spoken.
#[must_use = "it holds until it is dropped"]
pub struct Fixed(bool);
pub fn fixed() -> Fixed {
    Fixed(FROM_THE_RIGHT.replace(false))
}
impl Drop for Fixed {
    fn drop(&mut self) {
        FROM_THE_RIGHT.set(self.0);
    }
}

/// How far a place of the window is from the side of something on which its lines begin, as under a pointer.
pub fn after_start(at: Pixels, bounds: Bounds<Pixels>) -> Pixels {
    match from_the_right() {
        false => at - bounds.left(),
        true => bounds.right() - at,
    }
}
pub fn before_end(at: Pixels, bounds: Bounds<Pixels>) -> Pixels {
    bounds.size.width - after_start(at, bounds)
}

/// What an arrow key does, by its name in a language from the left: `right` leads on.
pub fn arrow(key: &str) -> &str {
    match key {
        "left" if from_the_right() => "right",
        "right" if from_the_right() => "left",
        key => key,
    }
}

/// The symbols that point along the line, with the one that points the other way.
const POINTING: [(&str, &str); 3] = [
    ("chevron_left", "chevron_right"),
    ("arrow_back", "arrow_forward"),
    ("arrow_left", "arrow_right"),
];
/// The symbol that says the same where one reads from the other side.
pub(crate) fn pointing(name: &str) -> &str {
    if !from_the_right() {
        return name;
    }
    let mut pairs = POINTING.iter();
    let turned = pairs.find_map(|(one, two)| match name {
        _ if name == *one => Some(*two),
        _ if name == *two => Some(*one),
        _ => None,
    });
    turned.unwrap_or(name)
}

macro_rules! sides {
    ($($(#[$doc:meta])* $name:ident($length:ty): $left:ident, $right:ident;)*) => {$(
        $(#[$doc])*
        fn $name(self, length: impl Clone + Into<$length>) -> Self {
            match from_the_right() {
                false => self.$left(length),
                true => self.$right(length),
            }
        }
    )*};
}
macro_rules! whole_sides {
    ($($(#[$doc:meta])* $name:ident: $left:ident, $right:ident;)*) => {$(
        $(#[$doc])*
        fn $name(self) -> Self {
            match from_the_right() {
                false => self.$left(),
                true => self.$right(),
            }
        }
    )*};
}

/// The tiles of a grid as it is filled, whose rows may begin at the right.
fn in_rows<T>(
    mut tiles: Vec<T>,
    columns: u16,
    from_the_right: bool,
    nothing: impl FnMut() -> T,
) -> Vec<T> {
    if from_the_right {
        let columns = usize::from(columns.max(1));
        let whole = tiles.len().next_multiple_of(columns);
        tiles.resize_with(whole, nothing);
        tiles.chunks_mut(columns).for_each(<[_]>::reverse);
    }
    tiles
}

/// A line that scrolls across, seen from where it begins. GPUI scrolls from the left alone, so one from the right is
/// shown from its end, and stays there when its room changes, until somebody scrolls.
pub fn across(id: &'static str, line: Div, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let turned = from_the_right();
    let handle = window.use_keyed_state((id, usize::from(turned)), cx, |_, _| ScrollHandle::new());
    let handle = handle.read(cx).clone();
    let (at, most) = (handle.offset(), handle.max_offset());
    if turned && at.x <= px(1.) - most.x {
        // The framework takes the furthest there is.
        handle.set_offset(point(Pixels::MIN, at.y));
    }
    div()
        .id(id)
        .flex()
        .track_scroll(&handle)
        .overflow_x_scroll()
        .child(line.along().flex_none().min_w_full())
}

/// `s` is the side on which a line begins and `e` the one on which it ends.
pub trait Sides: Styled + Sized {
    sides! {
        ps(DefiniteLength): pl, pr;
        pe(DefiniteLength): pr, pl;
        ms(Length): ml, mr;
        me(Length): mr, ml;
        /// So far from the beginning of what it stands in.
        starts_at(Length): left, right;
        ends_at(Length): right, left;
        border_s(AbsoluteLength): border_l, border_r;
        border_e(AbsoluteLength): border_r, border_l;
        rounded_s(AbsoluteLength): rounded_l, rounded_r;
        rounded_e(AbsoluteLength): rounded_r, rounded_l;
        rounded_ts(AbsoluteLength): rounded_tl, rounded_tr;
        rounded_te(AbsoluteLength): rounded_tr, rounded_tl;
        rounded_bs(AbsoluteLength): rounded_bl, rounded_br;
        rounded_be(AbsoluteLength): rounded_br, rounded_bl;
    }
    whole_sides! {
        ms_auto: ml_auto, mr_auto;
        me_auto: mr_auto, ml_auto;
        border_s_1: border_l_1, border_r_1;
        border_e_1: border_r_1, border_l_1;
        /// Words that begin where a line does, whatever they stand in.
        text_start: text_left, text_right;
        text_end: text_right, text_left;
    }
    /// Words that may take several lines. `child` draws them the same, but in Arabic with the last line first.
    fn says(self, words: impl Into<SharedString>) -> Self
    where
        Self: ParentElement,
    {
        let words = words.into();
        if flow::is_from_the_right(&words) {
            self.child(flow::flow(words))
        } else {
            self.child(words)
        }
    }
    /// Its parts stand one after the other along the line. `parts::row` does so by itself.
    fn along(self) -> Self {
        match from_the_right() {
            false => self.flex().flex_row(),
            true => self.flex().flex_row_reverse(),
        }
    }
    /// A line that scrolls keeps its first part at the left: GPUI scrolls from there, and what begins beyond it would
    /// never come into sight.
    fn in_order(mut self) -> Self {
        let direction = &mut self.style().flex_direction;
        if *direction == Some(FlexDirection::RowReverse) {
            *direction = Some(FlexDirection::Row);
        }
        self
    }
    /// The same with the last part first, for what was put in the other way around.
    fn against(self) -> Self {
        match from_the_right() {
            false => self.flex().flex_row_reverse(),
            true => self.flex().flex_row(),
        }
    }
    /// So many beside each other, row under row, and the first where a line begins: GPUI fills a grid from the left.
    fn tiles<E: IntoElement>(self, columns: u16, tiles: impl IntoIterator<Item = E>) -> Self
    where
        Self: ParentElement,
    {
        let tiles = tiles.into_iter().map(IntoElement::into_any_element);
        let grid = self.grid().grid_cols(columns);
        let nothing = || div().into_any_element();
        grid.children(in_rows(tiles.collect(), columns, from_the_right(), nothing))
    }
    /// Something in a column that is narrower than it stands where a line begins.
    fn narrower(self) -> Self {
        match from_the_right() {
            false => self,
            true => self.ml_auto(),
        }
    }
    fn at_start(self) -> Self {
        self.starts_at(px(0.))
    }
    fn at_end(self) -> Self {
        self.ends_at(px(0.))
    }
    /// A row whose parts stand at the end of it.
    fn justify_to_end(mut self) -> Self {
        self.style().justify_content = Some(JustifyContent::FlexEnd);
        self
    }
    /// The parts of a column that stand at the beginning of the line and are as wide as they are. In a row it says
    /// where they stand from top to bottom, which is the same in every language.
    fn items_to_start(self) -> Self {
        self.items_to(false)
    }
    fn items_to_end(self) -> Self {
        self.items_to(true)
    }
    /// Something in a column that stands at one end of the line and is as wide as it is.
    fn self_to_start(self) -> Self {
        self.self_to(from_the_right())
    }
    fn self_to_end(self) -> Self {
        self.self_to(!from_the_right())
    }
    #[doc(hidden)]
    fn self_to(mut self, end: bool) -> Self {
        self.style().align_self = Some(if end {
            AlignSelf::FlexEnd
        } else {
            AlignSelf::FlexStart
        });
        self
    }
    #[doc(hidden)]
    fn items_to(mut self, end: bool) -> Self {
        let style = self.style();
        let is_column = style.flex_direction == Some(FlexDirection::Column);
        let last = end != (is_column && from_the_right());
        style.align_items = Some(if last {
            AlignItems::FlexEnd
        } else {
            AlignItems::FlexStart
        });
        self
    }
}
impl<S: Styled> Sides for S {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::{column, row};
    use gpui::{Pixels, TestAppContext, point, size};

    #[gpui::test]
    fn a_language_from_the_right_turns_the_arrangement(cx: &mut TestAppContext) {
        cx.update(|cx| {
            turn(false, cx);
            let mut one = row().ps(px(4.)).justify_to_end();
            assert_eq!(one.style().flex_direction, Some(FlexDirection::Row));
            assert_eq!(one.style().padding.left, Some(px(4.).into()));
            let from_the_left = column().items_to_start().style().align_items;

            turn(true, cx);
            let mut one = row().ps(px(4.)).starts_at(px(2.));
            assert_eq!(one.style().flex_direction, Some(FlexDirection::RowReverse));
            assert_eq!(one.style().padding.right, Some(px(4.).into()));
            assert_eq!(one.style().inset.right, Some(px(2.).into()));
            assert_ne!(column().items_to_start().style().align_items, from_the_left);
            // From top to bottom nothing changes.
            assert_eq!(row().items_to_start().style().align_items, from_the_left);
            assert_eq!(
                row().in_order().style().flex_direction,
                Some(FlexDirection::Row)
            );
            assert_eq!(pointing("chevron_right"), "chevron_left");
            assert_eq!(pointing("send"), "send");
            assert_eq!([arrow("left"), arrow("up")], ["right", "up"]);

            // What stands on a scale is drawn from the left, and what comes after it is turned again.
            {
                let _fixed = fixed();
                assert_eq!(row().style().flex_direction, Some(FlexDirection::Row));
                assert_eq!(pointing("chevron_right"), "chevron_right");
            }
            assert!(from_the_right());
            turn(false, cx);
        });
    }

    #[test]
    fn a_grid_is_filled_from_where_the_line_begins() {
        let filled = |right| in_rows(vec![1, 2, 3, 4, 5], 3, right, || 0);
        assert_eq!(filled(false), [1, 2, 3, 4, 5]);
        assert_eq!(filled(true), [3, 2, 1, 0, 5, 4]);
    }

    #[test]
    fn a_symbol_that_points_has_the_other() {
        use gpui::AssetSource;
        for (one, two) in POINTING {
            for name in [one, two] {
                let path = format!("symbols/{name}.svg");
                assert!(crate::assets::Assets.load(&path).unwrap().is_some());
            }
        }
    }

    #[gpui::test]
    fn a_place_is_found_from_where_the_line_begins(cx: &mut TestAppContext) {
        let place = Bounds::new(point(px(100.), px(0.)), size(px(300.), px(20.)));
        let both = |at: Pixels| (after_start(at, place), before_end(at, place));
        cx.update(|cx| {
            assert_eq!(both(px(150.)), (px(50.), px(250.)));
            turn(true, cx);
            assert_eq!(both(px(150.)), (px(250.), px(50.)));
            turn(false, cx);
        });
    }
}
