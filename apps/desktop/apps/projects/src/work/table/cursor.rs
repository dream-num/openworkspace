//! The cells that are chosen, and what the keys do with them: as in a spreadsheet. The page's side is `useRange`.

use gpui::{
    AnyElement, ClipboardItem, Context, Entity, Focusable, KeyDownEvent, MouseDownEvent,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::{
    Enter, Escape, IndentInline, Input, InputEvent, InputState, OutdentInline, Textarea,
    TextareaState,
};
use ows_ui::{Named, Paints, Sides, Words};

use super::{CopyCells, Hold, PasteCells, WorkTable, reckon::What};
use crate::{
    sources::Kind,
    work::{
        cells::{direct, may_change},
        changes::Change,
        grid::{self, Area},
        label,
        model::Put,
    },
};

/// The chosen cells: from where on, up to where the cursor is, and others that were chosen beside them.
#[derive(Clone, Debug, PartialEq)]
pub struct Range {
    pub start: (usize, usize),
    pub end: (usize, usize),
    pub beside: Vec<Area>,
}
impl Range {
    pub fn one(at: (usize, usize)) -> Self {
        Self {
            start: at,
            end: at,
            beside: vec![],
        }
    }
    pub fn area(&self) -> Area {
        Area::of(self.start, self.end)
    }
    pub fn areas(&self) -> Vec<Area> {
        let mut areas = self.beside.clone();
        areas.push(self.area());
        areas
    }
    /// The box a cell is in.
    pub fn around(&self, (row, column): (usize, usize)) -> Option<Area> {
        let areas = self.areas();
        areas.into_iter().rev().find(|area| area.has(row, column))
    }
}

/// Where a key takes the cursor in a table of so many rows and columns. None for a key that has another meaning, and
/// where there is nothing further.
pub fn moved(
    key: &str,
    to_edge: bool,
    (row, column): (usize, usize),
    (rows, columns): (usize, usize),
) -> Option<(usize, usize)> {
    let (last, end) = (rows.checked_sub(1)?, columns.checked_sub(1)?);
    let next = match key {
        "home" => (if to_edge { 0 } else { row }, 0),
        "end" => (if to_edge { last } else { row }, end),
        "up" if to_edge => (0, column),
        "down" if to_edge => (last, column),
        "left" if to_edge => (row, 0),
        "right" if to_edge => (row, end),
        "up" => (row.checked_sub(1)?, column),
        "down" => (row + 1, column),
        "left" => (row, column.checked_sub(1)?),
        "right" => (row, column + 1),
        _ => return None,
    };
    (next.0 <= last && next.1 <= end).then_some(next)
}
/// The cell after one that was written: below it with Enter, beside it with Tab, and on from the edge.
pub fn onward(
    at: (usize, usize),
    by_tab: bool,
    back: bool,
    columns: usize,
) -> Option<(usize, usize)> {
    let (row, column) = at;
    let step = |at: usize| {
        if back {
            at.checked_sub(1)
        } else {
            Some(at + 1)
        }
    };
    if !by_tab {
        return Some((step(row)?, column));
    }
    match step(column).filter(|column| *column < columns) {
        Some(column) => Some((row, column)),
        None => Some((step(row)?, if back { columns - 1 } else { 0 })),
    }
}

enum Field {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}
impl Field {
    fn focus(&self, cx: &gpui::App) -> gpui::FocusHandle {
        match self {
            Self::Line(line) => line.focus_handle(cx),
            Self::Lines(lines) => lines.focus_handle(cx),
        }
    }
}
/// A cell that is written in.
pub struct Writing {
    before: Option<String>,
    at: (usize, usize),
    task: String,
    key: String,
    field: Field,
    is_wrong: bool,
    _heard: Subscription,
}

const WRITTEN: [&str; 6] = ["text", "longText", "number", "percent", "currency", "url"];

impl WorkTable {
    fn size(&self) -> (usize, usize) {
        (self.lines.rows.len(), self.columns.keys.len())
    }
    /// What a change of a cell reaches: all that is chosen, if the cell is one of it.
    fn targets(&self, at: (usize, usize)) -> Vec<Area> {
        match &self.range {
            Some(range) if range.around(at).is_some() => range.areas(),
            _ => vec![Area::one(at)],
        }
    }
    pub(super) fn text(&self, areas: &[Area], cx: &gpui::App) -> String {
        let model = &self.work.read(cx).model;
        let lines = areas.iter().flat_map(|area| {
            (area.top..=area.bottom).filter_map(|row| {
                let item = self.item(row, cx)?;
                let cells = (area.left..=area.right)
                    .map(|column| grid::quoted(&model.text(item, &self.columns.keys[column])));
                Some(cells.collect::<Vec<_>>().join("\t"))
            })
        });
        lines.collect::<Vec<_>>().join("\n")
    }
    pub(super) fn copied(&self, at: (usize, usize), cx: &mut gpui::App) {
        let text = self.text(&self.targets(at), cx);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
    pub(super) fn copy(&mut self, _: &CopyCells, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = &self.range {
            self.copied(range.end, cx);
        }
    }
    pub(super) fn paste(&mut self, _: &PasteCells, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some(text) = text {
            self.write_all(&text, window, cx);
        }
    }
    /// Gives the chosen cells what a text has for them.
    fn write_all(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(range) = &self.range else { return };
        if !self.work.read(cx).can_edit() {
            return;
        }
        let areas = self.targets(range.end);
        if !self.work.read(cx).group().is_empty() {
            let height = grid::parse(text).map_or(1, |cells| cells.len());
            if !self.lines.in_group(&areas, height) {
                return self.work.update(cx, |work, cx| {
                    work.fail(Some(label("groupBoundary", cx)), cx)
                });
            }
        }
        let rows = (0..self.lines.rows.len()).filter_map(|row| self.item(row, cx).cloned());
        let rows = rows.collect::<Vec<_>>();
        let keys = self.columns.keys.clone();
        self.work.update(cx, |work, cx| {
            work.paste(&rows, &keys, text, &areas, window, cx);
        });
    }
    /// Goes on with what stands in some cells into those around them.
    pub(super) fn fill(
        &mut self,
        from: Area,
        to: Area,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let work = self.work.read(cx);
        let refuse = |words: SharedString, cx: &mut Context<Self>| {
            self.work.update(cx, |work, cx| work.fail(Some(words), cx));
        };
        if !self.lines.in_group(&[to], 1) {
            return refuse(label("groupBoundary", cx), cx);
        }
        if to.high() * to.wide() - from.high() * from.wide() > grid::MOST {
            return refuse(label("rangeLimit", cx), cx);
        }
        // Counted from the first of them on, before it as well as after it.
        let source = |at: usize, first: usize, many: usize| {
            let gone = (at as i64 - first as i64).rem_euclid(many as i64);
            first + gone as usize
        };
        let mut changes = vec![];
        for row in to.top..=to.bottom {
            for column in to.left..=to.right {
                if from.has(row, column) {
                    continue;
                }
                let origin = self.item(source(row, from.top, from.high()), cx);
                let (Some(item), Some(origin)) = (self.item(row, cx), origin) else {
                    continue;
                };
                let key = &self.columns.keys[source(column, from.left, from.wide())];
                let field = &self.columns.keys[column];
                let own = work.model.field(field);
                let is_task = item.kind == Kind::Task && origin.kind == Kind::Task;
                if !is_task || !grid::is_writable(field, own) {
                    return refuse(label("rangeLimit", cx), cx);
                }
                let values = match key == field {
                    true => Some(work.model.values(origin, key)),
                    false => {
                        let text = work.model.text(origin, key);
                        grid::read(&text, own, work.model.options(field))
                    }
                };
                let Some(values) = values else {
                    let at = [
                        ("row", (row as i64 + 1).into()),
                        ("column", (column as i64 + 1).into()),
                    ];
                    return refuse(cx.text_with("projects.work.pasteInvalid", &at), cx);
                };
                changes.push(Change {
                    task: item.id.clone(),
                    field: field.clone(),
                    values,
                });
            }
        }
        self.work.update(cx, |work, cx| {
            work.change_cells(changes, window, cx, |_, _, _| {});
        });
    }
    /// All of a column, or from the one that was chosen before to this one.
    pub(super) fn choose_column(
        &mut self,
        field: &str,
        extends: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let column = self.columns.keys.iter().position(|key| key == field);
        let (Some(column), Some(last)) = (column, self.lines.rows.len().checked_sub(1)) else {
            return;
        };
        let first = self.range.as_ref().filter(|_| extends);
        let first = first.map_or(column, |range| range.start.1);
        self.range = Some(Range {
            start: (last, first),
            end: (0, column),
            beside: vec![],
        });
        window.focus(&self.focus, cx);
        self.reveal((0, column), cx);
    }
    pub(super) fn is_whole(&self, column: usize) -> bool {
        self.range.as_ref().is_some_and(|range| {
            let area = range.area();
            (area.left..=area.right).contains(&column)
                && area.top == 0
                && area.bottom + 1 == self.lines.rows.len()
        })
    }
    /// The mouse went down on a cell.
    pub(super) fn press(
        &mut self,
        at: (usize, usize),
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .writing
            .as_ref()
            .is_some_and(|writing| writing.at != at)
        {
            self.commit(None, false, window, cx);
            if self
                .writing
                .as_ref()
                .is_some_and(|writing| writing.is_wrong)
            {
                return;
            }
        }
        window.focus(&self.focus, cx);
        if let Some(range) = self.range.as_mut().filter(|_| event.modifiers.shift) {
            range.end = at;
            return cx.notify();
        }
        let adds = event.modifiers.secondary(cx) || event.modifiers.control;
        let mut beside = vec![];
        if let Some(range) = self.range.as_ref().filter(|_| adds) {
            beside = range.areas();
            beside.retain(|area| !area.has(at.0, at.1));
        }
        self.range = Some(Range {
            beside: beside.clone(),
            ..Range::one(at)
        });
        self.hold(Hold::Choose { from: at, beside }, event.position, cx);
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.focus.is_focused(window) {
            return;
        }
        let (key, keys) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if key == "escape" {
            self.let_go(cx);
            if self.range.take().is_some() {
                cx.stop_propagation();
            }
            return;
        }
        let edge = keys.control || keys.secondary(cx);
        if edge && (key == "z" || key == "y") {
            let back = key == "z" && !keys.shift;
            let work = self.work.read(cx);
            if !work.is_busy(cx)
                && (if back {
                    work.can_undo()
                } else {
                    work.can_redo()
                })
            {
                self.work
                    .update(cx, |work, cx| work.restore(back, window, cx));
                cx.stop_propagation();
            }
            return;
        }
        let Some(range) = self.range.clone() else {
            // The first arrow begins at the first cell.
            if matches!(key, "up" | "down" | "left" | "right" | "home" | "end") && self.size().0 > 0
            {
                self.range = Some(Range::one((0, 0)));
                self.reveal((0, 0), cx);
                cx.stop_propagation();
            }
            return;
        };
        let at = range.end;
        let work = self.work.read(cx);
        let (can_edit, is_busy) = (work.can_edit(), work.is_busy(cx));
        let Some(item) = self.item(at.0, cx).cloned() else {
            return;
        };
        let name = self.columns.keys[at.1].clone();
        let field = work.model.field(&name);
        let is_written = item.kind == Kind::Task
            && can_edit
            && field.is_some_and(|field| WRITTEN.contains(&field.kind.as_str()));
        let area = range.area();
        let done = |cx: &mut Context<Self>| {
            cx.stop_propagation();
            cx.notify();
        };
        if edge && matches!(key, "d" | "r") && can_edit && area.high() * area.wide() > 1 {
            if !range.beside.is_empty() {
                let words = label("pasteError", cx);
                self.work.update(cx, |work, cx| work.fail(Some(words), cx));
                return done(cx);
            }
            let from = match key {
                "d" => Area {
                    bottom: area.top,
                    ..area
                },
                _ => Area {
                    right: area.left,
                    ..area
                },
            };
            self.fill(from, area, window, cx);
            return done(cx);
        }
        if keys.control && key == "space" {
            self.choose_column(&name, false, window, cx);
            return done(cx);
        }
        if !edge && key == "space" && direct::can_toggle(work, &item, &name) {
            self.work.update(cx, |work, cx| {
                direct::toggle(work, &item, &name, window, cx)
            });
            return done(cx);
        }
        let typed = event.keystroke.key_char.clone().filter(|typed| {
            !typed.is_empty() && !typed.chars().any(char::is_control) && !edge && !keys.alt
        });
        if is_written && !is_busy {
            let before = || work.model.values(&item, &name).into_iter().next();
            let begins = match (key, typed) {
                ("f2", _) => Some(before().unwrap_or_default()),
                (_, typed) => typed,
            };
            if let Some(text) = begins {
                self.write(at, text, window, cx);
                return done(cx);
            }
        }
        if matches!(key, "delete" | "backspace") && can_edit && !is_busy {
            if grid::is_writable(&name, field) {
                self.write_all("", window, cx);
                done(cx);
            }
            return;
        }
        if matches!(key, "enter" | "f2") {
            self.press_cell(at, window, cx);
            return done(cx);
        }
        let Some(next) = moved(key, edge, at, self.size()) else {
            return;
        };
        self.range = Some(match keys.shift {
            true => Range { end: next, ..range },
            false => Range::one(next),
        });
        self.reveal(next, cx);
        done(cx);
    }
    /// What a click on a cell does: its form opens, or the details of the task where its time is.
    pub(super) fn press_cell(
        &mut self,
        (row, column): (usize, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.item(row, cx).cloned() else {
            return;
        };
        let key = self.columns.keys[column].clone();
        let work = self.work.read(cx);
        if key == "due" && self.may_write(&item, cx) || may_change(work, &item, &key) {
            let place = super::draw::place(&item, &key);
            self.cells.update(cx, |cells, cx| {
                cells.open(place, &item, &key, window, cx);
            });
        }
    }

    pub(super) fn write(
        &mut self,
        at: (usize, usize),
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.item(at.0, cx) else {
            return;
        };
        let (task, key) = (item.id.clone(), self.columns.keys[at.1].clone());
        let before = self
            .work
            .read(cx)
            .model
            .values(item, &key)
            .into_iter()
            .next();
        let is_long = self.work.read(cx).model.kind(&key) == "longText";
        self.work.update(cx, |work, cx| work.fail(None, cx));
        let hear =
            |this: &mut Self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>| {
                match event {
                    InputEvent::Change => {
                        if let Some(writing) = this.writing.as_mut().filter(|one| one.is_wrong) {
                            writing.is_wrong = false;
                            this.work.update(cx, |work, cx| work.fail(None, cx));
                        }
                    }
                    InputEvent::Blur => this.keep_writing(window, cx),
                    _ => {}
                }
            };
        let (field, heard) = if is_long {
            let lines = cx.new(|cx| {
                let mut lines = TextareaState::new(window, cx)
                    .rows(1)
                    .default_value(text.clone());
                lines.set_selected_range(text.len()..text.len(), cx);
                lines
            });
            let heard = cx.subscribe_in(&lines, window, move |this, _, event, window, cx| {
                hear(this, event, window, cx);
            });
            (Field::Lines(lines), heard)
        } else {
            let line = cx.new(|cx| InputState::new(window, cx).default_value(text.clone()));
            let heard = cx.subscribe_in(&line, window, move |this, _, event, window, cx| {
                hear(this, event, window, cx);
            });
            (Field::Line(line), heard)
        };
        let focus = field.focus(cx);
        self.range = Some(Range::one(at));
        self.writing = Some(Writing {
            before,
            at,
            task,
            key,
            field,
            is_wrong: false,
            _heard: heard,
        });
        window.focus(&focus, cx);
        cx.notify();
    }
    /// A press on nothing, in the table or beside it, leaves what is being written, and the next letter goes into it
    /// too. A press on another cell has saved it by then.
    fn keep_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.defer_in(window, |this, window, cx| {
            let is_nowhere = window.focused(cx).is_none() || this.focus.is_focused(window);
            let Some(writing) = this.writing.as_ref().filter(|_| is_nowhere) else {
                return;
            };
            if !this.work.read(cx).is_busy(cx) {
                window.focus(&writing.field.focus(cx), cx);
            }
        });
    }
    /// Saves what was written. `next` is the cell the cursor goes to then.
    fn commit(
        &mut self,
        next: Option<(usize, usize)>,
        by_key: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(writing) = &mut self.writing else {
            return;
        };
        let work = self.work.read(cx);
        if work.is_busy(cx) {
            return;
        }
        let (text, focus) = match &writing.field {
            Field::Line(line) => (line.read(cx).value(), line.focus_handle(cx)),
            Field::Lines(lines) => (lines.read(cx).value(), lines.focus_handle(cx)),
        };
        let text = text.to_string();
        let values = Some(text.clone()).filter(|text| !text.is_empty());
        let values = values.into_iter().collect::<Vec<_>>();
        let field = work.model.field(&writing.key);
        if field.is_some_and(|field| !grid::is_valid(field, &values)) {
            writing.is_wrong = true;
            let words = label("invalidValue", cx);
            self.work.update(cx, |work, cx| work.fail(Some(words), cx));
            window.focus(&focus, cx);
            return cx.notify();
        }
        let item = work.task(&writing.task);
        let before = item.and_then(|item| work.model.values(item, &writing.key).into_iter().next());
        if item.is_none() || before != writing.before {
            writing.is_wrong = true;
            self.work
                .update(cx, |work, cx| work.fail(Some(label("unsaved", cx)), cx));
            window.focus(&focus, cx);
            return cx.notify();
        }
        let (at, task, key) = (writing.at, writing.task.clone(), writing.key.clone());
        let this = cx.entity().downgrade();
        let done = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.writing = None;
            if by_key {
                let (rows, columns) = this.size();
                let next = next.filter(|(row, column)| *row < rows && *column < columns);
                let next = next.unwrap_or(at);
                this.range = Some(Range::one(next));
                window.focus(&this.focus, cx);
                this.reveal(next, cx);
            }
            cx.notify();
        };
        if text == before.unwrap_or_default() {
            return done(self, window, cx);
        }
        self.work.update(cx, |work, cx| {
            work.change(
                vec![task],
                &key,
                values,
                Put::Stay,
                None,
                window,
                cx,
                move |_, window, cx| {
                    window.defer(cx, move |window, cx| {
                        let _ = this.update(cx, |this, cx| done(this, window, cx));
                    });
                },
            );
        });
    }
    /// The field over the cell that is written in.
    pub(super) fn draw_writing(
        &self,
        at: (usize, usize),
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let writing = self.writing.as_ref().filter(|one| one.at == at)?;
        let paint = cx.paint();
        let work = self.work.read(cx);
        let (name, is_busy) = (work.model.name(&writing.key), work.is_busy(cx));
        let columns = self.columns.keys.len();
        let table = cx.entity();
        let step = |by_tab: bool, back: bool| {
            let table = table.clone();
            move |window: &mut Window, cx: &mut gpui::App| {
                cx.stop_propagation();
                table.update(cx, |this, cx| {
                    this.commit(onward(at, by_tab, back, columns), true, window, cx);
                });
            }
        };
        let (down, up) = (step(false, false), step(false, true));
        let (right, left) = (step(true, false), step(true, true));
        let is_long = matches!(writing.field, Field::Lines(_));
        let field = match &writing.field {
            // The page's field: nine from the cell's line, in the middle of its height.
            Field::Line(line) => div()
                .along()
                .items_center()
                .size_full()
                .child(
                    Styled::px(Input::new(line), px(9.))
                        .text_size(px(13.))
                        .appearance(false)
                        .aria_label(name)
                        .readonly(is_busy),
                )
                .into_any_element(),
            Field::Lines(lines) => Textarea::new(lines)
                .appearance(false)
                .aria_label(name)
                .readonly(is_busy)
                .into_any_element(),
        };
        let ring = match writing.is_wrong {
            true => (px(2.), paint.error),
            false => (px(1.), paint.primary),
        };
        let cell = div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(paint.surface)
            .text_size(px(13.))
            .border(ring.0)
            .border_color(ring.1)
            .overflow_hidden()
            .capture_action(move |enter: &Enter, window, cx| {
                // In a longer text it begins a line with Alt.
                if is_long && enter.secondary {
                    return;
                }
                match enter.shift {
                    true => up(window, cx),
                    false => down(window, cx),
                }
            })
            .capture_action(move |_: &IndentInline, window, cx| right(window, cx))
            .capture_action(move |_: &OutdentInline, window, cx| left(window, cx))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                if this.work.read(cx).is_busy(cx) {
                    return;
                }
                this.writing = None;
                this.work.update(cx, |work, cx| work.fail(None, cx));
                window.focus(&this.focus, cx);
                cx.notify();
            }))
            .child(field)
            .named("cell-input");
        Some(cell.into_any_element())
    }
    /// The row a line shows, if it shows one.
    pub(super) fn row_of(&self, line: usize) -> Option<usize> {
        match self.lines.lines.get(line)?.what {
            What::Row { row, .. } => Some(row),
            _ => None,
        }
    }
}
