//! What the table looks like: its rows with the title that stays, its groups, and what it says while it is empty.

use gpui::{
    AnyElement, App, Context, Div, IntoElement, MouseButton, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use gpui_component::{button::ButtonVariants, menu::ContextMenuExt, menu::DropdownMenu};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words,
    cut::{cut, cut_in},
    look::over,
    parts::{Pressed, Worded, column, glyph, row, small_button, symbol, tiny_icon_button},
};

use super::{
    Ghost, Hold, Moves, Spot, WorkTable,
    reckon::{HEAD, What},
};
use crate::{
    axis::{State, state},
    bits::short_day,
    sources::{Item, Kind},
    work::{
        cells::{self, Look},
        grid, label,
        model::Stands,
        names::{add_button, summary},
        tone::{chevron, count, dot, tone},
    },
};

/// How a cell is named among all that are drawn.
pub fn place(item: &Item, key: &str) -> SharedString {
    format!("{} {key}", item.key()).into()
}
/// When something is, in the words of the column of dates.
pub fn dates(item: &Item, cx: &App) -> SharedString {
    let clock = cx.clock();
    let Some(start) = item.start else {
        return cx.text("projects.plan.unscheduled");
    };
    let first = short_day(start, cx);
    let Some(end) = item.end else {
        let day = match item.all_day {
            true => first,
            false => format!("{first} {}", clock.time(start)),
        };
        return cx.text_with("projects.plan.due", &[("date", day.into())]);
    };
    let last = short_day(end - i64::from(item.all_day), cx);
    let words = if first != last {
        format!("{first} \u{2013} {last}")
    } else if item.all_day {
        first
    } else {
        let (start, end) = (clock.time(start), clock.time(end));
        format!("{first} \u{b7} {start} \u{2013} {end}")
    };
    words.into()
}

impl WorkTable {
    /// Whether a task can be written in place.
    pub(super) fn may_write(&self, item: &Item, cx: &App) -> bool {
        let work = self.work.read(cx);
        work.can_edit() && item.kind == Kind::Task && item.editable && item.status == "open"
    }

    pub(super) fn draw_rows(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (_, top) = self.scrolled();
        let shown = self.lines.shown(top, top + self.high());
        let (left, _) = self.scrolled();
        let drawn = shown.map(|at| {
            let line = self.lines.lines[at].clone();
            let place = div()
                .absolute()
                .top(px(HEAD + line.top))
                .at_start()
                .h(px(line.high))
                .w(px(self.columns.total.max(self.room)));
            let inner = match &line.what {
                What::Heading => self.draw_heading(line.group, left, cx),
                What::Row { stands, row } => self.draw_row(stands, *row, left, window, cx),
                What::Under(_) => self.draw_making(left, cx),
                What::Add => self.draw_add(line.group, left, cx),
            };
            let drop = (self.over == Some(at)).then(|| {
                div()
                    .absolute()
                    .top_0()
                    .at_start()
                    .at_end()
                    .h(px(2.))
                    .bg(cx.paint().primary)
            });
            place.child(inner).children(drop).into_any_element()
        });
        drawn.collect()
    }

