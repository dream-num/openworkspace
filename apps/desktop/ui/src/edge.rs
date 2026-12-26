//! The edge between two things that stand side by side: whoever drags it shares their room another way. It can be moved
//! with the arrows as well, and two clicks or Enter take it back to where it was at first. How far it goes says
//! [`Limits`]. The page's is `platform/client-core/src/ui/Splitter.tsx`.

use crate::{
    Words,
    parts::{Pressed, row},
};
use gpui::{
    App, AppContext, ClickEvent, EmptyView, Hsla, KeyDownEvent, Orientation, Pixels, Role,
    SharedString, Stateful, div, prelude::*, px,
};
use gpui_component::tooltip::Tooltip;

/// How wide an edge is where one takes it. Half of it lies on either side of the line it stands on.
pub const GRIP: f32 = 8.;
/// How far one press of an arrow moves it.
const STEP: f32 = 16.;

/// How narrow and how wide something can be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub least: Pixels,
    pub most: Pixels,
}
impl Limits {
    /// Where there is less room than its least, the least counts.
    pub fn new(least: f32, most: Pixels) -> Self {
        let least = px(least);
        Self {
            least,
            most: most.max(least),
        }
    }
    pub fn hold(self, wide: Pixels) -> Pixels {
        wide.clamp(self.least, self.most)
    }
    /// How wide a press of a key makes what is `wide` now. None for a key that has another meaning.
    pub fn keyed(self, key: &str, wide: Pixels, side: Side) -> Option<Pixels> {
        let grows = match side {
            Side::Before => STEP,
            Side::After => -STEP,
        };
        let wide = match key {
            "right" => wide + px(grows),
            "left" => wide - px(grows),
            "home" => self.least,
            "end" => self.most,
            _ => return None,
        };
        Some(self.hold(wide))
    }
}

/// On which side of its edge that stands whose width it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// What became of an edge without the pointer dragging it.
pub enum Moved {
    To(Pixels),
    /// Back to how it was before anyone drew it.
    Back,
}

/// An edge at the place its owner gives it with `left` or `right`. Whoever holds both sides hears of `drag` while it is
/// dragged (`on_drag_move`), and when it was let go (`on_drop`). `ink` is the line under the pointer.
pub fn edge<T: 'static>(
    id: &'static str,
    label: SharedString,
    (wide, limits, side): (Pixels, Limits, Side),
    ink: Hsla,
    drag: T,
    moved: impl Fn(Moved, &mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<gpui::Div> {
    let hint = cx.text("ui.resize");
    let moved = std::rc::Rc::new(moved);
    let clicked = moved.clone();
    row()
        .id(id)
        .role(Role::Splitter)
        .aria_label(label)
        .aria_orientation(Orientation::Vertical)
        .aria_numeric_value(f32::from(wide).round().into())
        .aria_min_numeric_value(f32::from(limits.least).round().into())
        .aria_max_numeric_value(f32::from(limits.most).round().into())
        .group(id)
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(GRIP))
        .justify_center()
        .pressed(ink)
        .cursor_col_resize()
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .child(
            div()
                .h_full()
                .w(px(2.))
                .group_hover(id, move |line| line.bg(ink))
                .group_drag_over::<T>(id, move |line| line.bg(ink)),
        )
        // The bar of a list that scrolls lies under half of it, and would take the press as well.
        .block_mouse_except_scroll()
        .on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
        .on_click(move |click: &ClickEvent, window, cx| {
            if click.click_count() == 2 {
                clicked(Moved::Back, window, cx);
            }
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            let to = match key {
                "enter" => Some(Moved::Back),
                key => limits.keyed(key, wide, side).map(Moved::To),
            };
            if let Some(to) = to {
                cx.stop_propagation();
                moved(to, window, cx);
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_stays_between_its_limits() {
        let limits = Limits::new(320., px(500.));
        assert_eq!(limits.hold(px(100.)), px(320.));
        assert_eq!(limits.hold(px(400.)), px(400.));
        assert_eq!(limits.hold(px(900.)), px(500.));
        // With too little room for it, it keeps its least.
        assert_eq!(Limits::new(320., px(90.)).hold(px(400.)), px(320.));
    }

    #[test]
    fn the_arrows_move_the_edge_and_not_the_width() {
        let limits = Limits::new(320., px(500.));
        let keyed = |key, side| limits.keyed(key, px(400.), side);
        assert_eq!(keyed("right", Side::Before), Some(px(416.)));
        assert_eq!(keyed("right", Side::After), Some(px(384.)));
        assert_eq!(keyed("left", Side::After), Some(px(416.)));
        assert_eq!(keyed("home", Side::After), Some(px(320.)));
        assert_eq!(keyed("end", Side::Before), Some(px(500.)));
        assert_eq!(keyed("tab", Side::Before), None);
        assert_eq!(
            limits.keyed("right", px(495.), Side::Before),
            Some(px(500.))
        );
    }
}
