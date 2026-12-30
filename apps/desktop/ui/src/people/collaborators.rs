//! The faces beside a file or project, and the separate control for the whole list.

use crate::{
    MEDIUM, Named, Paints, Sides,
    parts::{Worded, column, row, small_button, symbol},
    who::{self, Card},
};
use gpui::{
    Anchor, Animation, AnimationExt, App, Div, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{button::ButtonVariants, popover::Popover};
use std::time::Duration;

const OVERLAP: f32 = 5.;
const EDGE: f32 = 2.;

/// Keep only the drawings in motion. The surrounding buttons never move into the pointer.
#[derive(IntoElement)]
pub struct Collaborators {
    id: &'static str,
    visible: Vec<Card>,
    size: f32,
}

impl Collaborators {
    pub fn new(
        id: &'static str,
        cards: impl Iterator<Item = Card>,
        size: f32,
        compact: bool,
    ) -> Self {
        let visible = cards.take(Self::limit(compact)).collect();
        Self { id, visible, size }
    }

    pub fn limit(compact: bool) -> usize {
        if compact { 1 } else { 3 }
    }

    pub fn width(count: usize, size: f32, compact: bool) -> f32 {
        let shown = count.min(Self::limit(compact));
        (size + EDGE * 2.) * shown as f32 - OVERLAP * shown.saturating_sub(1) as f32
    }

    /// Files have their own window above the web view. Ordinary pages can use a popover.
    pub fn with_list(
        id: &'static str,
        cards: Vec<Card>,
        label: SharedString,
        compact: bool,
        cx: &App,
    ) -> Div {
        let faces = Self::new(id, cards.iter().cloned(), 24., compact);
        let extra = cards.len() - faces.visible.len();
        let strip = row().flex_none().child(faces);
        if cards.len() <= 1 {
            return strip;
        }
        let label: SharedString = format!("{label} ({})", cards.len()).into();
        let trigger = small_button("roster-toggle")
            .ghost()
            .rounded_full()
            .min_w(px(24.))
            .h(px(28.))
            .px(px(5.))
            .accessibility_label(label.clone());
        let trigger = if extra > 0 {
            trigger
                .bg(cx.paint().primary_container)
                .text_color(cx.paint().on_primary_container)
                .worded(format!("+{extra}"))
        } else {
            trigger.child(symbol("keyboard_arrow_down").size(px(16.)))
        };
        let list = Popover::new(id)
            .anchor(Anchor::TopRight)
            .p(px(0.))
            .trigger(trigger)
            .content(move |_, _, cx| roster(label.clone(), cards.iter().cloned(), cx));
        strip
            .gap(px(9.))
            .child(div().relative().child(list).named(id))
    }
}

impl RenderOnce for Collaborators {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovering = window.use_keyed_state((self.id, 0usize), cx, |_, _| false);
        let spread = *hovering.read(cx);
        let count = self.visible.len();
        let moving = count > 1 && !cx.reduce_motion();
        let faces = self.visible.into_iter().enumerate().map(|(index, card)| {
            let name = card.name.clone();
            let id = SharedString::from(format!("{}-{}", self.id, card.id));
            let face = div()
                .relative()
                .flex_none()
                .p(px(EDGE))
                .rounded_full()
                .bg(cx.paint().surface)
                .child(card.face(self.size, cx));
            let face = if moving && spread {
                let by = (index as f32 - (count - 1) as f32 / 2.) * OVERLAP;
                face.with_animation(
                    ("spread", index),
                    Animation::new(Duration::from_millis(150)),
                    move |face, t| face.starts_at(px(by * t)),
                )
                .into_any_element()
            } else {
                face.into_any_element()
            };
            let face = if card.id.is_empty() || super::meeting_visitor(&card.id) {
                face
            } else {
                who::known(id, card, face).into_any_element()
            };
            div()
                .relative()
                .flex_none()
                .when(index > 0, |cell| cell.ms(px(-OVERLAP)))
                .child(face)
                .named(format!("who {name}"))
        });
        row()
            .id(self.id)
            .flex_none()
            .occlude()
            .children(faces.collect::<Vec<_>>())
            .when(moving, |strip| {
                strip.on_hover(move |over, _, cx| {
                    hovering.update(cx, |on, cx| {
                        *on = *over;
                        cx.notify();
                    });
                })
            })
    }
}

pub fn roster(label: SharedString, cards: impl Iterator<Item = Card>, cx: &App) -> Div {
    let hover = cx.paint().state_hover;
    let list = who::Place::default();
    let heading = row()
        .h(px(48.))
        .px(px(10.))
        .text_size(px(14.))
        .font_weight(MEDIUM)
        .border_b_1()
        .border_color(cx.paint().outline_variant)
        .child(label);
    let entries = cards
        .map(|card| {
            let id = SharedString::from(format!("member-{}", card.id));
            let line = row()
                .w_full()
                .flex_none()
                .h(px(48.))
                .px(px(8.))
                .gap(px(12.))
                .text_size(px(14.))
                .font_weight(MEDIUM)
                .rounded(px(12.))
                .hover(move |row| row.bg(hover))
                .child(card.face(32., cx))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(crate::cut::cut(card.called(crate::Words::language(cx)))),
                );
            div()
                .flex_none()
                .child(who::known(id, card, line).beside(list.clone()))
        })
        .collect::<Vec<_>>();
    column()
        .relative()
        .w(px(304.))
        .px(px(6.))
        .pb(px(6.))
        .child(heading)
        .child(
            gpui::canvas(move |bounds, _, _| list.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .child(
            column()
                .id("collaborator-rows")
                .max_h(px(312.))
                .overflow_y_scroll()
                .children(entries),
        )
}

#[cfg(test)]
mod tests {
    use super::Collaborators;

    #[test]
    fn the_file_header_reserves_only_the_visible_faces() {
        assert_eq!(Collaborators::width(0, 32., false), 0.);
        assert_eq!(Collaborators::width(1, 32., false), 36.);
        assert_eq!(Collaborators::width(2, 32., false), 67.);
        assert_eq!(Collaborators::width(3, 32., false), 98.);
        assert_eq!(Collaborators::width(100, 32., false), 98.);
        assert_eq!(Collaborators::width(100, 32., true), 36.);
    }
}
