//! One of several, as the page draws it: a ring that is filled around its middle. The components draw a check, which
//! is the sign of a box that is ticked beside others. What a click and the keys do is the components' own.

use crate::{look::Paints, sides::Sides, written};
use gpui::{
    AnyElement, App, Axis, BoxShadow, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use gpui_base::{Radio as Base, RadioGroup as BaseGroup};
use std::rc::Rc;

/// The ring and its middle, as `--ow-control-size-radio` of the page has them.
const RING: f32 = 18.;
const MIDDLE: f32 = 8.;
/// What of its color is left of one that cannot be chosen.
const OFF: f32 = 0.38;

type Chosen = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ChosenAt = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Radio {
    base: Base,
    style: StyleRefinement,
    label: Option<SharedString>,
    said: Option<SharedString>,
    under: Vec<AnyElement>,
    checked: bool,
    disabled: bool,
    ring: f32,
    on_click: Option<Chosen>,
}
impl Radio {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: Base::new(id),
            style: StyleRefinement::default(),
            label: None,
            said: None,
            under: vec![],
            checked: false,
            disabled: false,
            ring: RING,
            on_click: None,
        }
    }
    /// Where the page draws it in a size of its own.
    pub fn ring(mut self, size: f32) -> Self {
        self.ring = size;
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// What is read aloud, where that is not its label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.said = Some(label.into());
        self
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, then: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(then));
        self
    }
    pub fn on_change(self, then: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click(then)
    }
}
impl Styled for Radio {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl InteractiveElement for Radio {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}
impl ParentElement for Radio {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.under.extend(elements);
    }
}
impl RenderOnce for Radio {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let around =
            |spread: f32, color| BoxShadow::new(px(0.), px(0.), color).spread_radius(px(spread));
        // The keyboard's ring keeps its distance, as it does around every other control.
        let focus = vec![around(4., paint.focus_ring), around(2., paint.surface)];
        let ring = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(self.ring))
            .rounded_full()
            .map(|ring| {
                if self.checked {
                    ring.bg(paint.primary)
                        .child(div().size(px(MIDDLE)).rounded_full().bg(paint.on_primary))
                } else {
                    ring.border_1().border_color(paint.outline)
                }
            });
        let (label, disabled) = (self.label, self.disabled);
        let said = self.said.or_else(|| label.clone());
        let words = (label.is_some() || !self.under.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .line_height(px(RING))
                .children(label.map(|label| div().w_full().says(label)))
                .children(self.under)
        });
        let mut base = self.base;
        *base.style() = self.style;
        base.checked(self.checked)
            .disabled(disabled)
            .when_some(said, |base, said| base.accessibility_label(said))
            .along()
            .items_start()
            .gap(px(8.))
            .rounded(px(4.))
            .when(!disabled, |base| base.cursor_pointer())
            .when(disabled, |base| base.opacity(OFF))
            .focus_visible(move |base| base.shadow(focus))
            .child(ring)
            .children(words)
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .when_some(self.on_click, |base, then| {
                base.on_change(move |next, _, window, cx| {
                    window.prevent_default();
                    written::chose(window, cx);
                    then(&next, window, cx);
                })
            })
    }
}

/// Those among which one is chosen: the arrow keys go from one to the next.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    style: StyleRefinement,
    radios: Vec<Radio>,
    axis: Axis,
    chosen: Option<usize>,
    disabled: bool,
    on_click: Option<ChosenAt>,
}
impl RadioGroup {
    pub fn vertical(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            radios: vec![],
            axis: Axis::Vertical,
            chosen: None,
            disabled: false,
            on_click: None,
        }
    }
    pub fn horizontal(id: impl Into<ElementId>) -> Self {
        Self {
            axis: Axis::Horizontal,
            ..Self::vertical(id)
        }
    }
    pub fn selected_index(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn child(mut self, one: Radio) -> Self {
        self.radios.push(one);
        self
    }
    pub fn children(mut self, some: impl IntoIterator<Item = Radio>) -> Self {
        self.radios.extend(some);
        self
    }
    pub fn on_click(mut self, then: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(then));
        self
    }
}
impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for RadioGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let count = self.radios.len();
        let mut base = BaseGroup::new(self.id).axis(self.axis);
        *base.style() = self.style;
        let base = match self.axis {
            Axis::Vertical => base.flex().flex_col(),
            Axis::Horizontal => base.along().items_center().flex_wrap(),
        };
        base.gap(px(12.))
            .children(self.radios.into_iter().enumerate().map(|(at, mut one)| {
                one.base = one.base.set_position(at + 1, count);
                let one = one.checked(self.chosen == Some(at));
                let off = self.disabled || one.disabled;
                let one = one.disabled(off);
                match self.on_click.clone() {
                    Some(then) => one.on_click(move |_, window, cx| then(&at, window, cx)),
                    None => one,
                }
            }))
    }
}
