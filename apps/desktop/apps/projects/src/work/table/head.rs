//! The head of the table: the names of its columns, which are drawn wider, taken elsewhere and chosen by it, and the
//! edge of those that stay in place.

use gpui::{
    AnyElement, Context, DragMoveEvent, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    Role, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, menu::ContextMenuExt, menu::DropdownMenu};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    look::over,
    parts::{Pressed, Worded, row, small_button, symbol, tiny_icon_button},
    tip::Tip,
};

use super::{
    Ghost, Hold, Moves, MovesColumn, WorkTable,
    draw::edge_shadow,
    reckon::{HEAD, PLUS},
};
use crate::work::{
    label, model,
    tone::{count, icon_of},
};

impl WorkTable {
    pub(super) fn draw_head(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (left, top) = self.scrolled();
        let ground = over(paint.surface_tonal, 0.62, paint.surface);
        let columns = &self.columns;
        let boundary = columns.edges[columns.frozen];
        let free = columns
            .visible(left, self.room)
            .map(|column| self.draw_name(column, columns.edges[column], ground, window, cx));
        let free = free.collect::<Vec<_>>();
        let kept = (0..columns.frozen)
            .map(|column| self.draw_name(column, columns.edges[column], ground, window, cx));
        let kept = kept.collect::<Vec<_>>();
        let work = self.work.read(cx);
        let is_empty = work.items.is_empty();
        let turn = (!work.group().is_empty() && !is_empty).then(|| {
            let words = match work.folded.is_empty() {
                true => "collapseAll",
                false => "expandAll",
            };
            small_button("fold-all")
                .ghost()
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .worded(label(words, cx))
                .on_click(cx.listener(|this, _, _, cx| this.fold_all(cx)))
                .named("fold-all")
        });
        let title = row()
            .h_full()
            .w(px(columns.edges[0]))
            .px(px(12.))
            .gap(px(8.))
            .border_e_1()
            .border_color(match columns.is_divided && columns.frozen == 0 {
                true => paint.outline,
                false => paint.outline_variant,
            })
            .child(symbol("checklist").size(px(16.)).flex_none())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .says(cx.text("projects.plan.item")),
            )
            .children((!is_empty).then(|| count(work.items.len().to_string(), cx)))
            .child(div().flex_1())
            .children(turn);
        let kept = row()
            .absolute()
            .top_0()
            .left(px(if columns.is_wide { left } else { 0. }))
            .w(px(boundary))
            .h_full()
            .bg(ground)
            .children(columns.is_divided.then(|| edge_shadow(cx)))
            .child(title)
            .children(kept);
        let plus = work.can_edit().then(|| {
            let work = self.work.clone();
            div()
                .absolute()
                .top_0()
                .left(px(columns.edges[columns.keys.len()]))
                .w(px(PLUS))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    tiny_icon_button("add-field", "add", label("addField", cx))
                        .on_click(move |_, window, cx| {
                            crate::work::fields::open(
                                &work,
                                false,
                                Some(String::new()),
                                window,
                                cx,
                            );
                        })
                        .named("add-field"),
                )
        });
        div()
            .absolute()
            .top(px(top))
            .at_start()
            .w(px(columns.total.max(self.room)))
            .h(px(HEAD))
            .occlude()
            .bg(ground)
            .text_size(px(13.))
            .font_weight(MEDIUM)
            .text_color(paint.on_surface_variant)
            .on_drag_move(cx.listener(Self::carry_column))
            .on_drop(cx.listener(|this, moves: &MovesColumn, _, cx| {
                this.put_column(&moves.field, cx);
            }))
            .children(free)
            .children(plus)
            .child(kept)
            .named("table-head")
            .into_any_element()
    }
    fn draw_name(
        &self,
        column: usize,
        left: f32,
        ground: gpui::Hsla,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let key = self.columns.keys[column].clone();
        let work = self.work.read(cx);
        let own = work.model.name(&key);
        let name = match key.as_str() {
            "due" if !work.model.headings.contains_key(&key) => cx.text("projects.plan.dates"),
            _ => own.clone(),
        };
        let kind = work.model.kind(&key).to_owned();
        let order = work.view.sorts.iter().position(|sort| sort.field == key);
        let sort = order.map(|order| (order, work.view.sorts[order].desc));
        let is_whole = self.is_whole(column);
        let ink = match is_whole {
            true => paint.primary,
            false => paint.on_surface_variant,
        };
        let ground = match is_whole {
            true => over(paint.primary, 0.13, paint.surface),
            false => ground,
        };
        let is_edge = self.columns.is_divided && column + 1 == self.columns.frozen;
        let width = self.columns.widths[column];
        let sorted = sort.map(|(order, desc)| {
            let many = work.view.sorts.len() > 1;
            let sign = if desc {
                "arrow_downward"
            } else {
                "arrow_upward"
            };
            row()
                .id("sorted")
                .flex_none()
                .text_color(paint.primary)
                .tip(label(if desc { "desc" } else { "asc" }, cx))
                .child(symbol(sign).size(px(14.)))
                .children(many.then(|| (order + 1).to_string()))
        });
        let field = key.clone();
        let choose = div()
            .id("choose")
            .h_full()
            .flex_1()
            .pr(px(20.))
            .relative()
            .along()
            .items_center()
            .min_w_0()
            .gap(px(6.))
            .rounded(px(4.))
            .cursor_grab()
            .role(Role::Button)
            .aria_label(name.clone())
            .pressed(paint.focus_ring)
            .text_color(ink)
            .child(symbol(icon_of(&kind)).size(px(16.)).flex_none())
            .child(div().min_w_0().truncate().child(cut(name.clone())))
            .children(sorted)
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    this.choose_column(&field, event.modifiers().shift, window, cx);
                }),
            )
            .named(format!("column {key}"));
        let table = cx.entity();
        let menu = {
            let (table, key) = (table.clone(), key.clone());
            let called = SharedString::from(format!("{} \u{b7} {own}", label("columnMenu", cx)));
            tiny_icon_button("column-menu", "keyboard_arrow_down", called)
                .bg(ground)
                .dropdown_menu(move |menu, _, cx| {
                    table.update(cx, |table, cx| table.column_menu(&key, menu, cx))
                })
        };
        let widens = {
            let (key, double, keyed) = (key.clone(), key.clone(), key.clone());
            row()
                .id("widen")
                .absolute()
                .top_0()
                .bottom_0()
                .at_end()
                .w(px(12.))
                .justify_center()
                .group("widen")
                .cursor_col_resize()
                .role(Role::Splitter)
                .aria_label(SharedString::from(format!(
                    "{} \u{b7} {name}",
                    label("width", cx)
                )))
                .aria_numeric_value(width.into())
                .pressed(paint.primary)
                .tip(label("autoWidth", cx))
                .child(
                    div()
                        .w(px(2.))
                        .h(px(HEAD - 10.))
                        .rounded(px(2.))
                        .group_hover("widen", |line| line.bg(paint.primary)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let field = key.clone();
                        this.hold(Hold::Widen { field, width }, event.position, cx);
                    }),
                )
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if event.click_count() == 2 {
                            let width = this.fitting(column, window, cx);
                            this.widen(&double, width, cx);
                        }
                    }),
                )
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    let step = match event.keystroke.key.as_str() {
                        "left" => -8.,
                        "right" => 8.,
                        _ => return,
                    };
                    cx.stop_propagation();
                    this.widen(&keyed, width + step, cx);
                }))
                .named(format!("widen {}", self.columns.keys[column]))
        };
        let into = [Some(column), Some(column + 1)].map(|at| at == self.before);
        let is_last = column + 1 == self.columns.keys.len();
        let line = |at_end: bool| {
            let line = div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(3.))
                .bg(paint.primary);
            if at_end {
                line.at_end()
            } else {
                line.at_start()
            }
        };
        let moves = MovesColumn {
            field: key.clone(),
            name: name.clone(),
        };
        let head = row()
            .id(SharedString::from(format!("head {key}")))
            .group("head")
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(width))
            .h_full()
            .px(px(9.))
            .bg(ground)
            .border_e_1()
            .border_color(match is_edge {
                true => paint.outline,
                false => paint.outline_variant,
            })
            .cursor_grab()
            .hover(|head| head.bg(over(paint.primary, 0.08, ground)))
            .on_drag(moves, |moves, _, _, cx| {
                cx.new(|_| Ghost(moves.name.clone()))
            })
            .child(choose)
            .child(
                div()
                    .absolute()
                    .ends_at(px(10.))
                    .invisible()
                    .group_hover("head", |menu| menu.visible())
                    .child(menu),
            )
            .children(into[0].then(|| line(false)))
            .children((into[1] && is_last).then(|| line(true)))
            .child(widens);
        head.context_menu(move |menu, _, cx| {
            table.update(cx, |table, cx| table.column_menu(&key, menu, cx))
        })
        .into_any_element()
    }
    /// The room the longest of what is drawn in a column needs.
    fn fitting(&self, column: usize, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let work = self.work.read(cx);
        let key = &self.columns.keys[column];
        let style = window.text_style();
        let measure = |text: &str| {
            let text = SharedString::from(text.replace('\n', " "));
            let run = style.to_run(text.len());
            let system = window.text_system();
            f32::from(system.shape_line(text, px(13.), &[run], None).width)
        };
        let name = match key.as_str() {
            "due" => cx.text("projects.plan.dates"),
            key => work.model.name(key),
        };
        let has_tags = work.model.options(key).is_some() && key != "owner";
        let (_, top) = self.scrolled();
        let shown = self.lines.shown(top, top + self.high());
        let rows = shown.filter_map(|line| self.row_of(line));
        let wide = rows.filter_map(|row| {
            let item = self.item(row, cx)?;
            let text = match key.as_str() {
                "due" => super::draw::dates(item, cx).to_string(),
                key => work.model.text(item, key),
            };
            Some(match (key.as_str(), has_tags) {
                ("owner", _) => measure(&text) + 58.,
                (_, true) => text.split(", ").map(|tag| measure(tag) + 32.).sum(),
                _ => measure(&text),
            })
        });
        let head = measure(&name) + 80.;
        wide.fold(head, |most, wide| most.max(wide + 28.)).ceil()
    }

    fn carry_column(
        &mut self,
        event: &DragMoveEvent<MovesColumn>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (x, y) = self.inside(event.event.position);
        let (left, _) = self.scrolled();
        let is_inside = (0. ..HEAD).contains(&y) && (0. ..self.room).contains(&x);
        if is_inside {
            let by = crate::work::creeps(x, self.columns.boundary(), self.room);
            if by != 0. && x >= self.columns.boundary() {
                self.scroll_to(left + by, self.scrolled().1);
                cx.notify();
            }
        }
        let column = self.columns.at(x, left).filter(|_| is_inside);
        let before = column.map(|column| {
            let begins = self.columns.left(column, left);
            column + usize::from(x > begins + self.columns.widths[column] / 2.)
        });
        if self.before != before {
            self.before = before;
            cx.notify();
        }
    }
    fn put_column(&mut self, field: &str, cx: &mut Context<Self>) {
        let from = self.columns.keys.iter().position(|key| key == field);
        let (Some(from), Some(before)) = (from, self.before.take()) else {
            return;
        };
        let to = before - usize::from(before > from);
        if from != to {
            self.update_columns(|columns| model::move_column(&columns, from, to), cx);
        }
        cx.notify();
    }
    /// A task is held over the table: the line it would go before is marked, and near an edge the list goes on.
    pub(super) fn carry_task(
        &mut self,
        event: &DragMoveEvent<Moves>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (x, y) = self.inside(event.event.position);
        let (left, top) = self.scrolled();
        let is_inside = (HEAD..self.high()).contains(&y) && (0. ..self.room).contains(&x);
        let over = is_inside.then(|| self.lines.at(y - HEAD + top)).flatten();
        let by = crate::work::creeps(y, HEAD, self.high());
        if is_inside && by != 0. {
            self.scroll_to(left, top + by);
            cx.notify();
        }
        if self.over != over {
            self.over = over;
            cx.notify();
        }
    }

    /// The handle on the edge of what stays, which takes more columns to it or lets them go.
    pub(super) fn draw_freeze(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let work = self.work.read(cx);
        if !self.columns.is_wide || work.items.is_empty() {
            return vec![];
        }
        let paint = cx.paint();
        let caption = |count: usize| match count.checked_sub(1) {
            Some(last) => {
                let name = work.model.name(&self.columns.keys[last]);
                format!("{} \u{b7} {name}", label("pin", cx))
            }
            None => label("unpinColumn", cx).to_string(),
        };
        let count = self.columns.frozen;
        let at = self.columns.edges[self.freezes.unwrap_or(count)];
        let limit = self.columns.limit;
        let words = label("freeze", cx);
        let handle = row()
            .id("freeze")
            .absolute()
            .top(px(2.))
            .left(px(at - 9.))
            .w(px(18.))
            .h(px(32.))
            .justify_center()
            .rounded(px(8.))
            .cursor_grab()
            .group("freeze")
            .occlude()
            .role(Role::Splitter)
            .aria_label(words.clone())
            .aria_numeric_value(count as f64)
            .pressed(paint.primary)
            .tip(words)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    let by = event.position.x;
                    this.hold(Hold::Freeze { by }, event.position, cx);
                }),
            )
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.freeze(0, cx);
                }
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let next = match event.keystroke.key.as_str() {
                    "home" => 0,
                    "end" => limit,
                    "left" => count.saturating_sub(1),
                    "right" => (count + 1).min(limit),
                    _ => return,
                };
                cx.stop_propagation();
                this.freeze(next, cx);
            }))
            .child(
                row()
                    .justify_center()
                    .w(px(14.))
                    .h(px(24.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(paint.primary)
                    .bg(paint.surface)
                    .text_color(paint.primary)
                    .when(self.freezes.is_none(), |sign| {
                        sign.invisible()
                            .group_hover("freeze", |sign| sign.visible())
                    })
                    .child(symbol("drag_indicator").size(px(12.))),
            )
            .named("freeze");
        let mut parts = vec![];
        if let Some(count) = self.freezes {
            let line = div()
                .absolute()
                .top(px(36.))
                .bottom_0()
                .left(px(at - 1.))
                .w(px(2.))
                .bg(paint.primary);
            let words = row()
                .absolute()
                .top_0()
                .at_start()
                .w(px(self.columns.edges[0] - 2.))
                .h(px(36.))
                .px(px(14.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .text_size(px(13.))
                .font_weight(MEDIUM)
                .child(div().min_w_0().truncate().child(caption(count)));
            parts.extend([line.into_any_element(), words.into_any_element()]);
        }
        parts.push(handle.into_any_element());
        parts
    }
}
