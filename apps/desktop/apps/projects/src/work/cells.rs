//! What stands in a cell, and the small form under it that changes it. A list, a card and the details of a task show
//! the same cells.

pub mod direct;

use gpui::{
    Anchor, AnyElement, App, Context, Div, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, KeyDownEvent, Render, Role, SharedString, Stateful, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    calendar::Date as Picked,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
};
use jiff::civil::Date;
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    cut::cut,
    money,
    parts::{
        Pressed, Worded, column, glyph, quiet, row, small_button, small_input, symbol,
        tiny_icon_button,
    },
    pick::{Day, date_field},
    who,
    written::seeks,
};

use super::{
    Work,
    assignees::{Assignees, Picked as AssigneePicked},
    changes::Edit,
    grid, label,
    model::{self, Choice, Field, Model, Put},
    popup::{Drafts, popup},
    tone::{bar, dot, dot_of, icon_of, tag},
    value::{Said, Value},
};
use crate::{
    details::timing,
    sources::{Item, Kind},
    span::Span,
};

/// Where a cell stands, which decides how much room it takes.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Table,
    Card,
    Detail,
}

/// The cells of one list, board or task: one of them at a time is being changed.
pub struct Cells {
    pub work: Entity<Work>,
    preview: Option<direct::Preview>,
    open: Option<(SharedString, Entity<Editor>)>,
    /// Where the keyboard was before.
    from: Option<FocusHandle>,
    _heard: Option<Subscription>,
}

impl Cells {
    pub fn new(work: Entity<Work>, _: &mut Context<Self>) -> Self {
        Self {
            work,
            open: None,
            preview: None,
            from: None,
            _heard: None,
        }
    }
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
    /// Opens the form of a cell. `place` names the cell among all that are drawn.
    pub fn open(
        &mut self,
        place: SharedString,
        item: &Item,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.work.read(cx).is_busy(cx) {
            return;
        }
        self.from = window.focused(cx);
        self.work.update(cx, |work, cx| work.fail(None, cx));
        let work = self.work.clone();
        let (item, key) = (item.clone(), key.to_owned());
        let editor = cx.new(|cx| Editor::new(work, item, key, window, cx));
        let heard = cx.subscribe_in(&editor, window, |this, _, _: &Done, window, cx| {
            this.close(window, cx);
        });
        self._heard = Some(heard);
        self.open = Some((place, editor));
        cx.notify();
    }
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        self._heard = None;
        if let Some(from) = self.from.take() {
            window.focus(&from, cx);
        }
        cx.notify();
    }
    /// The form of the cell at this place, while it is open.
    pub(super) fn editor(&self, place: &SharedString) -> Option<&Entity<Editor>> {
        let open = self.open.as_ref().filter(|(at, _)| at == place);
        open.map(|(_, editor)| editor)
    }
}

/// Whether somebody may say in the project who has this task.
pub fn may_assign(work: &Work, item: &Item) -> bool {
    work.can_edit() && work.is_own(item) && item.editable && item.status == "open"
}
/// Whether a cell can be changed here.
pub fn may_change(work: &Work, item: &Item, key: &str) -> bool {
    if item.kind != Kind::Task || !work.can_edit() {
        return false;
    }
    match key {
        "owner" => may_assign(work, item),
        _ => grid::is_writable(key, work.model.field(key)),
    }
}

/// A number as the field writes it: its currency, or a share of a hundred.
pub fn number(value: f64, field: Option<&Field>, places: usize) -> SharedString {
    match field.map(|field| field.kind.as_str()) {
        Some("currency") => {
            let code = field.and_then(|field| field.currency.as_deref());
            money::money(value, Some(code.unwrap_or("USD")))
        }
        Some("percent") => money::percent(value, 2).into(),
        _ => money::number(value, places).into(),
    }
}

