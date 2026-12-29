//! What is on or off at once, without a button that saves it. The page's: a line around it while it is off, green while
//! it is on, and a knob whose color goes with either.

use crate::{Paints, look::over, sides::Sides};
use gpui::{
    App, BoxShadow, ElementId, IntoElement, RenderOnce, SharedString, StyleRefinement, Window, div,
    prelude::*, px,
};
use gpui_base::spring;
use gpui_component::{ActiveTheme, Disableable, StyledExt};
use std::rc::Rc;

type Changed = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    style: StyleRefinement,
    on: bool,
    off_limits: bool,
    label: Option<SharedString>,
    name: Option<SharedString>,
    changed: Option<Changed>,
}
impl Switch {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            on: false,
            off_limits: false,
            label: None,
            name: None,
            changed: None,
        }
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    /// Stands beside it and is pressed with it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// What is read aloud, where the words beside it are no part of it.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Hears what it is to be. Whoever owns it says so with `checked` when it is drawn next.
    pub fn on_click(mut self, changed: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }
}
impl Disableable for Switch {
    fn disabled(mut self, disabled: bool) -> Self {
        self.off_limits = disabled;
        self
    }
}
impl Styled for Switch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let (ground, line, knob) = if self.on {
            (paint.success, paint.success, paint.on_success)
        } else {
            (
                paint.surface_container_highest,
                paint.outline,
                paint.surface,
            )
        };
        // Each of its colors stands on what is behind it: a see-through one would show the track through the knob.
        let fade = |color| {
            if self.off_limits {
                over(color, 0.4, paint.surface)
            } else {
                color
            }
        };
        let at = spring(
            (self.id.clone(), "knob"),
            px(if self.on { 18. } else { 0. }),
            cx.theme()
                .motion_tokens()
                .spring_move
                .with_travel(!self.off_limits),
            window,
            cx,
        );
        let ring = BoxShadow::new(px(0.), px(0.), paint.focus_ring).spread_radius(px(2.));
        let track = div()
            .flex_none()
            .w(px(40.))
            .h(px(22.))
            .p(px(2.))
            .border_1()
            .border_color(fade(line))
            .rounded_full()
            .bg(fade(ground))
            .child(
                div()
                    .ms(at)
                    .size(px(16.))
                    .rounded_full()
                    .bg(fade(knob))
                    .when(!self.off_limits, |knob| {
                        knob.shadow(vec![crate::parts::shade(
                            1.,
                            2.,
                            gpui::black().opacity(0.36),
                        )])
                    }),
            );
        gpui_base::Switch::new(self.id)
            .checked(self.on)
            .disabled(self.off_limits)
            .along()
            .items_center()
            .gap(px(10.))
            .rounded_full()
            .when(!self.off_limits, |switch| switch.cursor_pointer())
            .focus_visible(|switch| switch.shadow(vec![ring]))
            .when_some(self.name.or(self.label.clone()), |switch, name| {
                switch.accessibility_label(name)
            })
            .when_some(self.changed, |switch, changed| {
                switch.on_change(move |on, _, window, cx| changed(&on, window, cx))
            })
            .child(track)
            .children(
                self.label
                    .map(|label| div().text_size(px(14.)).line_height(px(20.)).says(label)),
            )
            .refine_style(&self.style)
    }
}