    fn draw_heading(&self, group: usize, left: f32, cx: &mut Context<Self>) -> AnyElement {
        let (paint, group) = (cx.paint(), &self.groups[group]);
        let work = self.work.read(cx);
        let is_closed = work.folded.contains(&group.key);
        let indent = group.path.len().saturating_sub(1) as f32 * 20.;
        let sums = work.view.aggregate.is_some()
            || (group
                .path
                .last()
                .is_some_and(|(field, _)| field == "parentTask")
                && !group.id.is_empty());
        let items = group.items.iter().map(|at| &work.items[*at]);
        let items = items.collect::<Vec<_>>();
        let sum = sums.then(|| summary(work, &items, false, cx)).flatten();
        let id = group.key.clone();
        let hover = over(paint.primary, 0.09, paint.surface);
        div()
            .id(SharedString::from(format!("group {}", group.key)))
            .size_full()
            .relative()
            .cursor_pointer()
            .border_t_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .hover(|line| line.bg(hover))
            .pressed(paint.focus_ring)
            .role(gpui::Role::Button)
            .aria_label(group.name.clone())
            .aria_expanded(!is_closed)
            .on_click(cx.listener(move |this, _, _, cx| this.fold_group(&id, cx)))
            .child(
                row()
                    .absolute()
                    .left(px(left + indent))
                    .top_0()
                    .h_full()
                    .max_w(px((self.room - indent).max(0.)))
                    .px(px(12.))
                    .gap(px(8.))
                    .text_size(px(13.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface)
                    .child(chevron(!is_closed))
                    .children(group.path.last().filter(|_| indent > 0.).map(|(field, _)| {
                        div()
                            .text_color(paint.on_surface_variant)
                            .child(work.model.name(field))
                    }))
                    .child(dot(&group.color, cx))
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px(520.))
                            .truncate()
                            .child(cut(group.name.clone())),
                    )
                    .child(count(group.items.len().to_string(), cx))
                    .children(sum),
            )
            .named(format!("group {}", group.name))
            .into_any_element()
    }
    fn draw_add(&self, group: usize, left: f32, cx: &mut Context<Self>) -> AnyElement {
        let (paint, id) = (cx.paint(), self.groups[group].key.clone());
        if matches!(&self.making, Some((Spot::In(at), ..)) if *at == id) {
            return self.draw_making(left, cx);
        }
        let named = format!("add-to {}", self.groups[group].name);
        div()
            .relative()
            .size_full()
            .border_t_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .child(
                row()
                    .absolute()
                    .left(px(left
                        + 12.
                        + self.groups[group].path.len().saturating_sub(1) as f32
                            * 20.))
                    .top_0()
                    .h_full()
                    .child(
                        add_button(format!("add {id}"), cx)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.make(Spot::In(id.clone()), window, cx);
                            }))
                            .named(named),
                    ),
            )
            .into_any_element()
    }
    fn draw_making(&self, left: f32, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let making = self.making.as_ref().map(|(_, making, _)| making.clone());
        div()
            .relative()
            .size_full()
            .border_t_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .child(
                div()
                    .absolute()
                    .left(px(left + 10.))
                    .top(px(4.))
                    .children(making),
            )
            .into_any_element()
    }

    fn draw_row(
        &self,
        stands: &Stands,
        at: usize,
        left: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let item = self.work.read(cx).items[stands.item].clone();
        let columns = &self.columns;

        let is_named = self.naming.as_ref().is_some_and(|(id, ..)| *id == item.id);
        let cell = |column: usize, cx: &mut Context<Self>| {
            self.draw_cell(&item, (at, column), window, cx)
                .absolute()
                .top_0()
                .left(px(columns.edges[column]))
                .w(px(columns.widths[column]))
                .h_full()
        };
        let free = columns
            .visible(left, self.room)
            .map(|column| cell(column, cx));
        let free = free.collect::<Vec<_>>();
        let kept = (0..columns.frozen).map(|column| cell(column, cx));
        let kept = kept.collect::<Vec<_>>();
        let title = self.draw_title(&item, stands, at, cx);
        let boundary = columns.edges[columns.frozen];
        let kept = div()
            .absolute()
            .top_0()
            .left(px(if columns.is_wide { left } else { 0. }))
            .w(px(boundary))
            .h_full()
            .bg(paint.surface)
            .children(columns.is_divided.then(|| edge_shadow(cx)))
            .child(title)
            .children(kept);
        let line = div()
            .id(SharedString::from(item.key()))
            .group("row")
            .relative()
            .size_full()
            .border_t_1()
            .border_color(paint.outline_variant)
            .text_size(px(13.))
            .text_color(paint.on_surface_variant)
            .bg(paint.surface)
            .hover(|line| line.bg(over(paint.on_surface, 0.05, paint.surface)))
            .children(free)
            .child(kept);
        if item.kind != Kind::Task || is_named {
            return line.named(format!("row {}", item.title)).into_any_element();
        }
        let table = cx.entity();
        let id = item.id.clone();
        let line = line.context_menu(move |menu, window, cx| {
            table.update(cx, |table, cx| {
                table.row_menu(&id, Some(at), menu, window, cx)
            })
        });
        div()
            .relative()
            .size_full()
            .child(line)
            .named(format!("row {}", item.title))
            .into_any_element()
    }

    fn draw_title(
        &self,
        item: &Item,
        stands: &Stands,
        at: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let is_wide = self.columns.is_wide;
        let how = state(item);
        let may_write = self.may_write(item, cx);
        let is_task = item.kind == Kind::Task;
        let tick = cells::tick(&self.work, item, cx);
        let is_ticked = work.selected.contains(&item.id);
        let digits = self.lines.rows.len().to_string().len().max(2);
        let number = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .when(is_ticked, Styled::invisible)
            .when(tick.is_some(), |number| {
                number.group_hover("row", Styled::invisible)
            })
            .child((at + 1).to_string());
        let index = row()
            .relative()
            .flex_none()
            .justify_center()
            .w(px((digits as f32 * 7.).max(22.)))
            .h(px(22.))
            .child(number)
            .children(tick.map(|tick| {
                div()
                    .when(!is_ticked, |tick| {
                        tick.invisible().group_hover("row", |tick| tick.visible())
                    })
                    .child(tick)
            }));
        let slot = self.lines.is_tree.then(|| {
            let step = if is_wide { 18. } else { 10. };
            let id = item.id.clone();
            let is_open = !self.folded.contains(&item.id);
            let called = format!("{} \u{b7} {}", label("children", cx), item.title);
            let turn = stands.branch.then(|| {
                tiny_icon_button(
                    SharedString::from(format!("tree {id}")),
                    if is_open {
                        "keyboard_arrow_down"
                    } else {
                        "chevron_right"
                    },
                    SharedString::from(called),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.fold_task(&id, cx);
                }))
                .named(format!("tree {}", item.title))
            });
            let depth = stands.depth.min(4);
            // A line for each task it stands under, below the arrow that closes that one.
            let lines = (0..depth).map(|above| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(above as f32 * step + 12.))
                    .w(px(1.))
                    .bg(paint.outline_variant)
            });
            row()
                .relative()
                .flex_none()
                .h_full()
                .w(px(24. + depth as f32 * step))
                .justify_to_end()
                .children(lines)
                .child(row().justify_center().size(px(24.)).children(turn))
        });
        let sign = match (item.kind, item.meets) {
            (Kind::Task, _) => cells::ring(&self.work, item, cx),
            (_, true) => symbol("videocam")
                .size(px(18.))
                .flex_none()
                .into_any_element(),
            _ => symbol("calendar_month")
                .size(px(18.))
                .flex_none()
                .into_any_element(),
        };
        let tint = work.model.color(item, &work.view);
        let naming = self.naming.as_ref().filter(|(id, ..)| *id == item.id);
        let base = row()
            .id("title")
            .relative()
            .h_full()
            .w(px(self.columns.edges[0]))
            .gap(px(if is_wide { 5. } else { 4. }))
            .px(px(if is_wide { 9. } else { 6. }))
            .border_s(px(3.))
            .border_color(tint.map_or(gpui::transparent_black(), |tint| tone(&tint, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.range.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, _| this.pressed = None),
            )
            .child(index)
            .children(slot)
            .child(sign);
        if let Some((_, naming, _)) = naming {
            return base.child(naming.clone());
        }
        let (opens, shown) = (self.opens.clone(), item.clone());
        let is_done = how == State::Done;
        let title = div()
            .id("name")
            .relative()
            .flex_1()
            .min_w_0()
            .rounded(px(4.))
            .cursor_pointer()
            .role(gpui::Role::Link)
            .aria_label(item.title.clone())
            .pressed(paint.focus_ring)
            .text_size(px(if is_wide { 14. } else { 13. }))
            .line_height(px(if is_wide { 21. } else { 17. }))
            .text_color(if is_done {
                paint.on_surface_variant
            } else {
                paint.on_surface
            })
            .when(is_done, |name| name.line_through())
            .hover(|name| name.text_color(paint.primary).underline())
            .map(|name| match is_wide {
                true => name.truncate().child(cut(item.title.clone())),
                false => name.child(cut_in(item.title.clone(), 2)),
            })
            .on_key_down({
                let id = item.id.clone();
                cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if may_write && event.keystroke.key == "f2" {
                        cx.stop_propagation();
                        this.rename(&id, window, cx);
                    }
                })
            })
            .on_click(move |_, window, cx| opens(&shown, window, cx))
            .named(format!("open {}", item.title));
        let under = work.model.progress.get(&item.id).filter(|_| is_task);
        let under = under.map(|(done, all)| {
            use ows_ui::tip::Tip;
            count(format!("{done}/{all}"), cx)
                .px(px(if is_wide { 3. } else { 1. }))
                .id("under")
                .tip(label("children", cx))
        });
        let can_move = is_task
            && is_wide
            && work.can_edit()
            && !work.grouped_by("state")
            && (work.view.sorts.is_empty() || !work.group().is_empty());
        let handle = can_move.then(|| {
            use ows_ui::tip::Tip;
            let moves = Moves {
                id: item.id.clone(),
                title: item.title.clone().into(),
            };
            div()
                .id("handle")
                .flex_none()
                .invisible()
                .group_hover("row", |handle| handle.visible())
                .cursor_grab()
                .tip(label("moveRow", cx))
                .child(symbol("drag_indicator").size(px(16.)))
                .when(!work.is_busy(cx), |handle| {
                    handle.on_drag(moves, |moves, _, _, cx| {
                        cx.new(|_| Ghost(moves.title.clone()))
                    })
                })
                .named(format!("move {}", item.title))
        });
        let menu = is_task.then(|| {
            let (table, id) = (cx.entity(), item.id.clone());
            let called = format!("{} \u{b7} {}", label("rowMenu", cx), item.title);
            let button = tiny_icon_button(
                SharedString::from(format!("menu {id}")),
                "more_horiz",
                SharedString::from(called),
            )
            .dropdown_menu(move |menu, window, cx| {
                table.update(cx, |table, cx| table.row_menu(&id, None, menu, window, cx))
            });
            div()
                .relative()
                .flex_none()
                .invisible()
                .group_hover("row", |menu| menu.visible())
                .child(button)
                .named(format!("menu {}", item.title))
        });
        let edit = (may_write && is_wide).then(|| {
            let id = item.id.clone();
            let called = format!("{} \u{b7} {}", label("edit", cx), item.title);
            let button = tiny_icon_button(
                SharedString::from(format!("rename {id}")),
                "edit",
                SharedString::from(called),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.rename(&id, window, cx);
            }));
            div()
                .relative()
                .flex_none()
                .invisible()
                .group_hover("row", |edit| edit.visible())
                .child(button)
                .named(format!("rename {}", item.title))
        });
        base.child(title)
            .children(under)
            .children(handle)
            .children(menu)
            .children(edit)
    }

    fn draw_cell(
        &self,
        item: &Item,
        at: (usize, usize),
        _: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let (row_at, column) = at;
        let key = &self.columns.keys[column];
        let work = self.work.read(cx);
        let is_right = self.columns.right[column];
        let is_frozen = column < self.columns.frozen;
        let is_last = column + 1 == self.columns.keys.len();
        let is_edge = self.columns.is_divided && column + 1 == self.columns.frozen;
        let around = self.range.as_ref().and_then(|range| range.around(at));
        let is_task = item.kind == Kind::Task;
        let inner = if key == "due" {
            let words = dates(item, cx);
            if self.may_write(item, cx) {
                let at = place(item, key);
                let (state, shown, here) = (self.cells.clone(), item.clone(), at.clone());
                let tint = match item.start {
                    None => paint.primary,
                    Some(_) => paint.on_surface_variant,
                };
                let trigger = row()
                    .id("dates")
                    .role(gpui::Role::Button)
                    .aria_label(words.clone())
                    .min_w_0()
                    .w_full()
                    .h(px(28.))
                    .mx(px(-4.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_color(tint)
                    .hover(|press| press.bg(paint.surface_tonal).text_color(paint.primary))
                    .child(
                        div()
                            .min_w_0()
                            .max_w_full()
                            .truncate()
                            .rounded(px(7.))
                            .px(px(5.))
                            .py(px(4.))
                            .when(item.start.is_none(), |label| label.bg(paint.surface_tonal))
                            .child(cut(words)),
                    )
                    .on_click(move |event, window, cx| {
                        let keys = event.modifiers();
                        if !keys.shift && !keys.secondary(cx) {
                            state.update(cx, |cells, cx| {
                                cells.open(here.clone(), &shown, "due", window, cx)
                            });
                        }
                    });
                let editor = self.cells.read(cx).editor(&at);
                let cells = self.cells.clone();
                let close = move |window: &mut Window, cx: &mut App| {
                    cells.update(cx, |cells, cx| cells.close(window, cx))
                };
                let control = crate::work::popup::popup(
                    at,
                    trigger,
                    editor,
                    (gpui::Anchor::TopLeft, 396.),
                    close,
                    cx,
                );
                div()
                    .relative()
                    .min_w_0()
                    .w_full()
                    .child(control)
                    .named(format!("cell due {}", item.title))
                    .into_any_element()
            } else {
                div()
                    .min_w_0()
                    .truncate()
                    .child(cut(words))
                    .into_any_element()
            }
        } else if !is_task && key != "state" && key != "id" {
            div().into_any_element()
        } else {
            cells::cell(&self.cells, place(item, key), item, key, Look::Table, cx)
        };
        let sides = around.map(|area| {
            let ink = paint.primary;
            div()
                .absolute()
                .inset_0()
                .border_color(ink)
                .when(area.top == row_at, |box_| box_.border_t_2())
                .when(area.bottom == row_at, |box_| box_.border_b_2())
                .when(area.left == column, |box_| box_.border_s(px(2.)))
                .when(area.right == column, |box_| box_.border_e(px(2.)))
        });
        let range = self.range.as_ref().filter(|range| {
            let area = range.area();
            range.beside.is_empty()
                && (area.bottom, area.right) == at
                && work.can_edit()
                && is_task
                && grid::is_writable(key, work.model.field(key))
        });
        let fill = range.map(|range| {
            use ows_ui::tip::Tip;
            let source = range.area();
            div()
                .id("fill")
                .absolute()
                .at_end()
                .bottom_0()
                .size(px(9.))
                .rounded(px(2.))
                .border_1()
                .border_color(paint.surface)
                .bg(paint.primary)
                .cursor_crosshair()
                .tip(label("fillDown", cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.hold(Hold::Fill { source }, event.position, cx);
                    }),
                )
                .named("fill")
        });
        div()
            .id(("cell", column))
            .along()
            .items_center()
            .min_w_0()
            .px(px(10.))
            .when(is_right, |cell| cell.justify_to_end().pe(px(14.)))
            .when(!is_last, |cell| {
                cell.border_e_1().border_color(if is_edge {
                    paint.outline
                } else {
                    paint.outline_variant
                })
            })
            .when(is_frozen, |cell| cell.bg(paint.surface))
            .when(around.is_some(), |cell| {
                cell.bg(over(paint.primary, 0.08, paint.surface))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event, window, cx| this.press(at, event, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, _| this.pressed = Some(column)),
            )
            .child(inner)
            .children(sides)
            .children(fill)
            .children(self.draw_writing(at, cx))
    }

    /// What the table says while nothing is in it, or nothing fits.
    pub(super) fn draw_empty(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let view = &work.view;
        let is_narrowed = !view.query.is_empty()
            || !view.scope.is_empty()
            || !view.filters.is_empty()
            || work.slice.is_some();
        let words = cx.text(match is_narrowed {
            true => "projects.plan.noResults",
            false => "projects.panel.empty.progress",
        });
        let clear = is_narrowed.then(|| {
            small_button("clear-filters")
                .outline()
                .h(px(36.))
                .rounded(px(18.))
                .worded(cx.text("projects.graph.clear"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.work.update(cx, |work, cx| {
                        work.cut(None, cx);
                        work.update(
                            |view| {
                                view.filters.clear();
                                view.query.clear();
                                view.scope.clear();
                                view.any = false;
                            },
                            cx,
                        );
                    });
                }))
                .named("clear-filters")
        });
        let can_add = work.can_edit()
            && work.list().is_some()
            && work.group().is_empty()
            && view.scope != "event";
        let can_link = !is_narrowed && work.can_edit() && self.making.is_none();
        let making = self.making.as_ref().map(|(_, making, _)| making.clone());
        let add = match making {
            Some(making) => Some(making.into_any_element()),
            None => can_add.then(|| {
                let button = add_button("add", cx)
                    .h(px(36.))
                    .rounded(px(18.))
                    .text_color(paint.primary)
                    .when(!is_narrowed, |button| button.outline())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.make(Spot::In(String::new()), window, cx);
                    }));
                button.named("add-first").into_any_element()
            }),
        };
        let link = can_link.then(|| {
            let links = self.links.clone();
            small_button("link-task")
                .ghost()
                .h(px(36.))
                .rounded(px(18.))
                .text_color(paint.primary)
                .icon(glyph("link").size(px(16.)))
                .worded(cx.text("projects.panel.add.task"))
                .on_click(move |_, window, cx| links(window, cx))
                .named("link-task")
        });
        let mark = row()
            .justify_center()
            .size(px(44.))
            .rounded_full()
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .child(symbol("checklist").size(px(24.)));
        let high = (self.window * 0.27).clamp(180., 248.);
        let empty = column()
            .relative()
            .w(px(self.room.max(1.)))
            .min_h(px(high))
            .items_center()
            .justify_center()
            .gap(px(12.))
            .px(px(16.))
            .py(px(24.))
            .child(mark)
            .child(
                div()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface)
                    .says(words),
            )
            .child(
                row()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(8.))
                    .children(clear)
                    .children(add)
                    .children(link),
            )
            .named("work-empty");
        vec![empty.into_any_element()]
    }
}

/// What stays lies a little above what scrolls.
pub fn edge_shadow(cx: &App) -> Div {
    let ink = cx.paint().on_surface;
    let from = gpui::linear_color_stop(ink.opacity(0.1), 0.);
    let to = gpui::linear_color_stop(ink.opacity(0.), 1.);
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .starts_at(gpui::relative(1.))
        .w(px(5.))
        .bg(gpui::linear_gradient(90., from, to))
}
