//! The cards of the chart: what starts the flow and each of its steps, with what can be done to it.

use super::{Act, Carried, Chart, Face, into_view, sequence::Within, state_colors};
use crate::{
    draw::{bare_mark, mark},
    model::tree::{self, Filter, Kind, Node, STARTER, Slot},
    words,
};
use gpui::{AnyElement, App, Context, Div, Role, SharedString, canvas, div, prelude::*, px};
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenu};
use ows_ui::{
    Named, Paints, Words,
    cut::cut,
    parts::{column, icon_button, menu_item, row, symbol},
    tip::Tip,
};

/// How wide a card gets.
pub(super) const WIDE: f32 = 600.;
/// Below this scale a card has no buttons: nobody could hit them.
const SMALL: f32 = 0.55;
/// Up to this width what a card says stands under its mark, and not between that and its buttons.
const SLIM: f32 = 322.;

/// What a card shows of its step.
pub(super) struct Shown {
    pub icon: &'static str,
    pub title: SharedString,
    pub app: Option<SharedString>,
    /// In place of what the step says of itself.
    pub line: Option<SharedString>,
    /// Its paths follow under it.
    pub leads: bool,
    /// It can be moved and taken out here.
    pub managed: bool,
    pub wide: f32,
}
impl Shown {
    pub fn of(node: &Node, managed: bool, within: Within, cx: &App) -> Self {
        Self {
            icon: words::node_icon(node),
            title: words::node_title(node, cx),
            app: words::node_app(node, cx),
            line: None,
            leads: matches!(node.kind, Kind::Branch(..)),
            managed,
            wide: within.wide,
        }
    }
}

