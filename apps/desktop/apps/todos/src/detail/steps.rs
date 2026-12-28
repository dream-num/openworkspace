//! The steps of a to-do. Each is ticked, dated and moved on its own line, and opened by a press on it.

use super::{Changed, Detail, draw::added};
use crate::{composer::due, order};
use gpui::{
    AppContext, Context, Div, Entity, Focusable, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, Role, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    calendar::Date as Picked,
    date_picker::{DatePicker, DatePickerEvent, DatePickerState},
    menu::DropdownMenu,
};
use jiff::civil::Date;
use ows_api::todos::{ItemUpdate, ItemUpdateInput, item_list::Item};
use ows_ui::{
    Answer, Calls, Named, Paints, When, Words,
    parts::{Pressed, column, glyph, icon_button, menu_item, on_row, quiet, row, toast_problem},
    texts::Language,
};

/// The field for the day a step is due.
pub(super) struct StepDay {
    field: Entity<DatePickerState>,
    /// The day it shows. A field for another one is made anew: the calendar hangs on it while it is open.
    date: Option<Date>,
    _heard: Subscription,
}

fn due_day(step: &Item) -> Option<Date> {
    step.due.as_ref()?.date.parse().ok()
}
fn changes(step: &Item) -> ItemUpdateInput {
    ItemUpdateInput {
        item: step.id.clone(),
        expected_version: Some(step.version),
        ..Default::default()
    }
}

impl Detail {
    /// Has a field for the day of every step, as the steps are now.
    fn meet_days(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.days
            .retain(|id, _| self.steps.iter().any(|step| step.id == *id));
        for step in &self.steps {
            let date = due_day(step);
            if self.days.get(&step.id).is_some_and(|day| day.date == date) {
                continue;
            }
            let first_day = cx.clock().first_day;
            // The line has room for the day alone; the calendar says which year it is.
            let format = match cx.language() {
                Language::English => "%b %-d",
                Language::Chinese => "%-m\u{6708}%-d\u{65e5}",
            };
            let field = cx.new(|cx| {
                let state = DatePickerState::new(window, cx);
                let mut state = state.first_day_of_week(first_day).date_format(format);
                state.set_date(Picked::Single(date), window, cx);
                state
            });
            let id = step.id.clone();
            let heard = cx.subscribe_in(&field, window, move |this, _, event, window, cx| {
                let DatePickerEvent::Change(value) = event;
                this.date_step(&id, value.start().map(|start| start.date()), window, cx);
            });
            let day = StepDay {
                field,
                date,
                _heard: heard,
            };
            self.days.insert(step.id.clone(), day);
        }
    }

    fn date_step(&mut self, id: &str, date: Option<Date>, window: &Window, cx: &mut Context<Self>) {
        if let Some(day) = self.days.get_mut(id) {
            day.date = date;
        }
        let Some(step) = self.steps.iter().find(|step| step.id == id) else {
            return;
        };
        if due_day(step) == date {
            return;
        }
        // Another day has the time the step had.
        let was = step.due.as_ref();
        let time = was.and_then(|was| was.time.as_ref()?.parse().ok());
        let input = ItemUpdateInput {
            due: Some(date.map(|date| due(date, time))),
            due_time_zone: was
                .and_then(|was| was.time_zone.clone())
                .filter(|_| date.is_some() && time.is_some()),
            ..changes(step)
        };
        self.change_step(input, window, cx);
    }
    /// Moves a step by one place.
    fn move_step(&mut self, id: &str, down: bool, window: &Window, cx: &mut Context<Self>) {
        let order: Vec<_> = self
            .steps
            .iter()
            .map(|step| (step.id.clone(), step.position))
            .collect();
        let position = order::step(&order, id, down);
        let step = self.steps.iter().find(|step| step.id == id);
        if let (Some(position), Some(step)) = (position, step) {
            let input = ItemUpdateInput {
                position: Some(position),
                ..changes(step)
            };
            self.change_step(input, window, cx);
        }
    }
    fn change_step(&mut self, input: ItemUpdateInput, window: &Window, cx: &mut Context<Self>) {
        let id = input.item.clone();
        cx.call_in::<ItemUpdate>(
            window,
            input,
            move |this, answer: Answer<Item>, window, cx| {
                match answer {
                    Ok(step) => {
                        this.steps.retain(|one| one.id != id);
                        // Without its to-do it is one of its own.
                        if step.parent.as_ref() == Some(&this.item.id) {
                            this.steps.push(step);
                        }
                        this.steps
                            .sort_by(|one, other| one.position.total_cmp(&other.position));
                    }
                    Err(error) => {
                        // Its field goes back to what it is.
                        this.days.remove(&id);
                        toast_problem(&error, window, cx);
                    }
                }
                cx.emit(Changed::Saved);
                cx.notify();
            },
        );
    }

