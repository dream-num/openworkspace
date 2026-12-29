//! One lane of the board: its columns side by side, with what stands above and under their cards.

use gpui::{
    AnyElement, App, Context, IntoElement, SharedString, Window, div, linear_color_stop,
    linear_gradient, prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    look::over,
    parts::{
        Pressed, Worded, column, glyph, icon_button, menu_item, menu_words, row, small_button,
        wheeled,
    },
    tip::Tip,
};

use super::{Board, MOST, Slot, Title};
use crate::{
    goal::Record,
    work::{
        Work, label,
        model::{COLORS, Group, PLANNED},
        names::{add_button, summary},
        table::Moves,
        tone::{chevron, count, dot, tone},
    },
};

impl Board {
    fn width(&self) -> f32 {
        match self.room <= 720. {
            true => (self.room * 0.86).min(320.),
            false => ((self.room - 152.) / 4.).clamp(286., 326.),
        }
    }
    pub(super) fn draw_lane(
        &self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lane = &self.lanes[at];
        let work = self.work.read(cx);
        let is_plain = lane.head.is_none();
        let may_extend = work.can_edit() && work.group() == "stage";
        let columns = (0..lane.columns.len()).map(|one| self.draw_column(at, one, window, cx));
        let columns = columns.collect::<Vec<_>>();
        let extend = may_extend.then(|| self.draw_extend(self.lanes[at].id(), cx));
        div()
            .along()
            .gap(px(12.))
            .map(|line| match is_plain {
                true => line.items_start(),
                false => line.items_stretch().pt(px(8.)).pb(px(12.)),
            })
            .children(columns)
            .children(extend)
            .into_any_element()
    }
    /// The end of the stages, where another is added.
    fn draw_extend(&self, lane: &str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let naming = self.naming.as_ref();
        let naming = naming.filter(|(what, ..)| *what == Title::Stage(lane.to_owned(), None));
        let place = div().flex_none().py(px(5.));
        if let Some((_, form, _)) = naming {
            return place.child(div().w(px(245.)).child(form.clone()));
        }
        let lane = lane.to_owned();
        place.child(
            small_button(SharedString::from(format!("new-stage {lane}")))
                .ghost()
                .text_color(cx.paint().primary)
                .icon(glyph("add").size(px(16.)))
                .worded(label("stage", cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.name_stage(&lane, None, window, cx);
                }))
                .named("new-stage"),
        )
    }
    fn may_write(work: &Work, id: &str) -> bool {
        let by = work.group();
        let gates = work.table.gates.as_deref().unwrap_or_default();
        let is_held = by == "stage"
            && gates.iter().any(|gate| {
                gate.stage == id
                    && gate.task_id.is_none()
                    && (gate.field.is_some() || gate.approval.is_some())
            });
        work.can_edit()
            && work.list().is_some()
            && by != "state"
            && !Self::is_kept_elsewhere(work)
            && !is_held
            && (by != "owner" || work.model.person(id))
    }
    /// What a task needs before it may stand in a stage.
    fn needs(work: &Work, id: &str, cx: &App) -> Option<SharedString> {
        let gates = work.table.gates.as_deref().unwrap_or_default();
        let mut gates = gates.iter().filter(|_| work.group() == "stage");
        let gate = gates.find(|gate| gate.stage == id && gate.task_id.is_none())?;
        let owner = gate.owner.as_ref().and_then(|owner| {
            let mut people = work.model.people.iter();
            people.find(|(id, _)| id == owner).map(|(_, name)| name)
        });
        let field = gate.field.as_ref().and_then(|id| work.model.field(id));
        let parts = [
            owner.cloned(),
            field.map(|field| field.name.clone()),
            gate.approval
                .as_ref()
                .map(|_| cx.text("projects.nav.approvals").to_string()),
            (gate.dependencies == Some(true))
                .then(|| cx.text("projects.updates.predecessors").to_string()),
        ];
        let parts = parts.into_iter().flatten().collect::<Vec<_>>();
        (!parts.is_empty()).then(|| parts.join(" \u{b7} ").into())
    }

    fn draw_column(
        &self,
        lane: usize,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let (across, group) = (&self.lanes[lane], self.lanes[lane].columns[at].clone());
        let slot = Slot {
            lane: across.id().to_owned(),
            column: group.id.clone(),
        };
        let is_plain = across.head.is_none();
        let work = self.work.read(cx);
        let is_closed = work.folded.contains(&group.id);
        let ground = over(tone(&group.color, cx), 0.08, paint.surface);
        let base = over(paint.surface_container_low, 0.66, paint.surface);
        let target = self.target.as_ref().filter(|(there, _)| *there == slot);
        let is_last = target.is_some_and(|(_, before)| before.is_none())
            && work.view.sorts.is_empty()
            && !is_closed;
        let is_target = target.is_some();
        let most = match self.room <= 720. {
            true => (self.window * 0.68).max(380.),
            false => (self.window - 288.).max(370.),
        };
        let head = self.draw_head(&group, &slot, ground, cx);
        let body = (!is_closed).then(|| self.draw_cards(&group, &slot, is_last, window, cx));
        let (moves, drops) = (slot.clone(), slot);
        let is_moving = !self.moving.is_empty();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_shrink_0()
            .flex_basis(px(self.width()))
            .max_w(px(380.))
            .when(self.room <= 720. || !is_plain, |column| {
                column.max_w(px(self.width()))
            })
            .max_h(px(most))
            .when(is_moving && is_plain && !is_closed, |column| {
                column.min_h(px((self.window * 0.48).min(360.)))
            })
            .rounded(px(13.))
            .overflow_hidden()
            .bg(base)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .at_start()
                    .at_end()
                    .h(px(200.))
                    .rounded_t(px(13.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(ground, 0.),
                        linear_color_stop(base, 1.),
                    )),
            )
            .child(head)
            .children(body)
            .children(is_target.then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(13.))
                    .border_2()
                    .border_color(paint.primary)
            }))
            .on_drag_move(cx.listener(move |this, event, _, cx| this.carry(&moves, event, cx)))
            .on_drop(cx.listener(move |this, moves: &Moves, window, cx| {
                let target = this.target.take().filter(|(there, _)| *there == drops);
                let ids = match this.moving.is_empty() {
                    true => vec![moves.id.clone()],
                    false => std::mem::take(&mut this.moving),
                };
                if let Some((_, before)) = target {
                    this.put(ids, &drops, before, false, window, cx);
                }
            }))
            .named(format!("column {}", group.name))
            .into_any_element()
    }
    fn draw_head(
        &self,
        group: &Group,
        slot: &Slot,
        ground: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let is_closed = work.folded.contains(&group.id);
        let bar = row()
            .flex_none()
            .relative()
            .gap(px(2.))
            .px(px(8.))
            .py(px(6.))
            .rounded_t(px(13.))
            .when(is_closed, |bar| bar.rounded(px(13.)))
            .bg(ground);
        let what = Title::Stage(slot.lane.clone(), Some(group.id.clone()));
        let naming = self.naming.as_ref().filter(|(named, ..)| *named == what);
        if let Some((_, form, _)) = naming {
            return bar.child(form.clone()).into_any_element();
        }
        let limit = work.view.column_limit.filter(|limit| *limit > 0);
        let is_over = limit.is_some_and(|limit| group.items.len() as i64 > limit);
        let words = match limit {
            Some(limit) => format!("{} / {limit}", group.items.len()),
            None => group.items.len().to_string(),
        };
        let number = count(words, cx).id("count").when(is_over, |number| {
            number
                .text_color(paint.error)
                .border_1()
                .border_color(paint.error)
                .tip(label("limited", cx))
        });
        let id = group.id.clone();
        let fold = row()
            .id(SharedString::from(format!("fold {} {id}", slot.lane)))
            .relative()
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .px(px(6.))
            .py(px(5.))
            .rounded(px(8.))
            .text_size(px(14.))
            .font_weight(MEDIUM)
            .text_color(paint.on_surface)
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(group.name.clone())
            .aria_expanded(!is_closed)
            .pressed(paint.focus_ring)
            .hover(|fold| fold.bg(paint.state_hover))
            .child(chevron(!is_closed))
            .child(dot(&group.color, cx))
            .child(div().min_w_0().truncate().child(cut(group.name.clone())))
            .child(number)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.work.update(cx, |work, cx| {
                    let mut folded = work.folded.clone();
                    if !folded.remove(&id) {
                        folded.insert(id.clone());
                    }
                    work.fold(folded, cx);
                });
            }))
            .named(format!("fold {}", group.name));
        let quick = (Self::may_write(work, &group.id) && !is_closed).then(|| {
            let slot = slot.clone();
            let words = format!("{} \u{b7} {}", label("title", cx), group.name);
            icon_button(
                SharedString::from(format!("quick {} {}", slot.lane, slot.column)),
                "add",
                words,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.write(&slot, true, window, cx);
            }))
            .named(format!("quick {}", group.name))
        });
        let (board, own, lane) = (cx.entity(), group.clone(), slot.lane.clone());
        let words = format!("{} \u{b7} {}", label("group", cx), group.name);
        let menu = icon_button(
            SharedString::from(format!("menu {} {}", slot.lane, slot.column)),
            "more_horiz",
            words,
        )
        .text_color(paint.on_surface_variant)
        .dropdown_menu(move |menu, _, cx| column_menu(&board, &lane, &own, menu, cx));
        let menu = div()
            .relative()
            .flex_none()
            .child(menu)
            .named(format!("column-menu {}", group.name));
        bar.child(fold)
            .children(quick)
            .child(menu)
            .into_any_element()
    }
    fn draw_cards(
        &self,
        group: &Group,
        slot: &Slot,
        is_last: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let items = group.items.iter().map(|at| work.items[*at].clone());
        let items = items.collect::<Vec<_>>();
        let all = items.iter().collect::<Vec<_>>();
        let sum = work.view.aggregate.as_ref();
        let sum = sum.and_then(|_| summary(work, &all, false, cx));
        let sum = sum.map(|sum| sum.flex_none().mx(px(8.)).mb(px(10.)));
        let may_manage = self.goal_manages(cx);
        let needs = Self::needs(work, &group.id, cx).map(|words| {
            let (rules, id) = (self.rules.clone(), group.id.clone());
            div()
                .id(SharedString::from(format!("needs {}", group.id)))
                .relative()
                .flex_none()
                .mx(px(6.))
                .mb(px(10.))
                .text_size(px(12.))
                .line_height(px(18.6))
                .font_weight(MEDIUM)
                .text_color(match may_manage {
                    true => paint.primary,
                    false => paint.on_surface_variant,
                })
                .when(may_manage, |line| {
                    line.cursor_pointer()
                        .role(gpui::Role::Button)
                        .aria_label(words.clone())
                        .pressed(paint.focus_ring)
                        .hover(|line| line.underline())
                        .on_click(move |_, window, cx| rules(Some(id.clone()), window, cx))
                })
                .says(words)
                .named(format!("needs {}", group.name))
        });
        let may_write = Self::may_write(work, &group.id);
        let is_state = work.group() == "state";
        let writing = self.writing.as_ref().filter(|one| one.slot == *slot);
        let form = |is_first: bool| {
            let writing = writing.filter(|one| one.is_first == is_first);
            writing.map(|one| one.form.clone())
        };
        let (first, last) = (form(true), form(false));
        let limit = self.limits.get(slot).copied().unwrap_or(MOST);
        let is_moving = !self.moving.is_empty();
        let shown = items.iter().take(limit).enumerate();
        let cards = shown.map(|(at, item)| self.draw_card(item, at, group, slot, window, cx));
        let cards = cards.collect::<Vec<_>>();
        let more = (limit < items.len()).then(|| {
            let slot = slot.clone();
            row().mb(px(8.)).child(
                small_button("more")
                    .ghost()
                    .text_color(paint.primary)
                    .worded(label("more", cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.limits.insert(slot.clone(), limit + MOST);
                        cx.notify();
                    }))
                    .named(format!("more {}", group.name)),
            )
        });
        let none = (items.is_empty() && (is_moving || !may_write)).then(|| {
            div()
                .mb(px(6.))
                .px(px(10.))
                .py(px(24.))
                .rounded(px(10.))
                .border_1()
                .border_dashed()
                .border_color(paint.outline_variant)
                .text_center()
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .child(match is_state {
                    true => cx.text("projects.plan.noResults"),
                    false => label("drop", cx),
                })
        });
        let begin = (may_write && writing.is_none_or(|one| one.is_first)).then(|| {
            let slot = slot.clone();
            let id = format!("add {} {}", slot.lane, slot.column);
            row().justify_center().child(
                add_button(id, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.write(&slot, false, window, cx);
                    }))
                    .named(format!("add-to {}", group.name)),
            )
        });
        let tail = is_last.then(|| div().flex_none().h(px(3.)).rounded_full().bg(paint.primary));
        let Some(scroll) = self.slots.get(slot) else {
            return div().into_any_element();
        };
        let wheel = SharedString::from(format!("wheel {} {}", slot.lane, slot.column));
        let cards = column()
            .id(SharedString::from(format!(
                "cards {} {}",
                slot.lane, slot.column
            )))
            .size_full()
            .px(px(8.))
            // The line above the first card needs the room.
            .pt(px(4.))
            .pb(px(8.))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .children(sum)
            .children(needs)
            .children(first)
            .children(cards)
            .children(more)
            .children(none)
            .children(last)
            .children(begin)
            .children(tail);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_shrink(1.)
            .min_h_0()
            .child(wheeled(wheel, scroll, cards.flex_shrink(1.).min_h_0()))
            .child(div().absolute().inset_0().vertical_scrollbar(scroll))
            .into_any_element()
    }
    fn goal_manages(&self, cx: &App) -> bool {
        self.work.read(cx).current.manages()
    }
}

