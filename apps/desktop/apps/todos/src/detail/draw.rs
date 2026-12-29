//! How the open to-do is drawn: its title and what is written about it as text that can be changed where it stands, a
//! line for each of its properties, then its steps, and what the person's own agent can do.

use super::{Changed, Detail};
use crate::filter::{due_text, is_project, list_name, may_delete, plan_text};
use gpui::{
    AnyElement, App, Context, Div, FocusHandle, Focusable, FontWeight, IntoElement, Render,
    SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    button::{Button, ButtonVariants},
    date_picker::{DatePicker, DatePickerState},
    input::{Enter, Escape, InputState, MoveDown, MoveUp},
    menu::DropdownMenu,
    scroll::ScrollableElement,
};
use jiff::civil::{Date, Time};
use ows_api::todos::ItemUpdateInput;
use ows_ui::{
    Named, Off, Paints, Sides, Words, Workspace, open,
    parts::{
        Worded, bare_input, column, icon_button, main_head, menu_choice, menu_item, quiet, row,
        small_button, switch, symbol,
    },
    pick::People,
    who::{self, Card},
};

/// How wide the icon and the name of a property are.
const NAMES: f32 = 84.;
/// How wide a date is.
const DATE: f32 = 160.;

/// One property: its icon and its name, and its value, which is changed where it stands.
fn line(icon: &str, name: SharedString, value: impl IntoElement, cx: &App) -> Div {
    row()
        .items_start()
        .gap(px(4.))
        .child(
            row()
                .flex_none()
                .w(px(NAMES))
                .h(px(32.))
                .gap(px(8.))
                .text_size(px(13.))
                .text_color(cx.paint().on_surface_variant)
                .child(symbol(icon).size(px(18.)))
                .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name))),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .min_h(px(32.))
                .justify_center()
                .child(value),
        )
}
/// The value of a property that is only read, where the others have a button.
fn still(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(8.))
        .truncate()
        .child(ows_ui::cut::cut(text.into()))
}
/// A sentence with somebody in it, whose card opens.
fn told(at: &'static str, id: &str, who: &str, name: &str, cx: &App) -> Div {
    let chip = who::chip(at, Card::person(who, name), 20., cx);
    let chip = div().relative().along().min_w_0().child(chip);
    who::told(id, "name", chip.named(format!("who {name}")), vec![], cx)
}
/// The value of a property: a button that shows no frame.
fn value(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>) -> Button {
    small_button(id)
        .ghost()
        .px(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::NORMAL)
        .worded(label)
}
/// A date in the same way. It has a frame while the calendar hangs on it.
fn date(
    state: &gpui::Entity<DatePickerState>,
    none: SharedString,
    window: &Window,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let chooses = state.focus_handle(cx).contains_focused(window, cx);
    let picker = DatePicker::new(state).appearance(false).small();
    row()
        .flex_none()
        .w(px(DATE))
        .h(px(28.))
        .rounded(px(6.))
        .border_1()
        .map(|field| {
            if chooses {
                field.border_color(paint.focus_ring)
            } else {
                field
                    .border_color(gpui::transparent_black())
                    .hover(|field| field.bg(paint.state_hover))
            }
        })
        .child(picker.cleanable(true).placeholder(none).text_size(px(14.)))
}

/// A time of the day out of the half hours, or none where `none` names that.
pub(crate) fn time(
    id: &'static str,
    now: Option<Time>,
    none: Option<SharedString>,
    chosen: impl Fn(Option<Time>, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let name = |time: Option<Time>, none: &Option<SharedString>| match time {
        Some(time) => SharedString::from(time.strftime("%H:%M").to_string()),
        None => none.clone().unwrap_or_default(),
    };
    let label = name(now, &none);
    let button = value(id, label);
    div()
        .relative()
        .flex_none()
        .named(id)
        .child(button.dropdown_menu(move |menu, _, _| {
            let half_hours = (0..48).map(|half| Time::constant(half / 2, half % 2 * 30, 0, 0));
            let first = none.is_some().then_some(None);
            let times = first.into_iter().chain(half_hours.map(Some));
            times.fold(menu.scrollable(true).max_h(px(280.)), |menu, time| {
                let chosen = chosen.clone();
                menu.item(
                    menu_choice(
                        format!("time {}", name(time, &none)),
                        name(time, &none),
                        time == now,
                    )
                    .on_click(move |_, window, cx| chosen(time, window, cx)),
                )
            })
        }))
}

/// The field that adds people says what it does like the other values, and is a field once it is chosen.
fn people(field: &gpui::Entity<People>, says: SharedString, window: &Window, cx: &App) -> Div {
    let paint = cx.paint();
    let handle: FocusHandle = field.focus_handle(cx);
    let writes = handle.is_focused(window) || !field.read(cx).typed(cx).is_empty();
    div()
        .relative()
        // The field is higher than a line of the pane.
        .my(px(-2.))
        .child(field.clone())
        // Who is there stands without the field's frame until somebody else is added.
        .children((!writes).then(|| {
            div()
                .absolute()
                .inset_0()
                .border_1()
                .rounded(px(4.))
                .border_color(paint.surface)
        }))
        .children((!writes).then(|| {
            row()
                .id("says")
                .absolute()
                .bottom_0()
                .at_start()
                .w_full()
                .h(px(36.))
                .bg(paint.surface)
                .child(
                    row()
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_text()
                        .text_color(paint.on_surface_variant)
                        .hover(|line| line.bg(paint.state_hover))
                        .says(says),
                )
                .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    handle.focus(window, cx);
                })
        }))
}

