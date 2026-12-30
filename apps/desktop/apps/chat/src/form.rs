//! A dialog that asks for several things at once: words, people, choices and switches. It stays open until the
//! workspace took what was entered, so that a refusal costs nobody their input.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window, div, px,
};
use gpui_component::{
    Disableable, WindowExt, calendar,
    date_picker::DatePickerState,
    input::{InputState, TextareaState},
};
use jiff::civil::Date;
use ows_api::Capability;
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{Ask, column, field, input, quiet, row},
    people,
    pick::{self, People, Someone, choice_field},
    radio::{Radio, RadioGroup},
};
use serde_json::json;
use std::collections::HashSet;

/// An optional count may be empty. A malformed or out-of-range value is never a default.
pub struct Count {
    pub initial: Option<i64>,
    pub range: std::ops::RangeInclusive<i64>,
    pub hint: CountHint,
}

pub enum CountHint {
    Text(SharedString),
    Duration,
}

enum Kind {
    Line(Entity<InputState>),
    Count(Entity<InputState>, Count),
    Lines(Entity<TextareaState>),
    Day(Entity<DatePickerState>),
    Switch {
        on: bool,
        lead: Option<SharedString>,
        /// Why it cannot be changed.
        why: Option<SharedString>,
    },
    People(Entity<People>),
    Choice(String, Vec<(String, SharedString)>),
    Radios(String, Vec<(String, SharedString)>),
    /// Several people of a few: each with its id, its name, whether it stays, and whether it is chosen.
    Checks(Vec<Check>),
    Note,
}
struct Check {
    id: String,
    name: SharedString,
    fixed: bool,
    on: bool,
}
type Condition = Box<dyn Fn(&Form, &App) -> bool>;
struct Piece {
    name: &'static str,
    label: SharedString,
    kind: Kind,
    shown: Option<Condition>,
}

impl Piece {
    fn visible(&self, form: &Form, cx: &App) -> bool {
        self.shown.as_ref().is_none_or(|show| show(form, cx))
    }

    fn valid(&self, cx: &App) -> bool {
        match &self.kind {
            Kind::Count(state, spec) => {
                let value = state.read(cx).value();
                let text = value.trim();
                if text.is_empty() {
                    return spec.initial.is_none();
                }
                text.parse::<i64>().is_ok_and(|n| spec.range.contains(&n))
            }
            _ => true,
        }
    }
}

pub struct Form {
    pieces: Vec<Piece>,
    problem: Option<SharedString>,
    busy: bool,
    width: Option<f32>,
    ready: Option<Condition>,
    _typing: Vec<Subscription>,
}