/// What a cell says.
pub fn shown(model: &Model, item: &Item, key: &str, look: Look, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let raw = model.values(item, key);
    let Some(first) = raw.first() else {
        return div()
            .text_color(paint.outline)
            .child("\u{2014}")
            .into_any_element();
    };
    let own = model.field(key);
    let field = own
        .filter(|field| field.kind == "lookup")
        .and_then(|field| model.field(field.source_field.as_deref()?))
        .or(own);
    if let Some(options) = model.options(key) {
        let current = field
            .filter(|field| field.kind == "cycle")
            .map(|field| model.resolved(&field.id, "@current").to_owned());
        let tags = raw.iter().map(|value| {
            let option = options.iter().find(|option| option.id == *value);
            let name = match option {
                _ if current.as_ref() == Some(value) => label("current", cx),
                Some(option) => option.name.clone().into(),
                None => label("none", cx),
            };
            let color = option.map_or("", |option| option.color.as_str());
            match look {
                Look::Card => super::tone::bare_tag(color, cx)
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .child(dot_of(color, 6., cx))
                    .child(div().min_w_0().truncate().child(cut(name))),
                _ => tag(color, name, cx),
            }
        });
        return row()
            .min_w_0()
            .max_w_full()
            .gap(px(6.))
            .overflow_hidden()
            .children(tags)
            .into_any_element();
    }
    let kind = field.map(|field| field.kind.as_str()).unwrap_or_default();
    let value = first.parse::<f64>().unwrap_or_default();
    match kind {
        "percent" => row()
            .min_w_0()
            .w_full()
            .gap(px(6.))
            .child(
                bar(value as f32 / 100., paint.primary, cx)
                    .flex_1()
                    .min_w(px(40.)),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .says(number(value, field, 2)),
            )
            .into_any_element(),
        "currency" | "number" | "formula" | "rollup" => div()
            .min_w_0()
            .truncate()
            .child(cut(number(value, field, 10)))
            .into_any_element(),
        _ => div()
            .min_w_0()
            .truncate()
            .child(cut(raw.join(" \u{2013} ")))
            .into_any_element(),
    }
}
/// Who has a task, with their card.
pub fn owner(place: &SharedString, item: &Item, cx: &App) -> Option<AnyElement> {
    let person = item.assignee.as_ref()?;
    let card = who::Card::person(person.id.clone(), person.name.clone());
    let id = SharedString::from(format!("{place} who"));
    let chip = who::chip(id, card, 22., cx);
    Some(div().min_w_0().child(chip).into_any_element())
}

