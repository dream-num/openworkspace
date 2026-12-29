//! One field, or the stages: its name, its kind, what may be chosen in it, and what it is reckoned from.

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, KeyDownEvent, Render, SharedString,
    Subscription, Window, deferred, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
};
use jiff::{ToSpan, civil::Weekday};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    cut::cut,
    fields::problem,
    parts::{
        Ask, Off, Pressed, Worded, button, column, confirm, field, glyph, icon_button, input, row,
        small_button, symbol,
    },
    pick::{Day, choice_field, date_field},
    written::seeks,
};

use super::{LONG, steps};
use crate::{
    bits::new_id,
    work::{
        Work, grid, label,
        model::{self, AGGREGATES, ARITHMETIC, COLORS, Choice, Column, Field, KINDS, is_computed},
        tone::{dot_of, icon_of, tone},
        value::Value,
    },
};

const CURRENCIES: [&str; 8] = ["USD", "CNY", "EUR", "GBP", "JPY", "HKD", "SGD", "INR"];
/// The days of a cycle that have a word of their own: a month is none.
const CYCLES: [(i64, &str); 4] = [
    (7, "weekly"),
    (14, "fortnight"),
    (0, "monthly"),
    (-1, "customDays"),
];

struct Line {
    entry: Choice,
    name: Entity<InputState>,
    _heard: Subscription,
}
pub struct FieldForm {
    work: Entity<Work>,
    /// What it is now, but for the names, which stand in their fields.
    field: Field,
    is_stages: bool,
    is_known: bool,
    name: Entity<InputState>,
    options: Vec<Line>,
    /// The search over the kinds, while one is chosen, and the kind the arrows are at.
    kinds: Option<(Entity<InputState>, usize)>,
    /// The option whose color is chosen.
    palette: Option<usize>,
    days: Entity<InputState>,
    begins: Entity<DatePickerState>,
    default: Option<Entity<Value>>,
    _heard: Vec<Subscription>,
}
impl FieldForm {
    fn option(at: usize) -> Choice {
        Choice {
            id: new_id(),
            color: COLORS[at % COLORS.len()].into(),
            ..Choice::default()
        }
    }
    pub fn fresh(_: &App) -> Field {
        Field {
            id: new_id(),
            kind: "single".into(),
            options: vec![Self::option(1)],
            ..Field::default()
        }
    }
    fn new(work: Entity<Work>, field: Field, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let is_stages = field.id == "stage";
        let is_known = is_stages || work.read(cx).model.field(&field.id).is_some();
        let line = |text: String, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(text)
                    .validate(|text, _| text.chars().count() <= LONG)
            })
        };
        let name = line(field.name.clone(), window, cx);
        let days = field.cycle_days.map(|days| days.to_string());
        let days = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(days.unwrap_or_default())
                .validate(|text, _| text.len() <= 3 && text.chars().all(|one| one.is_ascii_digit()))
        });
        let begins = field
            .cycle_start
            .as_deref()
            .and_then(|day| day.parse().ok());
        let begins = date_field(begins, window, cx);
        let heard = vec![
            cx.observe(&work, |_, _, cx| cx.notify()),
            cx.subscribe(&name, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&days, |this, days, event, cx| {
                if matches!(event, InputEvent::Change) {
                    let days = days.read(cx).value().parse::<i64>().ok();
                    this.field.cycle_days = days.map(|days| days.clamp(1, 365));
                    cx.notify();
                }
            }),
            cx.subscribe(&begins, |this, day, _: &DatePickerEvent, cx| {
                let day = match day.read(cx).date() {
                    gpui_component::calendar::Date::Single(day) => day,
                    _ => None,
                };
                this.field.cycle_start = day.map(|day| day.to_string());
                cx.notify();
            }),
        ];
        let options = field.options.clone();
        let mut form = Self {
            work,
            field,
            is_stages,
            is_known,
            name,
            options: vec![],
            kinds: None,
            palette: None,
            days,
            begins,
            default: None,
            _heard: heard,
        };
        for option in options {
            form.add(option, window, cx);
        }
        form.offer(window, cx);
        form
    }
    fn add(&mut self, entry: Choice, window: &mut Window, cx: &mut Context<Self>) {
        let hint = label("option", cx);
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .default_value(entry.name.clone())
                .validate(|text, _| text.chars().count() <= LONG)
        });
        let id = entry.id.clone();
        let heard = cx.subscribe_in(&name, window, move |this, name, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                let name = name.read(cx).value().to_string();
                let line = this.options.iter_mut().find(|line| line.entry.id == id);
                if let Some(line) = line {
                    line.entry.name = name;
                }
                this.offer(window, cx);
            }
        });
        self.options.push(Line {
            entry,
            name,
            _heard: heard,
        });
        cx.notify();
    }
    fn has_options(&self) -> bool {
        ["single", "multiple"].contains(&self.field.kind.as_str())
    }
    fn has_default(&self) -> bool {
        let kind = self.field.kind.as_str();
        !self.is_stages && !is_computed(kind) && !["relation", "file", "cycle"].contains(&kind)
    }
    /// Makes the control for what it begins with. What may be chosen there follows the options above it.
    fn offer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if !self.has_default() {
            self.default = None;
            return;
        }
        let work = self.work.read(cx);
        let options = if self.has_options() {
            Some(self.options.iter().map(|line| line.entry.clone()).collect())
        } else if ["person", "people"].contains(&self.field.kind.as_str()) {
            let owners = work.model.options("owner").unwrap_or_default().iter();
            let known = owners.filter(|one| work.model.person(&one.id));
            Some(known.cloned().collect())
        } else {
            None
        };
        let (field, before) = (self.field.clone(), self.field.defaults.clone());
        let words = label("defaultValue", cx);
        let value = cx.new(|cx| {
            let before = before.unwrap_or_default();
            Value::new("default", words, Some(field), options, before, window, cx)
        });
        cx.subscribe(&value, |this, value, _, cx| {
            if this.default.as_ref() != Some(&value) {
                return;
            }
            let values = value.read(cx).read(cx);
            this.field.defaults = Some(values).filter(|values| !values.is_empty());
            cx.notify();
        })
        .detach();
        self.default = Some(value);
    }
    fn turn(&mut self, kind: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.kinds = None;
        cx.notify();
        if self.field.kind == kind {
            return;
        }
        let today = cx.clock().now().date();
        let monday = today
            .checked_sub((today.weekday().since(Weekday::Monday) as i64).days())
            .unwrap_or(today);
        self.field = Field {
            id: self.field.id.clone(),
            kind: kind.into(),
            ..Field::default()
        };
        let field = &mut self.field;
        match kind {
            "cycle" => {
                field.cycle_days = Some(7);
                field.cycle_start = Some(monday.to_string());
            }
            "formula" => field.operation = Some("add".into()),
            "rollup" => {
                field.operand = Some("children".into());
                field.operation = Some("sum".into());
            }
            "lookup" => field.operand = Some("parentTask".into()),
            _ => {}
        }
        self.begins.update(cx, |state, cx| {
            let day = (kind == "cycle").then_some(monday);
            state.set_date(gpui_component::calendar::Date::Single(day), window, cx);
        });
        self.options.clear();
        if self.has_options() {
            self.add(Self::option(1), window, cx);
        }
        self.offer(window, cx);
    }
    /// The field as it would be saved.
    fn read(&self, cx: &App) -> Field {
        let options = self.options.iter().map(|line| Choice {
            name: line.entry.name.trim().into(),
            ..line.entry.clone()
        });
        Field {
            name: self.name.read(cx).value().trim().into(),
            options: options.collect(),
            ..self.field.clone()
        }
    }
    /// The numbers a formula and a sum are made of, or what another task can be asked for.
    fn sources<'a>(&self, work: &'a Work) -> Vec<&'a Field> {
        let fits = |field: &&Field| match self.field.kind.as_str() {
            "lookup" => {
                !is_computed(&field.kind) && !["relation", "file"].contains(&field.kind.as_str())
            }
            _ => model::is_numeric(&field.kind),
        };
        work.table.fields.iter().filter(fits).collect()
    }
    fn is_valid(&self, cx: &App) -> bool {
        let (field, work) = (self.read(cx), self.work.read(cx));
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let mut others = work.table.fields.iter();
        let is_double = !self.is_stages
            && others.any(|other| other.id != field.id && same(&other.name, &field.name));
        let mut names = field.options.iter().map(|one| one.name.to_lowercase());
        let mut known = std::collections::HashSet::new();
        let are_apart = names.all(|name| !name.is_empty() && known.insert(name));
        let is_reckoned = is_computed(&field.kind);
        let is_given = |part: &Option<String>| part.as_ref().is_some_and(|part| !part.is_empty());
        let has_parts = is_given(&field.source_field)
            && is_given(&field.operand)
            && (field.kind == "lookup" || is_given(&field.operation));
        let has_cycle = field
            .cycle_days
            .is_some_and(|days| days == 0 || is_given(&field.cycle_start));
        !field.name.is_empty()
            && !is_double
            && (!self.has_options() || (!field.options.is_empty() && are_apart))
            && (!is_reckoned || has_parts)
            && (field.kind != "cycle" || has_cycle)
            && (is_reckoned || grid::is_valid(&field, field.defaults.as_deref().unwrap_or(&[])))
    }
    /// How many tasks have something in it.
    fn count(&self, work: &Work) -> usize {
        let has = |line: &&model::Line| {
            let mut cells = line.values.iter();
            cells.any(|cell| cell.field_id == self.field.id && !cell.values.is_empty())
        };
        work.table.rows.iter().filter(has).count()
    }
    /// Whether an option is in use somewhere, and cannot go.
    fn is_used(&self, work: &Work, id: &str) -> bool {
        let rows = &work.table.rows;
        if self.is_stages {
            let gates = work.table.gates.as_deref().unwrap_or_default();
            let mut gates = gates.iter();
            return id == model::PLANNED
                || gates.any(|gate| gate.stage == id || gate.from.as_deref() == Some(id))
                || rows.iter().any(|row| row.stage.as_deref() == Some(id));
        }
        rows.iter().any(|row| {
            let mut cells = row.values.iter();
            cells.any(|cell| {
                cell.field_id == self.field.id && cell.values.iter().any(|value| value == id)
            })
        })
    }
    /// The stage that asks for this field, and the field that is reckoned from it.
    fn needed(&self, work: &Work) -> (Option<String>, Option<String>) {
        let id = &self.field.id;
        let gates = work.table.gates.as_deref().unwrap_or_default();
        let gate = gates.iter().find(|gate| {
            let required = gate.required.as_deref().unwrap_or_default();
            gate.field.as_ref() == Some(id) || required.contains(id)
        });
        let stage = gate.and_then(|gate| {
            let stages = &work.table.stages;
            stages.iter().find(|stage| stage.id == gate.stage)
        });
        let user = work.table.fields.iter().find(|field| {
            field.source_field.as_ref() == Some(id) || field.operand.as_ref() == Some(id)
        });
        (
            gate.map(|_| stage.map(|stage| stage.name.clone()).unwrap_or_default()),
            user.map(|field| field.name.clone()),
        )
    }

    fn save(&self, window: &mut Window, cx: &mut App) {
        let entry = self.read(cx);
        let mut table = (*self.work.read(cx).table).clone();
        if self.is_stages {
            table.stages = entry.options;
        } else {
            let known = table.fields.iter_mut().find(|field| field.id == entry.id);
            match known {
                Some(field) => *field = entry.clone(),
                None => table.fields.push(entry.clone()),
            }
        }
        let added = (!self.is_known).then_some(entry.id);
        self.work.update(cx, |work, cx| {
            work.write(table, window, cx, move |work, window, cx| {
                if let Some(id) = added.filter(|_| !work.view.columns.is_empty()) {
                    let column: Column = model::column(&id);
                    work.update(|view| view.columns.push(column), cx);
                }
                window.defer(cx, |window, cx| window.close_dialog(cx));
            });
        });
    }
    fn remove(&self, window: &mut Window, cx: &mut App) {
        let id = self.field.id.clone();
        let mut table = (*self.work.read(cx).table).clone();
        table.fields.retain(|field| field.id != id);
        for view in &mut table.views {
            *view = model::without_field(view, &id);
        }
        for row in &mut table.rows {
            row.values.retain(|cell| cell.field_id != id);
        }
        self.work.update(cx, |work, cx| {
            work.write(table, window, cx, move |work, window, cx| {
                work.update(|view| *view = model::without_field(view, &id), cx);
                window.defer(cx, |window, cx| window.close_dialog(cx));
            });
        });
    }

    fn draw_kind(&self, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let words = label("kind", cx);
        let shown = row()
            .id("field-kind")
            .relative()
            .h(px(38.))
            .px(px(10.))
            .gap(px(8.))
            .rounded(px(9.))
            .border_1()
            .border_color(paint.line())
            .text_size(px(13.))
            .role(gpui::Role::Button)
            .aria_label(words.clone())
            .child(symbol(icon_of(&self.field.kind)).size(px(18.)))
            .child(div().flex_1().child(label(&self.field.kind, cx)))
            .when(self.is_known, |shown| shown.opacity(0.6))
            .when(!self.is_known, |shown| {
                shown
                    .cursor_pointer()
                    // Its name: stands with its role above.
                    .pressed(paint.focus_ring)
                    .hover(|shown| shown.bg(paint.state_hover))
                    .child(symbol("keyboard_arrow_down").size(px(18.)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.kinds.take().is_none() {
                            let hint = cx.text("projects.panel.search");
                            let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
                            cx.subscribe(&find, |this: &mut Self, _, event, cx| {
                                if let (InputEvent::Change, Some((_, at))) =
                                    (event, &mut this.kinds)
                                {
                                    *at = 0;
                                    cx.notify();
                                }
                            })
                            .detach();
                            let focus = gpui::Focusable::focus_handle(find.read(cx), cx);
                            window.focus(&focus, cx);
                            this.kinds = Some((find, 0));
                        }
                        cx.notify();
                    }))
            })
            .named("field-kind");
        let copy = self.is_known.then(|| {
            row()
                .gap(px(8.))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(note(label("copyAs", cx), cx)),
                )
                .child(
                    button("copy-type")
                        .ghost()
                        .icon(glyph("content_copy"))
                        .worded(label("copy", cx))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let mut copy = this.read(cx);
                            copy.id = new_id();
                            let suffix = format!(" {}", label("copy", cx));
                            copy.name = copy
                                .name
                                .chars()
                                .take(LONG.saturating_sub(suffix.chars().count()))
                                .collect::<String>()
                                + &suffix;
                            let work = this.work.clone();
                            window.close_dialog(cx);
                            window.defer(cx, move |window, cx| open(&work, copy, window, cx));
                        }))
                        .named("copy-type"),
                )
        });
        let picker = self.draw_kinds(cx);
        column()
            .gap(px(6.))
            .child(field(words, shown, cx))
            .children(copy)
            .children(picker)
            .into_any_element()
    }
    fn found(&self, cx: &App) -> Vec<&'static str> {
        let wanted = self.kinds.as_ref().map(|(find, _)| find.read(cx).value());
        let wanted = wanted.unwrap_or_default().trim().to_lowercase();
        let fits = |kind: &&str| label(kind, cx).to_lowercase().contains(&wanted);
        let (reckoned, plain): (Vec<_>, Vec<_>) = KINDS
            .into_iter()
            .filter(fits)
            .partition(|kind| is_computed(kind));
        plain.into_iter().chain(reckoned).collect()
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.found(cx);
        let Some((_, at)) = &mut self.kinds else {
            return;
        };
        let last = found.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "down" => *at = (*at + 3).min(last),
            "up" => *at = at.saturating_sub(3),
            "tab" => *at = (*at + 1) % (last + 1),
            "enter" => {
                if let Some(kind) = found.get(*at) {
                    self.turn(kind, window, cx);
                }
            }
            "escape" => self.kinds = None,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    /// The kinds, three in a line, and those that are reckoned below them.
    fn draw_kinds(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (find, at) = self.kinds.as_ref()?;
        let paint = cx.paint();
        let found = self.found(cx);
        let one = |place: usize, kind: &'static str| {
            let is_on = self.field.kind == kind;
            row()
                .id(kind)
                .relative()
                .min_w_0()
                .px(px(8.))
                .py(px(7.))
                .gap(px(7.))
                .rounded(px(7.))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(label(kind, cx))
                .pressed(paint.focus_ring)
                .when(is_on, |one| {
                    one.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                        .font_weight(MEDIUM)
                })
                .when(!is_on && place == *at, |one| one.bg(paint.state_hover))
                .when(!is_on, |one| one.hover(|one| one.bg(paint.state_hover)))
                .child(symbol(icon_of(kind)).size(px(17.)).flex_none())
                .child(div().flex_1().min_w_0().child(label(kind, cx)))
                .children(is_on.then(|| symbol("check").size(px(16.)).flex_none()))
                .on_click(cx.listener(move |this, _, window, cx| this.turn(kind, window, cx)))
                .named(format!("kind {kind}"))
        };
        let split = found.iter().position(|kind| is_computed(kind));
        let split = split.unwrap_or(found.len());
        let lines = |from: usize, to: usize| {
            let some = found[from..to].iter().enumerate();
            div()
                .gap(px(3.))
                .tiles(3, some.map(|(at, kind)| one(from + at, kind)))
        };
        let none = found.is_empty().then(|| {
            div()
                .p(px(8.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("projects.plan.noResults"))
        });
        let reckoned = (split < found.len()).then(|| {
            lines(split, found.len())
                .pt(px(6.))
                .when(split > 0, |lines| {
                    lines.border_t_1().border_color(paint.outline_variant)
                })
        });
        let picker = column()
            .relative()
            .gap(px(6.))
            .p(px(6.))
            .rounded(px(9.))
            .border_1()
            .border_color(paint.outline_variant)
            .text_size(px(13.))
            .capture_key_down(cx.listener(Self::key))
            .child(
                input(seeks(find, cx), cx)
                    .aria_label(cx.text("projects.panel.search"))
                    .prefix(symbol("search").size(px(18.))),
            )
            .children(none)
            .children((split > 0).then(|| lines(0, split)))
            .children(reckoned)
            .named("kinds");
        Some(picker.into_any_element())
    }
    fn draw_options(&self, work: &Work, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let count = self.options.len();
        let lines = self.options.iter().enumerate().map(|(at, line)| {
            let is_open = self.palette == Some(at);
            let swatch = div()
                .id(("swatch", at))
                .relative()
                .flex_none()
                .p(px(6.))
                .rounded(px(7.))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(label("color", cx))
                .aria_expanded(is_open)
                .pressed(paint.focus_ring)
                .hover(|swatch| swatch.bg(paint.state_hover))
                .child(dot_of(&line.entry.color, 16., cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.palette = (this.palette != Some(at)).then_some(at);
                    cx.notify();
                }))
                .named(format!("color {at}"));
            let colors = is_open.then(|| self.draw_colors(at, &line.entry.color, cx));
            let form = cx.entity();
            let moves = steps(at, count, cx, move |next, window, cx| {
                form.update(cx, |this, cx| {
                    let line = this.options.remove(at);
                    this.options.insert(next, line);
                    this.palette = None;
                    this.offer(window, cx);
                });
            });
            let is_used = self.is_used(work, &line.entry.id);
            let words = label(if is_used { "inUse" } else { "delete" }, cx);
            row()
                .relative()
                .min_h(px(46.))
                .gap(px(4.))
                .border_b_1()
                .border_color(paint.outline_variant)
                .child(div().relative().child(swatch).children(colors))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .child(input(&line.name, cx).aria_label(label("option", cx)))
                        .named(format!("option {at}")),
                )
                .children(moves)
                .child(
                    icon_button(("remove-option", at), "close", words)
                        .disabled(is_used)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let line = this.options.remove(at);
                            if let Some(defaults) = &mut this.field.defaults {
                                defaults.retain(|id| *id != line.entry.id);
                            }
                            this.palette = None;
                            this.offer(window, cx);
                        }))
                        .named(format!("remove-option {at}")),
                )
        });
        let lines = lines.collect::<Vec<_>>();
        let add = small_button("add-option")
            .ghost()
            .text_color(paint.primary)
            .icon(glyph("add").size(px(16.)))
            .worded(label("addOption", cx))
            .on_click(cx.listener(|this, _, window, cx| {
                let option = Self::option(this.options.len() + 1);
                this.add(option, window, cx);
                let name = &this.options[this.options.len() - 1].name;
                let focus = gpui::Focusable::focus_handle(name.read(cx), cx);
                window.focus(&focus, cx);
                this.offer(window, cx);
            }))
            .named("add-option");
        column()
            .children(lines)
            .child(row().pt(px(8.)).child(add))
            .into_any_element()
    }
    fn draw_colors(&self, at: usize, now: &str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let colors = COLORS.into_iter().enumerate().map(|(place, color)| {
            let is_on = now == color;
            div()
                .id(color)
                .relative()
                .flex_none()
                .size(px(18.))
                .rounded_full()
                .bg(tone(color, cx))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(SharedString::from(format!(
                    "{} {}",
                    label("color", cx),
                    place + 1
                )))
                .when(is_on, |dot| dot.border_2().border_color(paint.on_surface))
                .hover(|dot| dot.opacity(0.8))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.options[at].entry.color = color.into();
                    this.palette = None;
                    this.offer(window, cx);
                }))
                .named(format!("tone {color}"))
        });
        let colors = row()
            .absolute()
            .top_full()
            .at_start()
            .occlude()
            .p(px(10.))
            .gap(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.raised())
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.palette = None;
                cx.notify();
            }))
            .children(colors.collect::<Vec<_>>());
        deferred(colors).with_priority(1)
    }
    /// A field that holds one of several values, under its name.
    fn choice(
        &self,
        id: &'static str,
        words: &str,
        now: &str,
        choices: Vec<(String, SharedString)>,
        set: fn(&mut Field, String),
        cx: &Context<Self>,
    ) -> AnyElement {
        let form = cx.entity();
        let choice = choice_field(id, &now.to_owned(), choices, move |value, _, cx| {
            form.update(cx, |this, cx| {
                set(&mut this.field, value);
                cx.notify();
            });
        });
        field(label(words, cx), choice, cx).into_any_element()
    }
    fn draw_cycle(&self, work: &Work, cx: &Context<Self>) -> Vec<AnyElement> {
        let is_fixed = self.count(work) > 0;
        let days = self.field.cycle_days;
        let is_named = days.is_none_or(|days| [0, 7, 14].contains(&days));
        let now = days.filter(|_| is_named && days.is_some()).unwrap_or(-1);
        let form = cx.entity();
        let today = cx.clock().now().date().to_string();
        let choices = CYCLES.map(|(days, name)| (days, label(name, cx), is_fixed));
        let words = label("interval", cx);
        let cycle = ows_ui::pick::choice_line(
            "cycle-days",
            words.clone(),
            &now,
            choices.into(),
            is_fixed,
            move |days: i64, window, cx| {
                let today = today.clone();
                form.update(cx, |this, cx| {
                    let days = if days < 0 { 10 } else { days };
                    this.field.cycle_days = Some(days);
                    this.field.cycle_start.get_or_insert(today);
                    this.days.update(cx, |state, cx| {
                        state.set_value(days.to_string(), window, cx);
                    });
                    cx.notify();
                });
            },
        );
        let mut parts = vec![field(words, cycle, cx).into_any_element()];
        if now < 0 {
            let words = label("cycleDays", cx);
            let line = input(&self.days, cx)
                .aria_label(words.clone())
                .off(is_fixed, cx);
            parts.push(field(words, line, cx).into_any_element());
        }
        if days.is_none_or(|days| days > 0) {
            let words = label("cycleStart", cx);
            let day = Day::new(&self.begins)
                .disabled(is_fixed)
                .accessibility_label(words.clone());
            parts.push(field(words, day, cx).into_any_element());
        }
        if is_fixed {
            parts.push(note(label("fixedCycle", cx), cx));
        }
        parts
    }
    fn draw_reckoned(&self, work: &Work, cx: &Context<Self>) -> Vec<AnyElement> {
        let kind = self.field.kind.as_str();
        let is_lookup = kind == "lookup";
        let mut parts = vec![];
        if is_lookup {
            parts.push(note(label("firstRelation", cx), cx));
        } else {
            let ways = if kind == "formula" {
                ARITHMETIC
            } else {
                AGGREGATES
            };
            let ways = ways.map(|way| (way.to_owned(), label(way, cx)));
            let now = self.field.operation.clone().unwrap_or_default();
            parts.push(self.choice(
                "operation",
                "operation",
                &now,
                ways.into(),
                |field, way| field.operation = Some(way),
                cx,
            ));
        }
        let sources = self.sources(work);
        let named = |field: &Field| (field.id.clone(), SharedString::from(field.name.clone()));
        let none = || (String::new(), label("none", cx));
        let mut from = vec![none()];
        from.extend(sources.iter().map(|field| named(field)));
        let now = self.field.source_field.clone().unwrap_or_default();
        parts.push(self.choice(
            "source-field",
            "sourceField",
            &now,
            from,
            |field, id| field.source_field = Some(id),
            cx,
        ));
        if sources.is_empty() {
            let words = if is_lookup {
                "needSource"
            } else {
                "needNumber"
            };
            parts.push(note(label(words, cx), cx));
        }
        let (words, by) = if kind == "formula" {
            let mut by = vec![none()];
            by.extend(sources.iter().map(|field| named(field)));
            ("operand", by)
        } else {
            let relation = if is_lookup { "parentTask" } else { "children" };
            let mut by = vec![(relation.to_owned(), label(relation, cx))];
            let relations = work.table.fields.iter();
            let relations = relations.filter(|field| field.kind == "relation");
            by.extend(relations.map(named));
            ("relation", by)
        };
        let now = self.field.operand.clone().unwrap_or_default();
        parts.push(self.choice(
            "operand",
            words,
            &now,
            by,
            |field, id| field.operand = Some(id),
            cx,
        ));
        parts
    }
    fn draw_default(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(value) = self.default.clone() else {
            return vec![];
        };
        let needed = Checkbox::new("field-required")
            .label(label("required", cx))
            .checked(self.field.required == Some(true))
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.field.required = Some(*on);
                cx.notify();
            }))
            .named("field-required");
        vec![
            field(label("defaultValue", cx), value, cx).into_any_element(),
            needed.into_any_element(),
        ]
    }
}
/// What takes a field away, which asks first, with how many tasks have something in it.
fn removal(form: &Entity<FieldForm>, cx: &App) -> AnyElement {
    let this = form.read(cx);
    let place = row().flex_1();
    if !this.is_known || this.is_stages {
        return place.into_any_element();
    }
    let work = this.work.read(cx);
    let (stage, user) = this.needed(work);
    let is_held = stage.is_some() || user.is_some() || work.is_busy(cx);
    let (form, count) = (form.clone(), this.count(work));
    let remove = button("remove-field")
        .ghost()
        .when(!is_held, |button| button.text_color(cx.paint().error))
        .icon(glyph("delete"))
        .worded(label("delete", cx))
        .disabled(is_held)
        .on_click(move |_, window, cx| {
            let form = form.clone();
            confirm(
                label("delete", cx),
                format!("{} \u{b7} {count}", label("impact", cx)),
                label("confirm", cx),
                true,
                move |window, cx| form.update(cx, |this, cx| this.remove(window, cx)),
                window,
                cx,
            );
        })
        .named("remove-field");
    place.child(remove).into_any_element()
}
fn note(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(cx.paint().on_surface_variant)
        .child(cut(words.into()))
        .into_any_element()
}
impl Render for FieldForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let work = self.work.read(cx);
        let mut parts = vec![];
        if !self.is_stages {
            let words = label("fieldName", cx);
            let name = div()
                .relative()
                .child(input(&self.name, cx).aria_label(words.clone()))
                .named("field-name");
            parts.push(field(words, name, cx).into_any_element());
            parts.push(self.draw_kind(cx));
        }
        // What belongs to a kind waits until one is chosen.
        if self.kinds.is_none() {
            match self.field.kind.as_str() {
                "cycle" => parts.extend(self.draw_cycle(work, cx)),
                kind if is_computed(kind) => parts.extend(self.draw_reckoned(work, cx)),
                "currency" => {
                    let now = self.field.currency.clone().unwrap_or_else(|| "USD".into());
                    let all = CURRENCIES.map(|code| (code.to_owned(), code.into()));
                    parts.push(self.choice(
                        "currency",
                        "currency",
                        &now,
                        all.into(),
                        |field, code| field.currency = Some(code),
                        cx,
                    ));
                }
                _ => {}
            }
            if self.has_options() {
                parts.push(self.draw_options(work, cx));
            }
            parts.extend(self.draw_default(cx));
            let defaults = self.field.defaults.as_deref().unwrap_or_default();
            if !defaults.is_empty() && !grid::is_valid(&self.field, defaults) {
                parts.push(problem(label("invalidValue", cx), cx).into_any_element());
            }
            let (stage, user) = self.needed(work);
            if let Some(user) = &user {
                let words = format!("{} \u{b7} {user}", label("inUse", cx));
                parts.push(note(words, cx));
            }
            if let Some(stage) = &stage {
                let words = format!("{} \u{b7} {stage}", label("stage", cx));
                parts.push(note(words, cx));
            }
            let failed = work.problem(cx).map(|words| problem(words, cx));
            parts.extend(failed.map(IntoElement::into_any_element));
        }
        column()
            .gap(px(12.))
            .text_size(px(13.))
            .children(parts)
            .named("field-form")
    }
}
pub fn open(work: &Entity<Work>, field: Field, window: &mut Window, cx: &mut App) {
    let is_stages = field.id == "stage";
    let title = label(if is_stages { "stages" } else { "field" }, cx);
    let form = cx.new(|cx| FieldForm::new(work.clone(), field, window, cx));
    let focus = gpui::Focusable::focus_handle(form.read(cx).name.read(cx), cx);
    let (shown, asked, held) = (form.clone(), form.clone(), form.clone());
    Ask::new(title, label("save", cx))
        .width(560.)
        .aside(move |_, cx| removal(&held, cx))
        .ready(move |cx| {
            let form = asked.read(cx);
            form.kinds.is_none() && form.is_valid(cx) && !form.work.read(cx).is_busy(cx)
        })
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                form.update(cx, |form, cx| {
                    if form.kinds.is_none() && form.is_valid(cx) {
                        form.save(window, cx);
                    }
                });
                false
            },
            window,
            cx,
        );
    if !is_stages {
        window.focus(&focus, cx);
    }
}