/// The line that adds to a list under it.
pub(super) fn added(
    field: &gpui::Entity<InputState>,
    window: &Window,
    cx: &App,
) -> gpui::Stateful<Div> {
    let paint = cx.paint();
    let writes = field.focus_handle(cx).is_focused(window);
    row()
        .id("adds")
        .relative()
        .h(px(32.))
        .mx(px(-8.))
        .ps(px(7.))
        .rounded(px(6.))
        .border_1()
        .map(|line| {
            if writes {
                line.border_color(paint.focus_ring)
            } else {
                line.border_color(gpui::transparent_black())
                    .hover(|line| line.bg(paint.state_hover))
            }
        })
        .child(symbol("add").size(px(18.)).text_color(paint.primary))
        .child(
            bare_input(field, cx)
                .appearance(false)
                .small()
                .ps(px(11.))
                .text_size(px(14.)),
        )
}

impl Detail {
    fn draw_repeat(&self, date: Date, cx: &mut Context<Self>) -> Div {
        let rule = self.item.repeat.as_ref().map(|repeat| repeat.rule.clone());
        let rules = Self::repeats(date);
        let label = match &rule {
            None => cx.text("todos.repeat.none"),
            Some(rule) => match rules.iter().find(|(_, known)| known == rule) {
                Some((id, _)) => cx.text(&format!("todos.repeat.{id}")),
                None => cx.text("todos.repeat.other"),
            },
        };
        let this = cx.entity();
        row().child(
            div().relative().named("repeat").child(
                value("repeat", label)
                    .disabled(!self.may_edit())
                    .dropdown_menu(move |menu, _, cx| {
                        let none = [("none", None)];
                        let some = rules.iter().map(|(id, rule)| (*id, Some(rule.clone())));
                        none.into_iter()
                            .chain(some)
                            .fold(menu, |menu, (id, choice)| {
                                let this = this.clone();
                                menu.item(
                                    menu_choice(
                                        format!("repeat {id}"),
                                        cx.text(&format!("todos.repeat.{id}")),
                                        choice == rule,
                                    )
                                    .on_click(
                                        move |_, window, cx| {
                                            this.update(cx, |this, cx| {
                                                let changes = ItemUpdateInput {
                                                    repeat: Some(choice.clone()),
                                                    ..this.changes()
                                                };
                                                this.update(changes, window, cx);
                                            });
                                        },
                                    ),
                                )
                            })
                    }),
            ),
        )
    }

    fn draw_due(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        if !self.may_edit() {
            let text = due_text(&self.item, cx);
            return still(text.map_or_else(|| cx.text("todos.noDate"), Into::into));
        }
        let this = cx.entity();
        let field = date(&self.due, cx.text("todos.noDate"), window, cx);
        row()
            .h(px(32.))
            .gap(px(2.))
            .child(field.relative().named("due"))
            .children(self.due_date().map(|date| {
                time(
                    "due-time",
                    self.due_time(),
                    Some(cx.text("todos.noTime")),
                    move |time, window, cx| {
                        this.update(cx, |this, cx| {
                            this.save_due(Some(date), time, window, cx);
                        });
                    },
                )
            }))
    }