/// A cell, which opens its form where it may be changed.
pub fn cell(
    cells: &Entity<Cells>,
    place: impl Into<SharedString>,
    item: &Item,
    key: &str,
    look: Look,
    cx: &App,
) -> AnyElement {
    let (place, read) = (place.into(), cells.read(cx));
    let work = read.work.read(cx);
    let model = &work.model;
    let named = model.name(key);
    let called = SharedString::from(format!("{named} \u{b7} {}", item.title));
    if look != Look::Card && key == "state" && item.kind == Kind::Task && work.can_edit() {
        if item.status == "pending"
            && item
                .assignee
                .as_ref()
                .is_some_and(|who| who.id == crate::goal::me(cx))
        {
            return direct::pending(&read.work, item, look, cx);
        }
        if direct::can_toggle(work, item, key) {
            return direct::check(&read.work, item, key, called, look, cx);
        }
    }
    let person = (key == "owner").then(|| owner(&place, item, cx)).flatten();
    let has_person = person.is_some();
    let shown = person.unwrap_or_else(|| shown(model, item, key, look, cx));
    if !may_change(work, item, key) {
        return div()
            .min_w_0()
            .max_w_full()
            .text_size(px(if look == Look::Card { 12. } else { 13. }))
            .child(shown)
            .into_any_element();
    }
    let editor = read.editor(&place);
    let opens = {
        let (cells, place) = (cells.clone(), place.clone());
        let (item, key) = (item.clone(), key.to_owned());
        move |window: &mut Window, cx: &mut App| {
            cells.update(cx, |cells, cx| {
                cells.open(place.clone(), &item, &key, window, cx);
            });
        }
    };
    let closes = {
        let cells = cells.clone();
        move |window: &mut Window, cx: &mut App| {
            cells.update(cx, |cells, cx| cells.close(window, cx));
        }
    };
    let id = SharedString::from(format!("open {place}"));
    let under = (Anchor::TopLeft, width_of(model.field(key)));
    let name = format!("cell {key} {}", item.title);
    if key == "owner" {
        let caret = tiny_icon_button(id.clone(), "keyboard_arrow_down", called)
            .on_click(move |_, window, cx| opens(window, cx))
            .named(format!("choose-owner {}", item.title));
        let caret = popup(
            place.clone(),
            caret,
            editor,
            (Anchor::TopRight, 320.),
            closes,
            cx,
        );
        let stays = editor.is_some() || !has_person;
        return row()
            .relative()
            .min_w_0()
            .group("owner")
            .when(look != Look::Card, |line| line.w_full().justify_between())
            .child(shown)
            .child(
                div()
                    .flex_none()
                    .when(!stays, |caret| {
                        // On a card it comes with everything else that can be changed there.
                        let over = if look == Look::Card { "card" } else { "owner" };
                        caret.invisible().group_hover(over, |caret| caret.visible())
                    })
                    .child(caret),
            )
            .named(name)
            .into_any_element();
    }
    if look != Look::Card
        && let Some(field) = model.field(key)
    {
        if field.kind == "checkbox" {
            let tick = direct::check(&read.work, item, key, called.clone(), look, cx);
            let caret = tiny_icon_button(id, "keyboard_arrow_down", called)
                .on_click(move |_, window, cx| opens(window, cx));
            return row()
                .w_full()
                .min_w_0()
                .child(tick)
                .child(popup(place, caret, editor, under, closes, cx))
                .named(name)
                .into_any_element();
        }
        if field.kind == "percent" {
            let (track, words) =
                direct::progress(cells, place.clone(), item, key, called.clone(), cx);
            let exact = pressable(id, called, look, cx)
                .flex_none()
                .w_auto()
                .whitespace_nowrap()
                .says(words)
                .on_click(move |_, window, cx| opens(window, cx));
            return row()
                .w_full()
                .gap(px(6.))
                .min_w_0()
                .child(track)
                .child(popup(place, exact, editor, under, closes, cx))
                .named(name)
                .into_any_element();
        }
    }
    let is_number = is_right(model, key);
    let caption = (look == Look::Card && model.options(key).is_none()).then(|| {
        quiet(named, cx)
            .text_size(px(12.))
            .max_w(px(86.))
            .truncate()
    });
    let press = pressable(id, called, look, cx)
        .when(is_number && look == Look::Table, |press| {
            press.justify_to_end()
        })
        .children(caption)
        .child(shown)
        .when(look == Look::Detail, |press| {
            press.justify_between().child(
                div()
                    .flex_none()
                    .invisible()
                    .group_hover("cell", |sign| sign.visible())
                    .child(symbol("keyboard_arrow_down").size(px(14.))),
            )
        })
        .on_click(move |event, window, cx| {
            let keys = event.modifiers();
            // With these a cell of a table is only chosen.
            if look == Look::Table && (keys.shift || keys.secondary(cx)) {
                return;
            }
            opens(window, cx);
        });
    div()
        .relative()
        .min_w_0()
        .when(look != Look::Card, |cell| cell.w_full())
        .child(popup(place, press, editor, under, closes, cx))
        .named(name)
        .into_any_element()
}
/// The page's `pw-cell`: a quiet button around what the cell says.
pub fn pressable(
    id: impl Into<ElementId>,
    called: SharedString,
    look: Look,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    let press = row()
        .id(id)
        .group("cell")
        .role(Role::Button)
        .aria_label(called)
        .min_w_0()
        .max_w_full()
        .cursor_pointer()
        .rounded(px(7.))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(paint.on_surface)
        .font_weight(FontWeight::NORMAL)
        .hover(|press| press.border_color(paint.outline_variant));
    match look {
        // A table is one stop of the keyboard, which moves in it with the arrows.
        Look::Table => press.w_full().h(px(30.)).px(px(5.)).text_size(px(13.)),
        Look::Card => press
            // Its name: stands with its role above.
            .pressed(paint.focus_ring)
            .gap(px(6.))
            .text_size(px(12.))
            .rounded(px(6.)),
        Look::Detail => press
            // Its name: stands with its role above.
            .pressed(paint.focus_ring)
            .w_full()
            .min_h(px(30.))
            .px(px(6.))
            .gap(px(6.))
            .text_size(px(13.)),
    }
}
/// Whether a column stands at its right edge, as numbers do.
pub fn is_right(model: &Model, key: &str) -> bool {
    let Some(field) = model.field(key) else {
        return false;
    };
    match field.kind.as_str() {
        "formula" | "rollup" => true,
        "lookup" => {
            let source = field.source_field.as_deref();
            let source = source.and_then(|source| model.field(source));
            source.is_some_and(|source| model::is_numeric(&source.kind))
        }
        kind => model::is_numeric(kind),
    }
}
fn width_of(field: Option<&Field>) -> f32 {
    match field.map(|field| field.kind.as_str()) {
        Some("cycle") => 324.,
        Some("longText") => 336.,
        Some("range") => 290.,
        _ => 250.,
    }
}

