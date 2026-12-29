//! One card of the board.

use gpui::{
    Anchor, AnyElement, App, ClickEvent, Context, IntoElement, SharedString, Window, canvas, div,
    prelude::*, px,
};
use gpui_component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words,
    look::over,
    parts::{menu_choice, menu_item, menu_line, row, symbol, tiny_icon_button},
    tip::Tip,
};

use super::{Board, Slot, Title};
use crate::{
    bits::short_day,
    sources::{Item, Kind},
    work::{
        Work,
        cells::{Due, Look, cell, ring},
        label,
        model::{Group, columns_of},
        popup::popup,
        table::{Ghost, Moves},
        tone::{bare_tag, dot, tone},
    },
};

/// Whether a task is late by now: the page draws its day in red.
fn is_late(work: &Work, item: &Item) -> bool {
    work.model.values(item, "state").first().map(String::as_str) == Some("late")
}

impl Board {
    pub(super) fn draw_card(
        &self,
        item: &Item,
        at: usize,
        group: &Group,
        slot: &Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let id = item.id.clone();
        let is_open = item.status == "open";
        let may_name = work.can_edit() && item.editable && is_open;
        let what = Title::Task(id.clone());
        let naming = self.naming.as_ref().filter(|(named, ..)| *named == what);
        let naming = naming.map(|(_, form, _)| form.clone());
        let is_named = naming.is_some();
        let is_chosen = work.selected.contains(&id);
        let is_sorted = !work.view.sorts.is_empty();
        let is_before = !is_sorted
            && self
                .target
                .as_ref()
                .is_some_and(|(there, before)| there == slot && before.as_ref() == Some(&id));
        let is_moving = self.moving.contains(&id);
        let may_move = Self::may_move(work, item) && !work.is_busy(cx) && !is_named;
        let has_keys = self.at.as_ref() == Some(&id)
            && self.focus.is_focused(window)
            && window.last_input_was_keyboard();
        let edge = work.model.color(item, &work.view);
        let edge = edge.map(|color| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .at_start()
                .w(px(3.))
                .rounded_s(px(9.))
                .bg(tone(&color, cx))
        });
        let head = self.draw_title(item, at, group, slot, (may_name, naming), cx);
        let badges = self.draw_badges(item, cx);
        let foot = self.draw_foot(item, cx);
        let quiet_line = paint.outline_variant.opacity(0.68);
        let places = self.places.clone();
        let place = {
            let id = id.clone();
            canvas(
                move |bounds, _, _| {
                    places.borrow_mut().insert(id, bounds);
                },
                |_, (), _, _| {},
            )
            .absolute()
            .size_full()
        };
        let (opened, board) = (item.clone(), cx.entity());
        let moves = Moves {
            id: id.clone(),
            title: item.title.clone().into(),
        };
        let card = div()
            .id(SharedString::from(format!("card {id}")))
            .group("card")
            .relative()
            .flex()
            .flex_col()
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(match is_chosen {
                true => paint.primary,
                false => quiet_line,
            })
            .bg(match is_chosen {
                true => over(paint.primary, 0.05, paint.surface),
                false => paint.surface,
            })
            .shadow_xs()
            .hover(|card| {
                let card = card.shadow_sm();
                match is_chosen {
                    true => card,
                    false => card.border_color(paint.outline_variant),
                }
            })
            .when(has_keys, |card| {
                card.border_color(paint.focus_ring).shadow_sm()
            })
            .when(is_moving, |card| card.opacity(0.45))
            .child(place)
            .children(edge)
            .child(head)
            .children(badges)
            .children(foot)
            .when(!is_named, |card| {
                card.cursor_pointer().on_click(cx.listener(
                    move |this, event: &ClickEvent, window, cx| {
                        let keys = event.modifiers();
                        this.at = Some(opened.id.clone());
                        window.focus(&this.focus, cx);
                        let work = this.work.read(cx);
                        if work.can_edit() && (keys.shift || keys.secondary(cx)) {
                            let mut ids = work.selected.clone();
                            match ids.iter().position(|one| *one == opened.id) {
                                Some(at) => {
                                    ids.remove(at);
                                }
                                None => ids.push(opened.id.clone()),
                            }
                            this.work.update(cx, |work, cx| work.select(ids, cx));
                        } else {
                            (this.opens.clone())(&opened, window, cx);
                        }
                    },
                ))
            })
            .when(may_move, |card| {
                card.on_drag(moves, move |moves, _, _, cx| {
                    let title = moves.title.clone();
                    board.update(cx, |board, cx| {
                        board.moving = board.along(&moves.id, cx);
                        cx.notify();
                    });
                    cx.new(|_| Ghost(title))
                })
            })
            .named(format!("card {}", item.title));
        div()
            .relative()
            .flex_none()
            .mb(px(8.))
            .children(is_before.then(|| {
                div()
                    .absolute()
                    .at_start()
                    .at_end()
                    .top(px(-6.))
                    .h(px(3.))
                    .rounded_full()
                    .bg(paint.primary)
            }))
            .child(card)
            .into_any_element()
    }
    fn draw_title(
        &self,
        item: &Item,
        at: usize,
        group: &Group,
        slot: &Slot,
        (may_name, naming): (bool, Option<gpui::Entity<super::Naming>>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let line = div().along().items_start().gap(px(8.));
        if let Some(naming) = naming {
            return line.child(naming).into_any_element();
        }
        let is_done = item.status == "done";
        let title = div()
            .id("title")
            .flex_1()
            .min_w_0()
            .text_size(px(14.))
            .line_height(px(21.))
            .font_weight(MEDIUM)
            .text_color(match is_done {
                true => paint.on_surface_variant,
                false => paint.on_surface,
            })
            .when(is_done, |title| title.line_through())
            .hover(|title| title.text_color(paint.primary))
            .says(item.title.clone());
        let edit = (may_name && self.room > 720.).then(|| {
            let task = item.clone();
            let words = format!("{} \u{b7} {}", label("edit", cx), item.title);
            div()
                .flex_none()
                .invisible()
                .group_hover("card", |edit| edit.visible())
                .child(
                    tiny_icon_button("edit", "edit", words)
                        .text_color(paint.on_surface_variant)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.rename(&task, window, cx);
                        }))
                        .named(format!("rename {}", item.title)),
                )
        });
        let menu = self.work.read(cx).can_edit().then(|| {
            let words = format!("{} \u{b7} {}", label("move", cx), item.title);
            let (board, task) = (cx.entity(), item.clone());
            let (group, slot) = (group.clone(), slot.clone());
            let menu = tiny_icon_button("card-menu", "more_horiz", words)
                .text_color(paint.on_surface_variant)
                .dropdown_menu(move |menu, _, cx| {
                    card_menu(&board, &task, at, &group, &slot, menu, cx)
                });
            apart("menu")
                .relative()
                .flex_none()
                .me(px(-4.))
                .child(menu)
                .named(format!("card-menu {}", item.title))
        });
        line.child(
            div()
                .flex_none()
                .pt(px(2.))
                .child(ring(&self.work, item, cx)),
        )
        .child(title)
        .children(edit)
        .children(menu)
        .into_any_element()
    }
    fn draw_badges(&self, item: &Item, cx: &App) -> Option<AnyElement> {
        let work = self.work.read(cx);
        let model = &work.model;
        let by = work.group();
        let columns = columns_of(&work.view, &model.fields);
        let shows = |key: &str| columns.iter().any(|one| one.field == key);
        let mut badges = vec![];
        for column in &columns {
            let key = column.field.as_str();
            if key == by || ["state", "due", "owner"].contains(&key) {
                continue;
            }
            if model.values(item, key).is_empty() {
                continue;
            }
            let place = format!("card {} {key}", item.id);
            let shown = cell(&self.cells, place, item, key, Look::Card, cx);
            badges.push(
                apart(key)
                    .max_w_full()
                    .tip(model.name(key))
                    .child(shown)
                    .into_any_element(),
            );
        }
        let mut tag = |id: &'static str, color: &str, words: SharedString| {
            badges.push(
                bare_tag(color, cx)
                    .id(id)
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .says(words)
                    .into_any_element(),
            );
        };
        if model.progress.contains_key(&item.id) && !shows("children") {
            let done = model.values(item, "children").into_iter().next();
            tag("children", "teal", done.unwrap_or_default().into());
        }
        if model.blocked.contains(&item.id) && !shows("blocked") {
            tag("blocked", "orange", label("blocked", cx));
        }
        if item.status == "pending" {
            tag("pending", "yellow", label("pending", cx));
        }
        (!badges.is_empty()).then(|| {
            row()
                .flex_wrap()
                .gap(px(6.))
                .mt(px(10.))
                .children(badges)
                .into_any_element()
        })
    }
    fn draw_foot(&self, item: &Item, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let columns = columns_of(&work.view, &work.model.fields);
        let shows = |key: &str| columns.iter().any(|one| one.field == key);
        let owner = (shows("owner") && work.group() != "owner").then(|| {
            let place = format!("card {} owner", item.id);
            let shown = cell(&self.cells, place, item, "owner", Look::Card, cx);
            apart("owner").min_w_0().child(shown)
        });
        let day = shows("due").then(|| self.draw_day(item, cx)).flatten();
        if owner.is_none() && day.is_none() {
            return None;
        }
        Some(
            row()
                .mt(px(10.))
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .children(owner)
                .child(div().flex_1())
                .children(day)
                .into_any_element(),
        )
    }
    /// The day a task is due, and the form that changes it.
    fn draw_day(&self, item: &Item, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let may = work.can_edit() && item.editable && item.status == "open";
        let at = item.due.or(item.start);
        if at.is_none() && (!may || item.kind != Kind::Task) {
            return None;
        }
        let today = match item.due_zone.as_deref() {
            Some(zone) => jiff::tz::TimeZone::get(zone).ok(),
            None => None,
        };
        let today = match today {
            Some(zone) => zone.to_datetime(jiff::Timestamp::now()).date(),
            None => cx.clock().now().date(),
        };
        let is_today = item.due_date.as_ref() == Some(&today.to_string());
        let words = at.map(|at| match is_today {
            true => cx.text("projects.month.today"),
            false => short_day(at, cx).into(),
        });
        let icon = symbol("calendar_month").size(px(14.)).flex_none();
        let icon = match at {
            Some(_) => icon.into_any_element(),
            None => div()
                .p(px(3.))
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(paint.outline)
                .child(icon)
                .into_any_element(),
        };
        let line = row()
            .flex_none()
            .gap(px(5.))
            .text_size(px(12.))
            .whitespace_nowrap()
            .text_color(match is_late(work, item) {
                true => paint.error,
                false => paint.on_surface_variant,
            })
            .child(icon)
            .children(words);
        if !may {
            return Some(line.into_any_element());
        }
        let mut called = format!(
            "{} \u{b7} {}",
            cx.text("projects.links.deadline"),
            item.title
        );
        if let Some(day) = &item.due_date {
            called = format!("{called} \u{b7} {day}");
        }
        let task = item.clone();
        let line = line
            .id("day")
            .relative()
            .p(px(5.))
            .me(px(-5.))
            .rounded(px(7.))
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(called)
            .hover(|line| line.bg(paint.state_hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.work.update(cx, |work, cx| work.fail(None, cx));
                let (work, task) = (this.work.clone(), task.clone());
                let id = task.id.clone();
                let form = cx.new(|cx| Due::new(work, task, window, cx));
                let heard = cx.subscribe(&form, |this, _, _: &gpui::DismissEvent, cx| {
                    this.due = None;
                    cx.notify();
                });
                let focus = gpui::Focusable::focus_handle(&form, cx);
                window.focus(&focus, cx);
                this.due = Some((id, form, heard));
                cx.notify();
            }))
            .named(format!("day {}", item.title));
        let due = self.due.as_ref().filter(|(id, ..)| *id == item.id);
        let board = cx.entity().downgrade();
        let closed = move |_: &mut Window, cx: &mut App| {
            let _ = board.update(cx, |board, cx| {
                board.due = None;
                cx.notify();
            });
        };
        let form = popup(
            format!("due {}", item.id),
            line,
            due.map(|(_, form, _)| form),
            (Anchor::TopRight, 260.),
            closed,
            cx,
        );
        Some(apart("due").flex_none().child(form).into_any_element())
    }
}
/// What is pressed inside a card for itself, and does not open the card.
fn apart(id: &str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id.to_owned()))
        .on_click(|_, _, cx| cx.stop_propagation())
}