    fn draw_plan(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some((start, end)) = self.block(cx) else {
            let none = cx.text("todos.notPlanned");
            return match self.may_edit() {
                true => row().h(px(32.)).child(
                    date(&self.planned, none, window, cx)
                        .relative()
                        .named("plan"),
                ),
                false => still(none),
            };
        };
        if !self.may_edit() {
            return still(plan_text(&self.item, cx).unwrap_or_default());
        }
        let (first, second) = (cx.entity(), cx.entity());
        let begins = time(
            "plan-start",
            Some(start.time()),
            None,
            move |time, window, cx| {
                let Some(time) = time else { return };
                first.update(cx, |this, cx| {
                    let moved = start.date().to_datetime(time);
                    let length = start.duration_until(end);
                    let end = moved.checked_add(length).unwrap_or(moved);
                    this.plan(moved, end, window, cx);
                });
            },
        );
        let ends = time(
            "plan-end",
            Some(end.time()),
            None,
            move |time, window, cx| {
                let Some(time) = time else { return };
                second.update(cx, |this, cx| {
                    this.plan(start, end.date().to_datetime(time), window, cx);
                });
            },
        );
        let planned = self.item.planned.as_ref();
        let late = planned.is_some_and(|planned| planned.after_due);
        let field =
            |field, name: &'static str| date(field, "".into(), window, cx).relative().named(name);
        let line = || row().h(px(32.)).gap(px(2.));
        // The day it begins on and the day it ends on, one under the other.
        column()
            .child(line().child(field(&self.planned, "plan")).child(begins))
            .child(line().child(field(&self.until, "plan-until")).child(ends))
            .children(late.then(|| {
                quiet(cx.text("todos.afterDue"), cx)
                    .px(px(8.))
                    .text_color(cx.paint().error)
            }))
    }