/// The form of a cell is done.
struct Done;
enum What {
    /// One of a few: a press is the change.
    Quick,
    /// Written, or several at once: a button saves it.
    Written(Entity<Value>),
    Assignee(Entity<Assignees>),
    Schedule(Entity<Span>, jiff::tz::TimeZone),
}
pub(super) struct Editor {
    work: Entity<Work>,
    item: Item,
    key: String,
    field: Option<Field>,
    options: Vec<Choice>,
    before: Vec<String>,
    what: What,
    find: Option<Entity<InputState>>,
    /// Which of the options the keyboard is on.
    at: usize,
    focus: FocusHandle,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Done> for Editor {}
impl Drafts for Editor {
    fn is_changed(&self, cx: &App) -> bool {
        match &self.what {
            What::Quick | What::Assignee(_) => false,
            What::Schedule(span, zone) => {
                span.read(cx).is_wrong(cx)
                    || span.read(cx).value(cx) != timing::times(&self.item, zone)
            }
            What::Written(value) => value.read(cx).read(cx) != self.before,
        }
    }
}
impl Focusable for Editor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (&self.find, &self.what) {
            (Some(find), _) => find.focus_handle(cx),
            (None, What::Assignee(people)) => people.focus_handle(cx),
            (None, What::Written(value)) => value.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}
impl Editor {
    fn new(
        work: Entity<Work>,
        item: Item,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let read = work.read(cx);
        let model = read.model.clone();
        let project = read.current.clone();
        let field = model.field(&key).cloned();
        let mut heard = vec![cx.observe(&work, |_, _, cx| cx.notify())];
        let is_relation = field.as_ref().is_some_and(|field| field.kind == "relation");
        let options = model
            .options(&key)
            .filter(|_| key != "owner")
            .map(<[Choice]>::to_vec);
        let is_long = options.as_ref().is_some_and(|all| all.len() > 10);
        let options = options.map(|mut all| {
            all.retain(|option| {
                !(key == "parentTask" && !model.can_parent(&item.id, &option.id)
                    || is_relation && option.id == item.id)
            });
            all
        });
        let before = model.values(&item, &key);
        let is_many = field
            .as_ref()
            .is_some_and(|field| model::is_many(&field.kind));
        let what = if key == "owner" {
            let selected = before.first().cloned().unwrap_or_default();
            let people =
                cx.new(|cx| Assignees::new(&project, model.people.clone(), selected, window, cx));
            heard.push(cx.subscribe_in(
                &people,
                window,
                |this, _, picked: &AssigneePicked, window, cx| {
                    if this.work.read(cx).is_busy(cx) {
                        return;
                    }
                    if this.before.contains(&picked.0) {
                        cx.emit(Done);
                    } else {
                        this.save(vec![picked.0.clone()], window, cx);
                    }
                },
            ));
            What::Assignee(people)
        } else if key == "due" {
            let zone = timing::task_zone(&item, cx);
            let span =
                cx.new(|cx| Span::new("schedule", timing::times(&item, &zone), 1, window, cx));
            heard.push(cx.observe(&span, |_, _, cx| cx.notify()));
            What::Schedule(span, zone)
        } else if options.is_some() && !is_many {
            What::Quick
        } else {
            let (field, options) = (field.clone(), options.clone());
            let (label, before) = (model.name(&key), before.clone());
            let value = cx.new(|cx| Value::new("cell", label, field, options, before, window, cx));
            heard.push(
                cx.subscribe_in(&value, window, |this, _, said, window, cx| {
                    if *said == Said::Entered && this.is_valid(cx) {
                        this.save_written(window, cx);
                    }
                    cx.notify();
                }),
            );
            What::Written(value)
        };
        let find = is_long.then(|| {
            let hint = cx.text("projects.panel.search");
            let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            heard.push(cx.subscribe(&find, |this, find, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.at = 0;
                    let wanted = find.read(cx).value();
                    if let What::Written(value) = &this.what {
                        value.update(cx, |value, cx| value.narrow(&wanted, cx));
                    }
                    cx.notify();
                }
            }));
            find
        });
        Self {
            work,
            item,
            field,
            options: options.unwrap_or_default(),
            before,
            what,
            find,
            at: 0,
            focus: cx.focus_handle(),
            key,
            _heard: heard,
        }
    }
    fn is_valid(&self, cx: &App) -> bool {
        if let What::Schedule(span, _) = &self.what {
            return !span.read(cx).is_wrong(cx) && self.is_changed(cx);
        }
        let What::Written(value) = &self.what else {
            return true;
        };
        let values = value.read(cx).read(cx);
        (self.field.as_ref()).is_none_or(|field| grid::is_valid(field, &values))
    }
    fn save_written(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let What::Schedule(span, zone) = &self.what {
            let value = span.read(cx).value(cx);
            let this = cx.weak_entity();
            self.work.update(cx, |work, cx| {
                work.schedule(&self.item, zone, value, window, cx, move |_, window, cx| {
                    window.defer(cx, move |_, cx| {
                        let _ = this.update(cx, |_, cx| cx.emit(Done));
                    });
                });
            });
        } else if let What::Written(value) = &self.what {
            let values = value.read(cx).read(cx);
            self.save(values, window, cx);
        }
    }
    fn save(&mut self, values: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let done = move |_: &mut Work, window: &mut Window, cx: &mut Context<Work>| {
            window.defer(cx, move |_, cx| {
                let _ = this.update(cx, |_, cx| cx.emit(Done));
            });
        };
        let read = self.work.read(cx);
        if read.task(&self.item.id).is_none_or(|item| {
            !may_change(read, item, &self.key)
                || read.model.values(item, &self.key) != self.before
                || (self.key == "owner" && values.first().is_none_or(|id| !read.model.person(id)))
        }) {
            return self
                .work
                .update(cx, |work, cx| work.fail(Some(label("unsaved", cx)), cx));
        }
        let (item, key) = (self.item.clone(), self.key.clone());
        self.work.update(cx, |work, cx| {
            if key == "owner" {
                let edit = Edit {
                    owner: values.into_iter().next(),
                    ..Edit::default()
                };
                return work.edit(&item, edit, window, cx, done);
            }
            work.change(
                vec![item.id],
                &key,
                values,
                Put::Stay,
                None,
                window,
                cx,
                done,
            );
        });
    }
    /// What can be chosen now: none first, where the field may be empty.
    fn offered(&self, cx: &App) -> Vec<Option<Choice>> {
        let wanted = self.find.as_ref().map(|find| find.read(cx).value());
        let wanted = wanted.unwrap_or_default().trim().to_lowercase();
        let is_needed = self
            .field
            .as_ref()
            .is_some_and(|field| field.required == Some(true));
        let none = (!is_needed).then_some(None);
        let fitting = self
            .options
            .iter()
            .filter(|option| option.name.to_lowercase().contains(&wanted));
        none.into_iter().chain(fitting.cloned().map(Some)).collect()
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.what, What::Quick) {
            return;
        }
        let offered = self.offered(cx);
        let count = offered.len().max(1);
        match event.keystroke.key.as_str() {
            "down" => self.at = (self.at + 1) % count,
            "up" => self.at = (self.at + count - 1) % count,
            "enter" => {
                if let Some(one) = offered.get(self.at) {
                    let values = one.iter().map(|one| one.id.clone()).collect();
                    self.save(values, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn draw_quick(&self, is_busy: bool, cx: &mut Context<Self>) -> AnyElement {
        let offered = self.offered(cx);
        let nothing = offered.iter().flatten().next().is_none();
        let nothing = nothing.then(|| {
            quiet(cx.text("projects.plan.noResults"), cx)
                .text_size(px(13.))
                .px(px(10.))
                .py(px(6.))
        });
        let lines = offered.into_iter().enumerate().map(|(at, one)| {
            let (name, color) = match &one {
                Some(one) => (one.name.clone().into(), Some(one.color.clone())),
                None => (label("none", cx), None),
            };
            let is_on = one
                .as_ref()
                .is_some_and(|one| self.before.contains(&one.id));
            let values: Vec<String> = one.iter().map(|one| one.id.clone()).collect();
            let said = format!("choose {name}");
            option_line(at, name, color.as_deref(), is_on, self.at == at, cx)
                .when(!is_busy, |line| {
                    line.on_click(cx.listener(move |this, _, window, cx| {
                        this.save(values.clone(), window, cx);
                    }))
                })
                .relative()
                .named(said)
        });
        let lines = lines.collect::<Vec<_>>();
        column()
            .gap(px(3.))
            .children(lines)
            .children(nothing)
            .into_any_element()
    }
    fn draw_foot(&self, is_busy: bool, is_valid: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let is_needed = self
            .field
            .as_ref()
            .is_some_and(|field| field.required == Some(true));
        let address = self
            .field
            .as_ref()
            .filter(|field| field.kind == "url")
            .and(self.before.first())
            .cloned();
        let visit = address.map(|address| {
            small_button("visit")
                .ghost()
                .icon(glyph("open_in_new").size(px(16.)))
                .worded(label("visit", cx))
                .on_click(move |_, _, cx| cx.open_url(&address))
                .named("visit")
        });
        let clear = (!is_needed).then(|| {
            small_button("clear")
                .ghost()
                .disabled(is_busy)
                .worded(label("clear", cx))
                .on_click(cx.listener(|this, _, window, cx| {
                    if let What::Schedule(span, _) = &this.what {
                        span.update(cx, |span, cx| span.set(None, window, cx));
                        cx.notify();
                    } else {
                        this.save(vec![], window, cx)
                    }
                }))
                .named("clear")
        });
        let save = small_button("save")
            .primary()
            .disabled(is_busy || !is_valid)
            .worded(label("save", cx))
            .on_click(cx.listener(|this, _, window, cx| this.save_written(window, cx)))
            .named("save");
        row()
            .justify_to_end()
            .gap(px(8.))
            .pt(px(6.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .children(visit)
            .children(clear)
            .child(save)
    }
}
impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let (is_busy, problem) = (work.is_busy(cx), work.problem(cx));
        let name = if self.key == "due" {
            cx.text("projects.plan.timing")
        } else {
            work.model.name(&self.key)
        };
        let is_owner = self.key == "owner";
        let kind = self.field.as_ref().map_or(&self.key, |field| &field.kind);
        let head = (!is_owner).then(|| {
            row()
                .gap(px(7.))
                .px(px(10.))
                .pt(px(6.))
                .pb(px(2.))
                .text_size(px(13.))
                .font_weight(MEDIUM)
                .text_color(paint.on_surface_variant)
                .child(symbol(icon_of(kind)).size(px(16.)).flex_none())
                .child(div().min_w_0().says(name))
        });
        let find = self
            .find
            .as_ref()
            .map(|find| small_input(seeks(find, cx), cx).h(px(32.)));
        let is_valid = self.is_valid(cx);
        let (body, foot) = match &self.what {
            What::Quick => (self.draw_quick(is_busy, cx), None),
            What::Assignee(people) => (people.clone().into_any_element(), None),
            What::Schedule(span, zone) => {
                let span = span.clone();
                let text = zone.iana_name().unwrap_or_default().to_owned();
                let wrong = span.read(cx).is_wrong(cx).then(|| {
                    ows_ui::fields::hint(cx.text("projects.plan.rangeError"), cx)
                        .text_color(paint.error)
                });
                let foot = self.draw_foot(is_busy, is_valid, cx);
                span.update(cx, |span, _| span.closed = is_busy);
                let body = column()
                    .gap(px(8.))
                    .px(px(8.))
                    .child(quiet(text, cx))
                    .child(span)
                    .children(wrong);
                (body.into_any_element(), Some(foot))
            }
            What::Written(value) => {
                let is_wrong = !is_valid && !value.read(cx).read(cx).is_empty();
                let wrong = is_wrong.then(|| ows_ui::fields::hint(label("invalidValue", cx), cx));
                let body = column()
                    .gap(px(8.))
                    .child(value.clone())
                    .children(wrong.map(|wrong| wrong.text_color(paint.error)));
                (
                    body.into_any_element(),
                    Some(self.draw_foot(is_busy, is_valid, cx)),
                )
            }
        };
        column()
            .id("cell-form")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .relative()
            .w_full()
            .max_h(px(412.))
            .overflow_y_scroll()
            .p(px(7.))
            .gap(px(8.))
            .children(head)
            .children(find)
            .child(body)
            .children(foot)
            .children(problem.map(|problem| {
                div()
                    .px(px(8.))
                    .text_size(px(12.))
                    .text_color(paint.error)
                    .says(problem)
            }))
            .named("cell-form")
    }
}

/// One of the values of a popup, in the page's look of `pw-values`.
pub fn option_line(
    at: usize,
    name: SharedString,
    color: Option<&str>,
    is_on: bool,
    is_at: bool,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(("option", at))
        .role(Role::MenuItem)
        .aria_label(name.clone())
        .w_full()
        .min_w_0()
        .gap(px(9.))
        .px(px(10.))
        .py(px(7.))
        .rounded(px(7.))
        .border_1()
        .border_color(if is_at {
            paint.outline_variant
        } else {
            gpui::transparent_black()
        })
        .cursor_pointer()
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(paint.on_surface)
        .hover(|line| line.border_color(paint.outline_variant))
        .children(color.map(|color| dot(color, cx)))
        .child(div().flex_1().min_w_0().says(name))
        .when(is_on, |line| {
            line.bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .child(symbol("check").size(px(16.)).flex_none())
        })
}

/// The day a card is due, which can be changed on it.
pub struct Due {
    work: Entity<Work>,
    item: Item,
    day: Entity<DatePickerState>,
    focus: FocusHandle,
    _heard: Subscription,
}
impl EventEmitter<gpui::DismissEvent> for Due {}
impl Drafts for Due {
    fn is_changed(&self, cx: &App) -> bool {
        let day = self.day.read(cx).date().start();
        day.map(|day| day.to_string()) != self.item.due_date
    }
}
impl Focusable for Due {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Due {
    pub fn new(
        work: Entity<Work>,
        item: Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let day = item.due_date.as_deref().and_then(|day| day.parse().ok());
        let day = date_field(day, window, cx);
        Self {
            _heard: cx.observe(&day, |_, _, cx| cx.notify()),
            work,
            item,
            day,
            focus: cx.focus_handle(),
        }
    }
    fn save(&mut self, day: Option<Date>, window: &mut Window, cx: &mut Context<Self>) {
        let day = day.map(|day| day.to_string());
        if day == self.item.due_date {
            return cx.emit(gpui::DismissEvent);
        }
        let this = cx.entity().downgrade();
        let edit = Edit {
            due: Some(day),
            ..Edit::default()
        };
        let item = self.item.clone();
        self.work.update(cx, |work, cx| {
            work.edit(&item, edit, window, cx, move |_, window, cx| {
                window.defer(cx, move |_, cx| {
                    let _ = this.update(cx, |_, cx| cx.emit(gpui::DismissEvent));
                });
            });
        });
    }
}
impl Render for Due {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let (is_busy, problem) = (work.is_busy(cx), work.problem(cx));
        let clock = cx.clock();
        let today = match self.item.due_zone.as_deref() {
            Some(zone) => jiff::tz::TimeZone::get(zone)
                .map(|zone| zone.to_datetime(jiff::Timestamp::now()).date())
                .unwrap_or_else(|_| clock.now().date()),
            None => clock.now().date(),
        };
        let chosen = match self.day.read(cx).date() {
            Picked::Single(day) => day,
            _ => None,
        };
        let quick = |id: &'static str, words: SharedString, day: Option<Date>| {
            small_button(id)
                .outline()
                .disabled(is_busy)
                .worded(words)
                .on_click(cx.listener(move |this, _, window, cx| this.save(day, window, cx)))
                .named(id)
        };
        let label_of = cx.text("projects.links.deadline");
        let clear = self
            .item
            .due_date
            .is_some()
            .then(|| quick("due-none", label("clear", cx), None));
        column()
            .relative()
            .track_focus(&self.focus)
            .p(px(7.))
            .gap(px(14.))
            .child(
                column()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .says(label_of.clone())
                    .child(
                        Day::new(&self.day)
                            .cleanable(true)
                            .accessibility_label(label_of),
                    ),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(quick(
                        "due-today",
                        cx.text("projects.month.today"),
                        Some(today),
                    ))
                    .child(quick(
                        "due-tomorrow",
                        cx.text("projects.plan.tomorrow"),
                        today.tomorrow().ok(),
                    ))
                    .children(clear),
            )
            .child(
                small_button("due-save")
                    .primary()
                    .disabled(is_busy || chosen.is_none())
                    .worded(label("save", cx))
                    .on_click(cx.listener(move |this, _, window, cx| this.save(chosen, window, cx)))
                    .named("due-save"),
            )
            .children(problem.map(|problem| {
                div()
                    .text_size(px(12.))
                    .text_color(paint.error)
                    .says(problem)
            }))
            .named("due-form")
    }
}

/// Chooses a task among those that are changed together.
pub fn tick(work: &Entity<Work>, item: &Item, cx: &App) -> Option<AnyElement> {
    let read = work.read(cx);
    if item.kind != Kind::Task || !read.can_edit() {
        return None;
    }
    let is_on = read.selected.contains(&item.id);
    let (work, id) = (work.clone(), item.id.clone());
    let said = format!("{} \u{b7} {}", label("select", cx), item.title);
    let tick = Checkbox::new(SharedString::from(format!("select {}", item.id)))
        .accessibility_label(said)
        .checked(is_on)
        .on_change(move |on, _, cx| {
            work.update(cx, |work, cx| {
                let mut ids = work.selected.clone();
                ids.retain(|one| *one != id);
                if *on {
                    ids.push(id.clone());
                }
                work.select(ids, cx);
            });
        });
    let tick = div().relative().child(tick);
    Some(
        tick.named(format!("select {}", item.title))
            .into_any_element(),
    )
}

/// The ring before a task: full once it is done, and drawn round as far as the tasks under it are.
pub fn ring(work: &Entity<Work>, item: &Item, cx: &App) -> AnyElement {
    let (paint, read) = (cx.paint(), work.read(cx));
    let is_done = item.status == "done";
    let under = read.model.progress.get(&item.id).copied();
    let (share, said) = match under {
        Some((done, all)) => (
            (item.status == "open" && done > 0).then(|| done as f32 / all as f32),
            Some(format!("{} \u{b7} {done}/{all}", label("children", cx))),
        ),
        None => (None, None),
    };
    let may = item.editable && read.can_edit() && ["open", "done"].contains(&item.status.as_str());
    let line = match (is_done, share) {
        (true, _) => gpui::transparent_black(),
        (_, Some(_)) => paint.success,
        _ => paint.on_surface_variant,
    };
    let word = label(if is_done { "reopen" } else { "complete" }, cx);
    let called = SharedString::from(format!("{word} \u{b7} {}", item.title));
    let ring = row()
        .id(SharedString::from(format!("ring {}", item.id)))
        .justify_center()
        .flex_none()
        .size(px(17.))
        .rounded_full()
        .border(px(1.5))
        .border_color(line)
        .when(is_done, |ring| ring.bg(paint.success))
        .children(is_done.then(|| {
            symbol("check")
                .size(px(13.))
                .text_color(paint.on_success)
                .flex_none()
        }))
        .children(share.map(|share| arc(share, paint.success)));
    use ows_ui::tip::Tip;
    let ring = match said {
        Some(said) => ring.tip(said),
        None => ring,
    };
    if !may {
        return ring.into_any_element();
    }
    let (work, item, title) = (work.clone(), item.clone(), item.title.clone());
    let ring = ring
        .role(Role::Button)
        .aria_label(called)
        .pressed(paint.focus_ring)
        .cursor_pointer()
        .hover(|ring| ring.border_color(paint.success))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            work.update(cx, |work, cx| {
                if !work.is_busy(cx) {
                    work.complete(&item, window, cx);
                }
            });
        });
    div()
        .relative()
        .flex_none()
        .child(ring)
        .named(format!("complete {title}"))
        .into_any_element()
}
/// A part of a ring, from its top on.
fn arc(share: f32, ink: gpui::Hsla) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (middle, radius) = (bounds.center(), bounds.size.width * 0.4);
            let mut path = gpui::PathBuilder::stroke(px(2.));
            let steps = (share * 40.).ceil().max(2.) as usize;
            for step in 0..=steps {
                let turn = std::f32::consts::TAU * share * step as f32 / steps as f32;
                let at = middle + gpui::point(radius * turn.sin(), -radius * turn.cos());
                match step {
                    0 => path.move_to(at),
                    _ => path.line_to(at),
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size(px(11.))
}