/// Everything that can be done with a card without dragging it.
fn card_menu(
    board: &gpui::Entity<Board>,
    item: &Item,
    at: usize,
    group: &Group,
    slot: &Slot,
    menu: PopupMenu,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let state = board.read(cx);
    let work = state.work.read(cx);
    let mut menu = menu.scrollable(true).max_h(px(420.)).max_w(px(320.));
    if item.editable && item.status == "open" {
        let (board, task) = (board.clone(), item.clone());
        let edit = menu_item("edit", "edit", label("edit", cx));
        menu = menu.item(edit.on_click(move |_, window, cx| {
            board.update(cx, |board, cx| board.rename(&task, window, cx));
        }));
    }
    if item.kind == Kind::Task {
        let is_on = work.selected.contains(&item.id);
        let (chooses, id) = (state.work.clone(), item.id.clone());
        let choose = menu_choice("select", label("select", cx), is_on);
        menu = menu.item(choose.on_click(move |_, _, cx| {
            chooses.update(cx, |work, cx| {
                let mut ids = work.selected.clone();
                ids.retain(|one| *one != id);
                if !is_on {
                    ids.push(id.clone());
                }
                work.select(ids, cx);
            });
        }));
    }
    if !Board::may_move(work, item) {
        return menu;
    }
    let put = |slot: Slot, before: Option<String>| {
        let (board, id) = (board.clone(), item.id.clone());
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            let (ids, before) = (vec![id.clone()], before.clone());
            board.update(cx, |board, cx| {
                board.put(ids, &slot, before, true, window, cx);
            });
        }
    };
    if work.view.sorts.is_empty() {
        let id_at = |at: usize| group.items.get(at).map(|at| work.items[*at].id.clone());
        let above = at.checked_sub(1).and_then(id_at);
        menu = menu
            .item(
                menu_item("up", "arrow_upward", label("up", cx))
                    .disabled(at == 0)
                    .on_click(put(slot.clone(), above)),
            )
            .item(
                menu_item("down", "arrow_downward", label("down", cx))
                    .disabled(at + 1 == group.items.len())
                    .on_click(put(slot.clone(), id_at(at + 2))),
            );
    }
    menu = menu.label(label("move", cx));
    let lane = state.lanes.iter().find(|lane| lane.id() == slot.lane);
    let by_person = work.group() == "owner";
    for other in lane.iter().flat_map(|lane| &lane.columns) {
        if other.id == group.id || (by_person && !work.model.person(&other.id)) {
            continue;
        }
        let to = Slot {
            lane: slot.lane.clone(),
            column: other.id.clone(),
        };
        let (name, color) = (other.name.clone(), other.color.clone());
        let entry = PopupMenuItem::element(move |_, cx| {
            menu_line()
                .gap(px(10.))
                .child(dot(&color, cx))
                .child(div().min_w_0().says(name.clone()))
                .named(format!("move-to {name}"))
        });
        menu = menu.item(
            entry
                .accessibility_label(other.name.clone())
                .on_click(put(to, None)),
        );
    }
    menu
}