    /// Whether the time that is planned counts as taken for whoever looks for one.
    fn draw_busy(&self, cx: &mut Context<Self>) -> Div {
        let says = |busy: bool, cx: &App| cx.text(if busy { "todos.busy" } else { "todos.free" });
        let now = self.item.busy;
        if !self.may_edit() {
            return still(says(now, cx));
        }
        let this = cx.entity();
        let button = value("show-as", says(now, cx));
        let menu = button.dropdown_menu(move |menu, _, cx| {
            [true, false].into_iter().fold(menu, |menu, busy| {
                let this = this.clone();
                let name = if busy { "show-busy" } else { "show-free" };
                let item = menu_choice(name, says(busy, cx), busy == now);
                menu.item(item.on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        let changes = ItemUpdateInput {
                            busy: Some(busy),
                            ..this.changes()
                        };
                        this.update(changes, window, cx);
                    });
                }))
            })
        });
        row().child(div().relative().child(menu).named("show-as"))
    }

    /// What the meeting a to-do came from says of it: that it was accepted there, or that its notes changed since.
    fn draw_meeting(&self, cx: &App) -> Option<Div> {
        let pending = self.item.state == "pending";
        let accepted = self.item.accepted_in_meeting == Some(true);
        let changed = pending && self.item.source_changed == Some(true);
        let paint = cx.paint();
        let accepted = accepted.then(|| {
            row()
                .relative()
                .gap(px(6.))
                .child(symbol("check").size(px(16.)).text_color(paint.primary))
                .says(cx.text("todos.acceptedInMeeting"))
                .named("accepted")
        });
        let changed = changed.then(|| {
            row()
                .relative()
                .items_start()
                .gap(px(6.))
                .child(symbol("info").size(px(16.)).flex_none().my(px(2.)))
                .child(div().min_w_0().says(cx.text("todos.minutesChanged")))
                .named("minutes-changed")
        });
        (accepted.is_some() || changed.is_some()).then(|| {
            column()
                .gap(px(4.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(paint.surface_container)
                .children(accepted)
                .children(changed)
        })
    }

    fn draw_lists(&self, cx: &mut Context<Self>) -> Div {
        let now = self.lists.iter().find(|list| list.id == self.item.list);
        let label = now.map(|list| list_name(list, cx)).unwrap_or_default();
        let choices: Vec<_> = self
            .lists
            .iter()
            .filter(|list| list.access != "read")
            .map(|list| (list.id.clone(), list_name(list, cx)))
            .collect();
        // To which list it belongs is for its owner to say.
        let manages = self.item.access == "manage" && self.may_edit();
        if !manages || choices.len() < 2 || self.item.parent.is_some() {
            return div().relative().child(still(label)).named("move");
        }
        let (this, here) = (cx.entity(), self.item.list.clone());
        row().child(div().relative().min_w_0().named("move").child(
            value("move", label).dropdown_menu(move |menu, _, _| {
                choices.iter().fold(menu, |menu, (id, name)| {
                    let (this, id) = (this.clone(), id.clone());
                    menu.item(
                        menu_choice(format!("list {name}"), name.clone(), id == here).on_click(
                            move |_, window, cx| {
                                this.update(cx, |this, cx| {
                                    let changes = ItemUpdateInput {
                                        list: Some(id.clone()),
                                        ..this.changes()
                                    };
                                    this.update(changes, window, cx);
                                });
                            },
                        ),
                    )
                })
            }),
        ))
    }

    fn draw_related(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let field = people(&self.related, cx.text("todos.addPeople"), window, cx);
        column()
            .child(field.named("people"))
            .children((!self.item.related.is_empty()).then(|| {
                let switch = switch("members-edit", cx)
                    .checked(self.item.members_can_edit)
                    .label(cx.text("todos.membersCanEdit"))
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        let changes = ItemUpdateInput {
                            members_can_edit: Some(*on),
                            ..this.changes()
                        };
                        this.update(changes, window, cx);
                    }));
                // Clear of the field above it, and at the edge of the values.
                div().pt(px(8.)).pb(px(4.)).ps(px(8.)).child(switch)
            }))
    }

    fn draw_assign(&self, mine: bool, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let to = self.item.assigned_to.as_ref();
        let to = to.filter(|to| to.id != self.item.owner.id);
        if let Some((id, name)) = to.and_then(|to| Some((&to.id, to.name.as_ref()?))) {
            return Some(told("waits", "todos.waitsFor", id, name, cx).px(px(8.)));
        }
        (mine && self.has_people()).then(|| {
            let says = cx.text("todos.addPeople");
            let field = people(&self.assignee, says, window, cx);
            field.named("assign")
        })
    }

    fn draw_menu(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let me = &Workspace::of(cx).me.user.id;
        let list = self.lists.iter().find(|list| list.id == self.item.list);
        let may_delete = may_delete(&self.item, list, me);
        let follows = self.item.following == Some(true);
        div().relative().named("item-menu").child(
            icon_button("item-menu", "more_vert", cx.text("todos.options"))
                .disabled(!may_delete && !follows)
                .dropdown_menu(move |menu, _, cx| {
                    let (first, second) = (this.clone(), this.clone());
                    menu.when(follows, |menu| {
                        menu.item(
                            menu_item("unfollow", "close", cx.text("todos.unfollow")).on_click(
                                move |_, window, cx| {
                                    first.update(cx, |this, cx| this.unfollow(window, cx));
                                },
                            ),
                        )
                    })
                    .when(may_delete, |menu| {
                        menu.item(
                            menu_item("delete-item", "delete", cx.text("todos.deleteTask"))
                                .on_click(move |_, window, cx| {
                                    second.update(cx, |this, cx| this.ask_delete(window, cx));
                                }),
                        )
                    })
                }),
        )
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        let done = self.item.state == "done";
        let id = self.item.id.clone();
        let finish = (self.item.access != "read" && self.item.state != "pending").then(|| {
            let label = cx.text(if done { "todos.undone" } else { "todos.done" });
            // A draft that is not accepted yet belongs to it.
            let drafts = self.item.agent_work.as_ref();
            let drafts = !done && drafts.is_some_and(|work| work.state != "accepted");
            small_button("finish")
                .icon(symbol(if done { "undo" } else { "check" }).min_size(px(16.)))
                .worded(label)
                .disabled(drafts)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Changed::Done(id.clone()))))
                .named("finish")
        });
        let close = icon_button("close-detail", "close", cx.text("todos.close"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Changed::Closed)))
            .named("close-detail");
        main_head(cx)
            .pe(px(10.))
            .gap(px(4.))
            .child(row().flex_1().children(finish))
            .child(self.draw_menu(cx))
            .child(close)
    }

    fn draw_source(&self, cx: &Context<Self>) -> Option<Div> {
        let (icon, name, route) = self.source()?;
        let (icon, name) = if route.is_some() {
            (icon, name)
        } else {
            ("lock", "todos.source.gone")
        };
        let label = cx.text(name);
        Some(
            row().child(
                small_button("source")
                    .icon(symbol(icon).min_size(px(16.)))
                    .worded(label)
                    .disabled(route.is_none())
                    .on_click(move |_, window, cx| {
                        if let Some(route) = route.clone() {
                            open(route, window, cx);
                        }
                    })
                    .named("source"),
            ),
        )
    }

    /// The title, and what is written about it. Both are text until they are pointed at.
    fn draw_words(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let edit = self.may_edit();
        let clear = gpui::transparent_black();
        let (titled, noted) = (
            self.title.focus_handle(cx).is_focused(window),
            self.notes.focus_handle(cx).is_focused(window),
        );
        let ground = |writes: bool, out: f32| {
            move |field: gpui::Stateful<Div>| {
                let points = edit && !writes;
                field
                    .relative()
                    .mx(px(-out))
                    .rounded(px(6.))
                    .when(points, |field| {
                        field.hover(|field| field.bg(paint.state_hover))
                    })
            }
        };
        let title = bare_input(&self.title, cx)
            .off(!edit, cx)
            .bg(clear)
            .border_color(clear)
            .px(px(8.))
            .text_size(px(18.))
            .line_height(px(26.))
            .font_weight(FontWeight::BOLD);
        let notes = ows_ui::parts::area(&self.notes, cx)
            .off(!edit, cx)
            .bg(clear)
            .border_color(clear);
        column()
            .gap(px(4.))
            .child(
                ground(titled, 9.)(div().id("title"))
                    .child(title)
                    .named("title"),
            )
            .child(
                ground(noted, 11.)(div().id("notes"))
                    .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.walk_names(-1, cx)))
                    .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.walk_names(1, cx)))
                    .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                        if this.take_name(None, window, cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                        if this.end_offer(cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .child(notes)
                    .children(self.draw_names(window, cx))
                    .named("notes"),
            )
            .children(self.draw_links(cx))
    }
}

