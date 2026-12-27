//! What stays in view while the page scrolls past what it stands beside, as the page's `position: sticky`.

use gpui::{
    AnyElement, App, Bounds, Display, Element, ElementId, FlexDirection, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, ScrollEvent, ScrollHandle, Style, Window,
    point, px, relative,
};

/// Stands at the top of its place, and moves down in it as far as the page was scrolled.
pub struct Stuck {
    child: AnyElement,
    within: ScrollHandle,
}
/// How far from the top of what scrolls it stays.
const TOP: f32 = 12.;

pub fn stuck(child: impl IntoElement, within: &ScrollHandle) -> Stuck {
    Stuck {
        child: child.into_any_element(),
        within: within.clone(),
    }
}
/// For what stands around a pane that scrolls in a page that does: the page stays where it is until the pane is at its
/// end, as in a browser. The framework alone moves both at once.
pub fn scrolls_alone(pane: ScrollHandle) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let by = event.delta.pixel_delta(window.line_height()).y;
        if went(pane.offset().y - by, pane.max_offset().y, by) {
            cx.stop_propagation();
        }
    }
}
/// Whether a pane that stood at `from`, which is nothing at its top and less below, could go this far on.
fn went(from: Pixels, most: Pixels, by: Pixels) -> bool {
    let left = if by > px(0.) { -from } else { most + from };
    by != px(0.) && left > px(1.)
}
/// How far down a thing goes in a place that is higher than it.
fn down(top: Pixels, room: Pixels, view: Pixels) -> Pixels {
    (view + px(TOP) - top).min(room).max(px(0.))
}

impl Element for Stuck {
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LayoutId) {
        let child = self.child.request_layout(window, cx);
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            ..Style::default()
        };
        style.size.width = relative(1.).into();
        (window.request_layout(style, [child], cx), child)
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let own = window.layout_bounds(*child);
        let room = bounds.size.height - own.size.height;
        let down = down(bounds.top(), room, self.within.bounds().top());
        window.with_element_offset(point(px(0.), down), |window| {
            self.child.prepaint(window, cx);
        });
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_the_page_and_stays_in_its_place() {
        let at = |top: f32| down(px(top), px(300.), px(100.));
        assert_eq!(at(400.), px(0.));
        assert_eq!(at(0.), px(112.));
        assert_eq!(at(-900.), px(300.));
        assert_eq!(down(px(0.), px(-20.), px(100.)), px(0.));
    }

    #[test]
    fn the_page_goes_on_where_the_pane_ends() {
        let went = |from: f32, by: f32| went(px(from), px(400.), px(by));
        assert!(went(0., -30.) && went(-100., 30.) && went(-100., -30.));
        assert!(!went(0., 30.) && !went(-400., -30.) && !went(-100., 0.));
    }
}