impl Form {
    pub fn new() -> Self {
        Self {
            pieces: vec![],
            problem: None,
            busy: false,
            width: None,
            ready: None,
            _typing: vec![],
        }
    }
    /// As wide as the page makes the forms that hold more than a few lines.
    pub fn wide(mut self) -> Self {
        self.width = Some(680.);
        self
    }
    fn with(mut self, name: &'static str, label: SharedString, kind: Kind) -> Self {
        self.pieces.push(Piece {
            name,
            label,
            kind,
            shown: None,
        });
        self
    }
    pub fn line(
        self,
        name: &'static str,
        label: SharedString,
        value: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let value = value.to_owned();
        let state = cx.new(|cx| InputState::new(window, cx).default_value(value));
        self.with(name, label, Kind::Line(state))
    }
    pub fn lines(
        self,
        name: &'static str,
        label: SharedString,
        value: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let value = value.to_owned();
        let state = cx.new(|cx| {
            let state = TextareaState::new(window, cx);
            state.auto_grow(2, 8).default_value(value)
        });
        self.with(name, label, Kind::Lines(state))
    }
    /// A positive whole number with the allowed range beside it.
    pub fn count(
        self,
        name: &'static str,
        label: SharedString,
        spec: Count,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let value = spec.initial.map(|n| n.to_string()).unwrap_or_default();
        let state = cx.new(|cx| InputState::new(window, cx).default_value(value));
        self.with(name, label, Kind::Count(state, spec))
    }
    pub fn day(
        self,
        name: &'static str,
        label: SharedString,
        value: Option<Date>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state = ows_ui::pick::date_field(None, window, cx);
        state.update(cx, |state, cx| {
            state.set_date(calendar::Date::Single(value), window, cx);
        });
        self.with(name, label, Kind::Day(state))
    }
    pub fn switch(
        self,
        name: &'static str,
        label: SharedString,
        on: bool,
        lead: Option<SharedString>,
        why: Option<SharedString>,
    ) -> Self {
        self.with(name, label, Kind::Switch { on, lead, why })
    }
    pub fn people(self, name: &'static str, label: SharedString, people: Entity<People>) -> Self {
        self.with(name, label, Kind::People(people))
    }
    pub fn choice(
        self,
        name: &'static str,
        label: SharedString,
        value: &str,
        choices: Vec<(String, SharedString)>,
    ) -> Self {
        self.with(name, label, Kind::Choice(value.to_owned(), choices))
    }
    pub fn radios(
        self,
        name: &'static str,
        label: SharedString,
        value: &str,
        choices: Vec<(String, SharedString)>,
    ) -> Self {
        self.with(name, label, Kind::Radios(value.to_owned(), choices))
    }
    /// Everyone is chosen to begin with, and the ones that are fixed stay so.
    pub fn checks(
        self,
        name: &'static str,
        label: SharedString,
        all: Vec<(String, SharedString, bool)>,
    ) -> Self {
        let all = all.into_iter().map(|(id, name, fixed)| Check {
            id,
            name,
            fixed,
            on: true,
        });
        self.with(name, label, Kind::Checks(all.collect()))
    }
    /// What stands in the last field until something is written.
    pub fn hint(self, words: SharedString, window: &mut Window, cx: &mut App) -> Self {
        match self.pieces.last().map(|piece| &piece.kind) {
            Some(Kind::Line(state)) => {
                state.update(cx, |state, cx| state.set_placeholder(words, window, cx));
            }
            Some(Kind::Lines(state)) => {
                state.update(cx, |state, cx| state.set_placeholder(words, window, cx));
            }
            _ => {}
        }
        self
    }
    pub fn note(self, words: SharedString) -> Self {
        self.with("note", words, Kind::Note)
    }
    /// The last piece is there only while this holds.
    pub fn only_if(mut self, shown: impl Fn(&Self, &App) -> bool + 'static) -> Self {
        if let Some(piece) = self.pieces.last_mut() {
            piece.shown = Some(Box::new(shown));
        }
        self
    }

    fn piece(&self, name: &str) -> &Kind {
        let piece = self.pieces.iter().find(|piece| piece.name == name);
        &piece.expect("the form has what it is asked for").kind
    }
    pub fn text(&self, name: &str, cx: &App) -> String {
        match self.piece(name) {
            Kind::Line(state) | Kind::Count(state, ..) => state.read(cx).value().trim().to_owned(),
            Kind::Lines(state) => state.read(cx).value().trim().to_owned(),
            Kind::Choice(value, _) | Kind::Radios(value, _) => value.clone(),
            _ => String::new(),
        }
    }
    pub fn number(&self, name: &str, cx: &App) -> Option<i64> {
        self.text(name, cx).parse().ok()
    }
    /// The day that was chosen, as `2026-12-24`.
    pub fn date(&self, name: &str, cx: &App) -> Option<String> {
        match self.piece(name) {
            Kind::Day(state) => match state.read(cx).date() {
                calendar::Date::Single(day) => day.map(|day| day.to_string()),
                calendar::Date::Range(..) => None,
            },
            _ => None,
        }
    }
    pub fn is(&self, name: &str) -> bool {
        matches!(self.piece(name), Kind::Switch { on: true, .. })
    }
    pub fn chosen(&self, name: &str, cx: &App) -> Vec<Someone> {
        match self.piece(name) {
            Kind::People(people) => people.read(cx).chosen().to_vec(),
            _ => vec![],
        }
    }
    pub fn checked(&self, name: &str) -> Vec<String> {
        match self.piece(name) {
            Kind::Checks(all) => {
                let on = all.iter().filter(|one| one.on);
                on.map(|one| one.id.clone()).collect()
            }
            _ => vec![],
        }
    }
    pub fn refuse(&mut self, why: SharedString, cx: &mut Context<Self>) {
        self.problem = Some(why);
        cx.notify();
    }

