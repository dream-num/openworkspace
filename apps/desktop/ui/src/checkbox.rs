//! A box that is ticked beside others, as the page draws it: 18 px with a round tick. The components' is smaller and
//! has another sign. What a click and the keys do is the components' own.

use crate::{look::Paints, sides::Sides, written};
use gpui::{
    AnyElement, App, BoxShadow, ElementId, Hsla, InteractiveElement, Interactivity, IntoElement,
    MouseButton, ParentElement, PathBuilder, RenderOnce, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, canvas, div, point, prelude::*, px,
};
use gpui_base::{Checkbox as Base, CheckboxState};
use gpui_component::Disableable;
use std::rc::Rc;

/// The box and the sign in it, as `--ow-control-size-checkbox` of the page has them.
const BOX: f32 = 18.;
const SIGN: f32 = 12.;
/// What of its color is left of one that cannot be ticked.
const OFF: f32 = 0.38;
/// The tick and the line of what is ticked in part, in the page's measures of eighteen.
const TICK: [(f32, f32); 3] = [(3.5, 9.5), (7.2, 13.2), (14.5, 5.)];
const PART: [(f32, f32); 2] = [(4., 9.), (14., 9.)];
const LINE: f32 = 2.4;

type Changed = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Checkbox {
    base: Base,
    style: StyleRefinement,
    label: Option<SharedString>,
    said: Option<SharedString>,
    under: Vec<AnyElement>,
    checked: bool,
    partly: bool,
    disabled: bool,
    tab_stop: bool,
    on_change: Option<Changed>,
}
impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: Base::new(id),
            style: StyleRefinement::default(),
            label: None,
            said: None,
            under: vec![],
            checked: false,
            partly: false,
            disabled: false,
            tab_stop: true,
            on_change: None,
        }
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
    /// Some of what it stands for is ticked. A click then ticks all of it.
    pub fn indeterminate(mut self, partly: bool) -> Self {
        self.partly = partly;
        self
    }
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
    pub fn on_change(mut self, then: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(then));
        self
    }
    pub fn on_click(self, then: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(then)
    }
}
impl Disableable for Checkbox {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl InteractiveElement for Checkbox {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}
impl StatefulInteractiveElement for Checkbox {}
impl ParentElement for Checkbox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.under.extend(elements);
    }
}

fn sign(way: &'static [(f32, f32)], color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let part = bounds.size.width / BOX;
            let mut line = PathBuilder::stroke(part * LINE);
            for (at, (x, y)) in way.iter().enumerate() {
                let to = bounds.origin + point(part * *x, part * *y);
                if at == 0 {
                    line.move_to(to);
                } else {
                    line.line_to(to);
                }
            }
            if let Ok(line) = line.build() {
                window.paint_path(line, color);
            }
        },
    )
    .size(px(SIGN))
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let around =
            |spread: f32, color| BoxShadow::new(px(0.), px(0.), color).spread_radius(px(spread));
        // The keyboard's ring keeps its distance, as it does around every other control.
        let focus = vec![around(4., paint.focus_ring), around(2., paint.surface)];
        let state = match (self.partly, self.checked) {
            (true, _) => CheckboxState::Indeterminate,
            (_, true) => CheckboxState::Checked,
            _ => CheckboxState::Unchecked,
        };
        let square = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(BOX))
            .rounded(px(4.))
            .map(|square| match state {
                CheckboxState::Unchecked => square
                    .border_1()
                    .border_color(paint.outline)
                    .bg(paint.surface),
                CheckboxState::Checked => {
                    let tick = sign(&TICK, paint.on_primary);
                    square.bg(paint.primary).child(tick)
                }
                CheckboxState::Indeterminate => {
                    let part = sign(&PART, paint.on_primary);
                    square.bg(paint.primary).child(part)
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
                .line_height(px(BOX))
                .children(label.map(|label| div().w_full().says(label)))
                .children(self.under)
        });
        let mut base = self.base;
        *base.style() = self.style;
        base.state(state)
            .disabled(disabled)
            .tab_stop(self.tab_stop)
            .when_some(said, |base, said| base.accessibility_label(said))
            .along()
            .items_start()
            .gap(px(8.))
            .rounded(px(4.))
            .when(!disabled, |base| base.cursor_pointer())
            .when(disabled, |base| base.opacity(OFF))
            .focus_visible(move |base| base.shadow(focus))
            .child(square)
            .children(words)
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .when_some(self.on_change, |base, then| {
                base.on_change(move |next, _, window, cx| {
                    window.prevent_default();
                    written::chose(window, cx);
                    then(&(next == CheckboxState::Checked), window, cx);
                })
            })
    }
}