impl Chart {
    fn menu(
        &self,
        pointer: &str,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &App) -> PopupMenu + use<> {
        let chart = cx.entity();
        let pointer = pointer.to_owned();
        let slot = tree::slot(&pointer);
        let last = slot.index + 1 >= self.beside(&slot);
        move |menu, cx| {
            let item = |name: &'static str, icon, label: &str, act: Act| {
                let chart = chart.clone();
                menu_item(name, icon, cx.text(label)).on_click(move |_, _, cx| {
                    chart.update(cx, |_, cx| cx.emit(act.clone()));
                })
            };
            let to = |index| {
                let sequence = slot.sequence.clone();
                Act::Move(pointer.clone(), Slot { sequence, index })
            };
            let (up, down) = (to(slot.index.saturating_sub(1)), to(slot.index + 2));
            let up = item("step-up", "arrow_upward", "flows.panel.moveUp", up);
            let down = item("step-down", "arrow_downward", "flows.panel.moveDown", down);
            let remove = Act::Remove(pointer.clone());
            menu.item(up.disabled(slot.index == 0))
                .item(down.disabled(last))
                .item(item("step-remove", "delete", "flows.panel.remove", remove))
        }
    }

    /// The card of a step. One that is not `managed` is the choice the chart shows alone.
    pub(super) fn step(
        &self,
        node: &Node,
        managed: bool,
        within: Within,
        cx: &mut Context<Self>,
    ) -> Div {
        let shown = Shown::of(node, managed, within, cx);
        self.card(&node.pointer, Some(node), shown, cx)
    }
    pub(super) fn start(&self, within: Within, cx: &mut Context<Self>) -> Div {
        let (icon, title) = self.starter.clone();
        let shown = Shown {
            icon,
            title,
            app: None,
            line: None,
            leads: false,
            managed: false,
            wide: within.wide,
        };
        self.card(STARTER, None, shown, cx)
    }

    pub(super) fn card(
        &self,
        pointer: &str,
        node: Option<&Node>,
        shown: Shown,
        cx: &mut Context<Self>,
    ) -> Div {
        let Shown {
            icon,
            title,
            app,
            line,
            leads,
            managed,
            wide,
        } = shown;
        let paint = cx.paint();
        let zoom = self.zoom;
        let at = |length: f32| px(length * zoom);
        let mut face = self.faces.get(pointer).cloned().unwrap_or_default();
        if let Some(line) = line {
            face.line = line;
        }
        let selected = self.selected.as_deref() == Some(pointer) && self.inserting.is_none();
        let wrong = face.problem.as_ref().is_some_and(|problem| problem.error);
        let kind = face.state.as_ref().map_or("", |state| &state.kind);
        let edge = match kind {
            _ if wrong => paint.error,
            "failed" | "confirm" => paint.error,
            _ if selected => paint.primary,
            _ => paint.outline_variant,
        };
        let (ground, ink) = match wrong {
            true => (paint.error_container, paint.on_error_container),
            false => (paint.surface, paint.on_surface),
        };
        let name = node.map_or("starter", |node| &node.name).to_owned();
        let managed = managed && self.editable && node.is_some();
        let buttons = managed && zoom >= SMALL;
        let folds = node.is_some_and(|node| matches!(node.kind, Kind::Branch(..)));
        let small = self.editable && wide.min(WIDE) <= SLIM;
        let slim = managed && small;

        let tile = row()
            .flex_none()
            .justify_center()
            .size(at(if small { 32. } else { 40. }))
            .rounded(at(8.))
            .bg(if selected {
                paint.secondary_container
            } else {
                paint.page
            })
            .text_color(if selected {
                paint.on_secondary_container
            } else {
                paint.on_surface_variant
            })
            .child(match icon {
                "app-agent-color" => bare_mark(icon, 20. * zoom, cx),
                _ if words::is_app(icon) => mark(icon, 24. * zoom, cx).into_any_element(),
                _ => symbol(icon).size(at(20.)).into_any_element(),
            });
        let heading = row()
            .items_start()
            .gap(at(8.))
            .child(
                div()
                    .min_w_0()
                    .text_size(at(16.))
                    .line_height(at(24.))
                    .font_weight(ows_ui::MEDIUM)
                    .text_color(if selected { paint.primary } else { ink })
                    .child(title.clone()),
            )
            .children(app.map(|app| {
                div()
                    .min_w(at(12.))
                    // On the line of the title's first words.
                    .mt(at(5.))
                    .flex_shrink_1()
                    .truncate()
                    .text_size(at(12.))
                    .line_height(at(16.))
                    .text_color(paint.on_surface_variant)
                    .child(cut(app))
            }));
        let lines = self.lines(&face, node, leads, cx);
        let state = face.state.as_ref().map(|state| {
            let (ground, ink) = state_colors(&state.kind, &paint);
            row()
                .flex_none()
                .h(at(20.))
                .px(at(8.))
                .rounded_full()
                .text_size(at(12.))
                .line_height(at(16.))
                .font_weight(ows_ui::MEDIUM)
                .whitespace_nowrap()
                .bg(ground)
                .text_color(ink)
                .child(state.label.clone())
        });
        let sign = face.problem.as_ref().map(|problem| {
            let (icon, ink) = match problem.error {
                true => ("error", paint.error),
                false => ("info", paint.on_surface_variant),
            };
            let said = problem.said.clone();
            div()
                .id(SharedString::from(format!("problem {pointer}")))
                .flex_none()
                .tip(said)
                .child(symbol(icon).size(at(18.)).text_color(ink))
        });
        let state = state.into_iter().map(IntoElement::into_any_element);
        let signs = state.chain(sign.map(IntoElement::into_any_element));
        let said = SharedString::from(format!("{title}. {}", face.line));
        let chosen = pointer.to_owned();
        let main = row()
            .id(SharedString::from(format!("card {pointer}")))
            .role(Role::Button)
            .aria_label(said)
            .aria_selected(selected)
            .relative()
            .w_full()
            .min_h(at(64.))
            .py(at(12.))
            // The button that folds the paths lies over the lower edge.
            .when(folds, |main| main.pb(at(18.)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                cx.emit(Act::Select(chosen.clone()));
            }))
            .map(|main| match slim {
                true => {
                    let heading = div().flex_1().min_w_0().pr(at(60.)).child(heading);
                    let top = row().w_full().gap(at(8.)).child(tile).child(heading);
                    let signs = signs.collect::<Vec<_>>();
                    let signs = (!signs.is_empty()).then(|| row().gap(at(8.)).children(signs));
                    let whole = column().w_full().min_w_0().gap(at(8.)).child(top);
                    main.px(at(12.))
                        .child(whole.children(lines).children(signs))
                }
                false => {
                    let words = column().flex_1().min_w_0().gap(at(2.));
                    main.gap(at(12.))
                        .px(at(16.))
                        .when(managed, |main| main.pr(at(76.)))
                        .child(tile)
                        .child(words.child(heading).children(lines))
                        .children(signs)
                }
            });
        let more = buttons.then(|| {
            let menu = self.menu(pointer, cx);
            let id = SharedString::from(format!("manage {pointer}"));
            let more = icon_button(id, "more_vert", cx.text("flows.chart.manage"))
                .w(at(32.))
                .h(at(32.))
                .named(format!("manage {name}"))
                .dropdown_menu_with_anchor(gpui::Anchor::TopRight, move |popup, _, cx| {
                    menu(popup, cx)
                });
            let grip = div()
                .p(at(4.))
                .rounded(at(4.))
                .text_color(paint.on_surface_muted)
                .cursor_grab()
                .child(symbol("drag_indicator").size(at(16.)));
            row()
                .absolute()
                .top(at(if slim { 12. } else { 0. }))
                .map(|buttons| match slim {
                    true => buttons.h(at(32.)),
                    false => buttons.bottom_0(),
                })
                .right(at(8.))
                .gap(at(4.))
                .child(grip)
                .child(more)
        });
        let main = div().relative().w_full().child(main).children(more);
        let finding = face.problem.filter(|problem| problem.error).map(|problem| {
            div()
                .w_full()
                .px(at(12.))
                .py(at(8.))
                .border_t_1()
                .border_color(paint.divider_soft)
                .text_size(at(14.))
                .line_height(at(20.))
                .text_color(paint.error)
                .child(problem.said)
        });

        let whole = div()
            .id(SharedString::from(format!("whole {pointer}")))
            .relative()
            .w_full()
            .max_w(at(WIDE))
            .rounded(at(12.))
            .border_1()
            .border_color(edge)
            .bg(ground)
            .text_color(ink)
            .when(kind == "skipped", |card| card.opacity(0.55))
            .when(selected, |card| {
                // The second line of the edge lies outside of the card, so that nothing in it moves.
                card.shadow(vec![gpui::BoxShadow {
                    color: if wrong { paint.error } else { paint.primary },
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                }])
            })
            .when(!selected && !wrong, |card| {
                card.hover(|card| card.border_color(paint.outline))
            })
            .child(self.found(pointer))
            .child(main)
            .children(finding);
        let within = div().relative().w_full().flex().justify_center();
        if !managed {
            return within.child(whole.named(format!("step {name}")));
        }
        let carried = Carried {
            pointer: pointer.to_owned(),
            icon,
            title,
        };
        let right = self.menu(pointer, cx);
        within.child(
            whole
                .on_drag(carried, |carried, _, _, cx| cx.new(|_| carried.clone()))
                .named(format!("step {name}"))
                .context_menu(move |popup, _, cx| right(popup, cx)),
        )
    }

    /// What a card says of its step under the title.
    fn lines(
        &self,
        face: &Face,
        node: Option<&Node>,
        leads: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ink = cx.paint().on_surface_variant;
        let at = |length: f32| px(length * self.zoom);
        let wraps = node.is_some_and(|node| match &node.kind {
            _ if leads => true,
            Kind::Listen(_) => true,
            Kind::Set => Filter::of(&node.task).is_some(),
            _ => !face.note.is_empty(),
        });
        let line = |words: &SharedString, wraps: bool| {
            let line = div().w_full().text_color(ink);
            let line = match leads {
                true => line.text_size(at(14.)).line_height(at(20.)),
                false => line.text_size(at(12.)).line_height(at(16.)),
            };
            match wraps {
                true => line.child(words.clone()),
                // Not cut at its own edge: the sign that it goes on is wider in a Chinese line than was measured.
                false => line
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(words.clone()),
            }
        };
        let mut lines = vec![];
        if !face.line.is_empty() {
            lines.push(line(&face.line, wraps).into_any_element());
        }
        if !face.note.is_empty() {
            lines.push(line(&face.note, false).into_any_element());
        }
        lines
    }

    /// Keeps where a card stands, for the arrow keys and to bring it into view.
    fn found(&self, pointer: &str) -> impl IntoElement + use<> {
        let (places, wanted) = (self.places.clone(), self.wanted.clone());
        let (scroll, pointer) = (self.scroll.clone(), pointer.to_owned());
        canvas(
            move |mut bounds, window, _| {
                bounds.origin = bounds.origin - scroll.bounds().origin - scroll.offset();
                places.borrow_mut().insert(pointer.clone(), bounds);
                if wanted.borrow().as_ref() == Some(&pointer) {
                    wanted.borrow_mut().take();
                    into_view(&scroll, bounds);
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}