    /// Sends what was entered. The dialog closes once the workspace took it, and says why where it did not.
    pub fn send<C: Capability>(
        &mut self,
        input: C::Input,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(C::Output, &mut Window, &mut App) + 'static,
    ) {
        self.run(window, cx, move |api| api.call::<C>(&input), then);
    }

    /// Does something with what was entered that takes several steps, off the screen's thread. The dialog closes once it
    /// is done, and says why where it is not.
    pub fn run<T: Send + 'static>(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(Api) -> Answer<T> + Send + 'static,
        then: impl FnOnce(T, &mut Window, &mut App) + 'static,
    ) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        self.problem = None;
        cx.work_in(window, work, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    window.close_dialog(cx);
                    then(answer, window, cx);
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Puts the members of each chosen group in its place, and goes on with everyone's ids.
    pub fn expand(
        &mut self,
        chosen: Vec<Someone>,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<String>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if chosen.iter().all(|one| one.kind != "group") {
            let ids = chosen.into_iter().map(|one| one.id).collect();
            cx.defer_in(window, move |this, window, cx| then(this, ids, window, cx));
            return;
        }
        cx.work_in(
            window,
            move |api| members(&api, &chosen),
            move |this, ids, window, cx| match ids {
                Ok(ids) => then(this, ids, window, cx),
                Err(error) => this.refuse(cx.problem(&error), cx),
            },
        );
    }

    pub fn ready(mut self, check: impl Fn(&Self, &App) -> bool + 'static) -> Self {
        self.ready = Some(Box::new(check));
        self
    }

    fn can_submit(&self, cx: &App) -> bool {
        !self.busy
            && self.ready.as_ref().is_none_or(|check| check(self, cx))
            && self
                .pieces
                .iter()
                .all(|piece| piece.valid(cx) || !piece.visible(self, cx))
    }

    /// Opens the dialog. `submit` reads the form and sends it.
    pub fn open(
        self,
        title: SharedString,
        action: SharedString,
        submit: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let first = self
            .pieces
            .iter()
            .filter(|piece| piece.visible(&self, cx))
            .find_map(|piece| match &piece.kind {
                Kind::Line(state) | Kind::Count(state, ..) => Some(state.focus_handle(cx)),
                Kind::People(people) => Some(people.focus_handle(cx)),
                _ => None,
            });
        let mut ask = Ask::new(title, action);
        if let Some(width) = self.width {
            ask = ask.width(width);
        }
        let form = cx.new(|_| self);
        form.update(cx, |form, cx| {
            // Typing and changing recipients can each bring another field into sight.
            for piece in &form.pieces {
                let redraw = match &piece.kind {
                    Kind::Line(line) | Kind::Count(line, ..) => {
                        cx.observe(line, |_, _, cx| cx.notify())
                    }
                    Kind::People(people) => cx.observe(people, |_, _, cx| cx.notify()),
                    _ => continue,
                };
                form._typing.push(redraw);
            }
        });
        let ready = form.clone();
        let ask = ask.ready(move |cx| ready.read(cx).can_submit(cx));
        let shown = form.clone();
        ask.open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                form.update(cx, |form, cx| {
                    if form.can_submit(cx) {
                        submit(form, window, cx);
                    }
                });
                false
            },
            window,
            cx,
        );
        if let Some(first) = first {
            first.focus(window, cx);
        }
    }

    fn draw(&self, piece: &Piece, cx: &mut Context<Self>) -> AnyElement {
        let name = piece.name;
        let label = piece.label.clone();
        match &piece.kind {
            Kind::Line(state) => {
                let line = div()
                    .relative()
                    .child(input(state, cx).aria_label(label.clone()))
                    .named(name);
                field(label, line, cx).into_any_element()
            }
            Kind::Count(state, spec) => {
                let valid = piece.valid(cx);
                let hint = match &spec.hint {
                    CountHint::Text(text) => text.clone(),
                    CountHint::Duration => {
                        let duration = |n| crate::new::span(n, cx).to_string();
                        let min = duration(*spec.range.start());
                        let max = duration(*spec.range.end());
                        let current = self
                            .number(name, cx)
                            .filter(|_| valid)
                            .map(duration)
                            .unwrap_or_else(|| "—".into());
                        cx.text_with(
                            "chat.ephemeral.rangeHint",
                            &[
                                ("min", (&min).into()),
                                ("max", (&max).into()),
                                ("current", (&current).into()),
                            ],
                        )
                    }
                };
                let error = (!valid).then(|| hint.clone());
                let hint = quiet(hint, cx);
                let words = column().flex_1().min_w_0().says(label.clone()).child(hint);
                let number = div()
                    .relative()
                    .w(px(if matches!(spec.hint, CountHint::Duration) {
                        112.
                    } else {
                        96.
                    }))
                    .child(ows_ui::parts::validated_input(
                        state,
                        input(state, cx).aria_label(label),
                        error,
                        cx,
                    ))
                    .named(name);
                row()
                    .gap(px(12.))
                    .child(words)
                    .child(number)
                    .into_any_element()
            }
            Kind::Lines(state) => {
                // Three lines in a wide form, and two in the others.
                let high = px(if self.width.is_some() { 84. } else { 56. });
                let lines = ows_ui::parts::area(state, cx)
                    .aria_label(label.clone())
                    .min_h(high);
                let lines = div().relative().child(lines).named(name);
                field(label, lines, cx).into_any_element()
            }
            Kind::Day(state) => {
                let day = pick::Day::new(state).cleanable(true);
                let day = div().relative().w(px(220.)).child(day).named(name);
                field(label, day, cx).into_any_element()
            }
            Kind::People(people) => {
                let people = div().relative().child(people.clone()).named(name);
                field(label, people, cx).into_any_element()
            }
            Kind::Choice(value, choices) => {
                let view = cx.entity();
                let button = choice_field(name, value, choices.clone(), move |value, _, cx| {
                    view.update(cx, |this, cx| {
                        let mut pieces = this.pieces.iter_mut();
                        let piece = pieces.find(|piece| piece.name == name);
                        if let Some(Kind::Choice(kept, _)) = piece.map(|piece| &mut piece.kind) {
                            *kept = value;
                        }
                        cx.notify();
                    });
                });
                field(label, button, cx).into_any_element()
            }
            Kind::Radios(value, choices) => {
                let selected = choices.iter().position(|(key, _)| key == value);
                let fixed = choices.len() == 1 || self.busy;
                let options = choices.iter().enumerate().map(|(at, (key, words))| {
                    let radio = Radio::new((name, at)).label(words.clone());
                    choice_row(radio, key == value, fixed, cx)
                        .relative()
                        .named(format!("{name} {key}"))
                });
                let group = RadioGroup::vertical(name)
                    .selected_index(selected)
                    .disabled(fixed)
                    .children(options)
                    .on_click(cx.listener(move |this, at: &usize, _, cx| {
                        let piece = this.pieces.iter_mut().find(|piece| piece.name == name);
                        if let Some(Kind::Radios(value, choices)) =
                            piece.map(|piece| &mut piece.kind)
                        {
                            value.clone_from(&choices[*at].0);
                        }
                        cx.notify();
                    }));
                let title = div().font_weight(ows_ui::MEDIUM).says(label);
                column()
                    .relative()
                    .gap(px(8.))
                    .child(title)
                    .child(group)
                    .named(name)
                    .into_any_element()
            }
            Kind::Switch { on, lead, why } => {
                let lead = why.clone().or_else(|| lead.clone());
                let check = Checkbox::new(name)
                    .label(label)
                    .checked(*on)
                    .disabled(why.is_some())
                    .on_click(cx.listener(move |this, now: &bool, _, cx| {
                        let mut pieces = this.pieces.iter_mut();
                        let piece = pieces.find(|piece| piece.name == name);
                        if let Some(Kind::Switch { on, .. }) = piece.map(|piece| &mut piece.kind) {
                            *on = *now;
                        }
                        cx.notify();
                    }));
                column()
                    .child(div().relative().child(check).named(name))
                    .children(lead.map(|lead| quiet(lead, cx).ps(px(24.))))
                    .into_any_element()
            }
            Kind::Checks(all) => {
                let all = all.iter().enumerate().map(|(at, one)| {
                    let who = one.name.clone();
                    let face = people::person(&one.id, who.clone(), None, 22., cx);
                    let who = div()
                        .text_size(px(13.))
                        .font_weight(ows_ui::MEDIUM)
                        .says(who);
                    let check = Checkbox::new((name, at))
                        .accessibility_label(one.name.clone())
                        .child(row().gap(px(6.)).child(face).child(who))
                        .checked(one.on)
                        .disabled(one.fixed)
                        .on_click(cx.listener(move |this, now: &bool, _, cx| {
                            let mut pieces = this.pieces.iter_mut();
                            let piece = pieces.find(|piece| piece.name == name);
                            if let Some(Kind::Checks(all)) = piece.map(|piece| &mut piece.kind) {
                                all[at].on = *now;
                            }
                            cx.notify();
                        }));
                    let place = div().relative().child(check);
                    place.named(format!("check {}", one.name))
                });
                let all: Vec<_> = all.collect();
                field(label, column().gap(px(4.)).children(all), cx).into_any_element()
            }
            Kind::Note => {
                let words = quiet(label, cx).relative();
                words.named(name).into_any_element()
            }
        }
    }
}