impl Render for Detail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.dates_moved) {
            cx.defer_in(window, |this, window, cx| this.show_dates(window, cx));
        }
        if std::mem::take(&mut self.went) {
            cx.defer_in(window, |this, window, cx| this.read_talk(window, cx));
        }
        let paint = cx.paint();
        let edit = self.may_edit();
        let mine = self.item.owner.id == Workspace::of(cx).me.user.id;
        let related = (mine && self.has_people()).then(|| self.draw_related(window, cx));
        let assign = self.draw_assign(mine, window, cx);
        let made = self.item.created_by.name.clone().map(|name| {
            let by = &self.item.created_by;
            let text = match by.kind.as_str() {
                "person" => {
                    let ink = cx.paint().on_surface_variant;
                    let made = told("made", "todos.madeBy", &by.id, &name, cx);
                    return made.text_size(px(12.)).text_color(ink);
                }
                "app" => "todos.madeThrough",
                _ => "todos.madeBy",
            };
            quiet(cx.text_with(text, &[("name", name.into())]), cx)
        });
        let due = self.draw_due(window, cx);
        let plan = self.draw_plan(window, cx);
        let lists = self.draw_lists(cx);
        let mut lines: Vec<AnyElement> =
            vec![line("calendar_month", cx.text("todos.due"), due, cx).into_any_element()];
        // What has no day cannot come again.
        let again = edit && !is_project(&self.item.list) && self.item.parent.is_none();
        let repeat = self.due_date().filter(|_| again);
        lines.extend(repeat.map(|date| {
            let rule = self.draw_repeat(date, cx);
            line("repeat", cx.text("todos.repeat.other"), rule, cx).into_any_element()
        }));
        lines.push(line("schedule", cx.text("todos.planned"), plan, cx).into_any_element());
        // It says something only of a time that is planned.
        let planned = self.item.planned.is_some();
        let busy = planned.then(|| self.draw_busy(cx));
        let busy = busy.map(|value| line("visibility", cx.text("todos.showAs"), value, cx));
        lines.extend(busy.map(IntoElement::into_any_element));
        lines.push(line("checklist", cx.text("todos.list"), lists, cx).into_any_element());
        let related = related.map(|value| line("group", cx.text("todos.people"), value, cx));
        lines.extend(related.map(IntoElement::into_any_element));
        let assign = assign.map(|value| line("person_add", cx.text("todos.assign"), value, cx));
        lines.extend(assign.map(IntoElement::into_any_element));
        let steps = self.item.parent.is_none();
        let steps = steps.then(|| self.draw_steps(window, cx));
        column()
            .size_full()
            .bg(paint.surface)
            .child(self.draw_head(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        column()
                            .id("detail-body")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px(px(16.))
                            .pt(px(12.))
                            .pb(px(24.))
                            .gap(px(20.))
                            .children(self.draw_meeting(cx).map(|part| part.flex_none()))
                            .child(self.draw_words(window, cx).flex_none())
                            .child(column().flex_none().gap(px(4.)).children(lines))
                            .children(steps.map(|steps| steps.flex_none()))
                            .children(
                                self.talk
                                    .as_ref()
                                    .map(|talk| div().flex_none().child(talk.view())),
                            )
                            .children(self.draw_assistant(cx).map(|part| part.flex_none()))
                            .children(self.draw_source(cx).map(|source| source.flex_none()))
                            .children(made.map(|made| made.flex_none())),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .named("detail")
    }
}