/// What can be done with a column.
fn column_menu(
    board: &gpui::Entity<Board>,
    lane: &str,
    group: &Group,
    menu: PopupMenu,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let state = board.read(cx);
    let work = state.work.read(cx);
    let (id, name) = (group.id.clone(), group.name.clone());
    let mut menu = menu.max_w(px(320.));
    if work.can_edit() && work.group() == "stage" && !id.is_empty() {
        if state.goal_manages(cx) && id != PLANNED {
            let (rules, id) = (state.rules.clone(), id.clone());
            let words = cx.text("projects.updates.rules");
            menu = menu.item(
                menu_words("stage-rules", words)
                    .on_click(move |_, window, cx| rules(Some(id.clone()), window, cx)),
            );
        }
        let words = format!("{} \u{b7} {name}", label("edit", cx));
        let (renames, lane, stage) = (board.clone(), lane.to_owned(), (id.clone(), name));
        menu = menu.item(menu_item("rename-stage", "edit", words).on_click(
            move |_, window, cx| {
                renames.update(cx, |board, cx| {
                    board.name_stage(&lane, Some(stage.clone()), window, cx);
                });
            },
        ));
        let (paints, stage, now) = (state.work.clone(), id.clone(), group.color.clone());
        menu = menu.item(PopupMenuItem::element(move |_, cx| {
            let paint = cx.paint();
            let is_busy = paints.read(cx).is_busy(cx);
            let colors = COLORS.into_iter().enumerate().map(|(at, color)| {
                let (work, stage) = (paints.clone(), stage.clone());
                let words = format!("{} {}", label("color", cx), at + 1);
                let is_on = now == color;
                row()
                    .id(color)
                    .relative()
                    .flex_none()
                    .justify_center()
                    .size(px(20.))
                    .rounded_full()
                    .bg(tone(color, cx))
                    .cursor_pointer()
                    .role(gpui::Role::Button)
                    .aria_label(words)
                    .hover(|dot| dot.opacity(0.8))
                    .when(is_on, |dot| {
                        // The ring stands apart from the dot.
                        dot.border_2()
                            .border_color(paint.raised())
                            .shadow(vec![gpui::BoxShadow {
                                color: paint.on_surface,
                                offset: gpui::Point::default(),
                                blur_radius: px(0.),
                                spread_radius: px(2.),
                                inset: false,
                            }])
                    })
                    .when(!is_busy, |dot| {
                        dot.on_click(move |_, window, cx| {
                            work.update(cx, |work, cx| {
                                let mut table = (*work.table).clone();
                                let mut stages = table.stages.iter_mut();
                                if let Some(one) = stages.find(|one| one.id == stage) {
                                    one.color = color.into();
                                }
                                work.write(table, window, cx, |_, _, _| {});
                            });
                        })
                    })
                    .named(format!("tone {color}"))
            });
            row()
                .py(px(6.))
                .gap(px(7.))
                .children(colors.collect::<Vec<_>>())
        }));
    }
    let hides = state.work.clone();
    menu.item(
        menu_item("hide-stage", "visibility_off", label("hide", cx)).on_click(move |_, _, cx| {
            hides.update(cx, |work, cx| {
                work.update(|view| view.hidden.push(id.clone()), cx);
            });
        }),
    )
}