/// Give the whole answer a hit target, including the space beside a short label.
pub fn choice_row<T: Styled + InteractiveElement>(
    option: T,
    selected: bool,
    fixed: bool,
    cx: &App,
) -> T {
    let paint = cx.paint();
    let option = option.w_full().px(px(12.)).py(px(9.));
    if selected {
        option
            .bg(paint.secondary_container)
            .text_color(paint.on_secondary_container)
    } else if fixed {
        option
    } else {
        option.hover(|row| row.bg(paint.state_hover))
    }
}

/// The people chosen, with the members of each group that is among them, everyone once.
fn members(api: &Api, chosen: &[Someone]) -> Answer<Vec<String>> {
    let mut ids: Vec<String> = vec![];
    for one in chosen {
        if one.kind != "group" {
            ids.push(one.id.clone());
            continue;
        }
        let input = json!({ "id": one.id });
        let found = api.call_value("organization.group.members.expanded", &input)?;
        let members = found["members"].as_array().into_iter().flatten();
        ids.extend(members.filter_map(|one| Some(one["userId"].as_str()?.to_owned())));
    }
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    Ok(ids)
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let shown = |piece: &&Piece| piece.visible(self, cx);
        let pieces: Vec<_> = self.pieces.iter().filter(shown).collect();
        let pieces: Vec<_> = pieces
            .into_iter()
            .map(|piece| self.draw(piece, cx))
            .collect();
        let problem = self.problem.clone().map(|problem| {
            let words = div().relative().text_color(paint.error).says(problem);
            words.font_weight(ows_ui::MEDIUM).named("form-problem")
        });
        column()
            .gap(px(14.))
            .children(pieces)
            .children(problem)
            .children(self.busy.then(|| quiet(cx.text("chat.saving"), cx)))
    }
}