    pub(super) fn draw_steps(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.meet_days(window, cx);
        let done = self.steps.iter().filter(|step| step.state == "done");
        let done = done.count();
        let head = row()
            .h(px(28.))
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child(cx.text("todos.steps")),
            )
            .children((!self.steps.is_empty()).then(|| {
                let given = [("done", done.into()), ("total", self.steps.len().into())];
                quiet(cx.text_with("todos.stepsDone", &given), cx)
            }));
        let steps: Vec<_> = (0..self.steps.len())
            .map(|at| self.draw_step(at, window, cx).into_any_element())
            .collect();
        let adds = self
            .may_edit()
            .then(|| added(&self.step, window, cx).named("add-step"));
        column().child(head).children(steps).children(adds)
    }

    fn draw_step(
        &self,
        at: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (paint, step) = (cx.paint(), &self.steps[at]);
        let done = step.state == "done";
        let may_edit = step.access != "read";
        let (icon, label, ink) = if done {
            ("check_circle", "todos.undone", paint.primary)
        } else {
            (
                "radio_button_unchecked",
                "todos.done",
                paint.on_surface_variant,
            )
        };
        let group = SharedString::from(format!("step {}", step.id));
        let (tick, open, moved) = (step.id.clone(), step.id.clone(), step.id.clone());
        let tick = icon_button("step-tick", icon, cx.text(label))
            .icon(glyph(icon).text_color(ink))
            .disabled(!may_edit)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(Changed::Done(tick.clone()));
            }))
            .named(format!("step-tick {}", step.title));
        let title = div()
            .flex_1()
            .min_w_0()
            .py(px(6.))
            .when(done, |title| {
                title.line_through().text_color(paint.on_surface_variant)
            })
            .child(step.title.clone());
        row()
            .id(SharedString::from(step.id.clone()))
            .group(group.clone())
            .role(Role::Button)
            .aria_label(SharedString::from(step.title.clone()))
            .relative()
            .min_h(px(32.))
            .mx(px(-8.))
            .pl(px(3.))
            .pr(px(2.))
            .gap(px(4.))
            .rounded(px(6.))
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .child(tick)
            .child(title)
            .children(self.draw_step_day(step, group.clone(), window, cx))
            .children(self.draw_step_menu(at, group, cx))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                let down = match key.key.as_str() {
                    "up" => false,
                    "down" => true,
                    _ => return,
                };
                if key.modifiers.alt && may_edit {
                    cx.stop_propagation();
                    this.move_step(&moved, down, window, cx);
                }
            }))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(Changed::Open(open.clone()));
            }))
            .named(format!("step {}", step.title))
    }

    /// The day a step is due, which a press on it changes. Without one there is only the calendar's sign, for whoever
    /// points at the line.
    fn draw_step_day(
        &self,
        step: &Item,
        group: SharedString,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if step.access == "read" {
            let date = due_day(step)?;
            return Some(quiet(crate::filter::day_text(date, None, cx), cx).px(px(8.)));
        }
        let day = self.days.get(&step.id)?;
        let label = cx.text_with("todos.stepDue", &[("title", step.title.clone().into())]);
        let late = step.overdue && step.state != "done";
        let paint = cx.paint();
        let picker = DatePicker::new(&day.field)
            .appearance(false)
            .small()
            .cleanable(true)
            .placeholder("")
            .accessibility_label(label)
            .text_size(px(12.));
        let has = day.date.is_some();
        let chooses = day.field.focus_handle(cx).contains_focused(window, cx);
        Some(
            div()
                .relative()
                .flex_none()
                .w(px(if has { 102. } else { 32. }))
                .rounded(px(4.))
                .text_color(if late {
                    paint.error
                } else {
                    paint.on_surface_variant
                })
                .hover(|field| field.bg(paint.state_hover))
                .when(!has && !chooses, |field| {
                    let field = field.opacity(0.);
                    field.group_hover(group, |field| field.opacity(1.))
                })
                .child(picker)
                // What is pressed here does not open the step.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .named(format!("step-due {}", step.title)),
        )
    }

    fn draw_step_menu(
        &self,
        at: usize,
        group: SharedString,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let step = &self.steps[at];
        if step.access == "read" {
            return None;
        }
        let (first, last) = (at == 0, at + 1 == self.steps.len());
        // Whether it stays a step is for whoever the to-do belongs to.
        let manages = step.access == "manage";
        let (this, step) = (cx.entity(), step.clone());
        let id = SharedString::from(format!("step-menu {}", step.id));
        let button = icon_button(id.clone(), "more_vert", cx.text("todos.options"));
        let name = format!("step-menu {}", step.title);
        Some(on_row(id, group, move |focus| {
            let menu = button.track_focus(focus).dropdown_menu(move |menu, _, cx| {
                let ways = [
                    ("step-up", "arrow_upward", "todos.stepUp", false, first),
                    ("step-down", "arrow_downward", "todos.stepDown", true, last),
                ];
                let menu = ways.into_iter().fold(menu, |menu, way| {
                    let (id, icon, label, down, ends) = way;
                    let (this, step) = (this.clone(), step.id.clone());
                    let item = menu_item(id, icon, cx.text(label)).disabled(ends);
                    menu.item(item.on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.move_step(&step, down, window, cx));
                    }))
                });
                if !manages {
                    return menu;
                }
                let (this, step) = (this.clone(), step.clone());
                let alone = menu_item("make-task", "check_circle", cx.text("todos.makeTask"));
                menu.item(alone.on_click(move |_, window, cx| {
                    let input = ItemUpdateInput {
                        parent: Some(None),
                        ..changes(&step)
                    };
                    this.update(cx, |this, cx| this.change_step(input, window, cx));
                }))
            });
            div()
                .relative()
                .child(menu)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .named(name)
                .into_any_element()
        }))
    }
}
