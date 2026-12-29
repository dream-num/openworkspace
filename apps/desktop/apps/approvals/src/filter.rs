//! What narrows the list of requests down, always there over it: where they come from, who takes part, their category,
//! department, state and template, and when they were sent.

use crate::{about::About, departments, model::Category, tone::inked};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
};
use jiff::civil::Date;
use ows_api::approvals as api;
use ows_ui::{
    Named, Paints, Sides, When, Words,
    parts::{button, column, holds, row, tiny_icon_button},
    people::person,
    pick::{Chosen, Day, People, choice_field, small_choice_button},
};

pub const KINDS: [&str; 6] = ["template", "file", "flow", "access", "agent", "definition"];
pub const STATES: [&str; 6] = [
    "pending",
    "returned",
    "approved",
    "declined",
    "withdrawn",
    "expired",
];

/// Said when something was chosen.
pub struct Narrowed;

pub struct Filter {
    about: Entity<About>,
    kind: Option<&'static str>,
    state: Option<&'static str>,
    template: Option<String>,
    category: Option<String>,
    department: Option<String>,
    /// Whether a category that was merged into another still stands alone.
    original: bool,
    /// For numbers, which are counted by neither person nor kinds of their own.
    counts: bool,
    /// For the records, which are of templates and files alone.
    records: bool,
    /// For requests that can be linked, which are found by a search besides.
    links: bool,
    person: Entity<People>,
    from: Entity<DatePickerState>,
    to: Entity<DatePickerState>,
    _heard: [Subscription; 3],
}
impl EventEmitter<Narrowed> for Filter {}

impl Filter {
    pub fn new(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("approvals.filter.personPlaceholder");
        let person = cx.new(|cx| People::new(hint, window, cx).one());
        let from = ows_ui::pick::date_field(None, window, cx);
        let to = ows_ui::pick::date_field(None, window, cx);
        let heard = [
            cx.subscribe(&person, |_, _, _: &Chosen, cx| cx.emit(Narrowed)),
            cx.subscribe(&from, |_, _, _: &DatePickerEvent, cx| cx.emit(Narrowed)),
            cx.subscribe(&to, |_, _, _: &DatePickerEvent, cx| cx.emit(Narrowed)),
        ];
        Self {
            about,
            kind: None,
            state: None,
            template: None,
            category: None,
            department: None,
            original: false,
            counts: false,
            records: false,
            links: false,
            person,
            from,
            to,
            _heard: heard,
        }
    }

    /// The filter of the analytics, which count the requests of templates and files.
    pub fn counting(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            counts: true,
            ..Self::new(about, window, cx)
        }
    }

    /// The filter of the requests that can be linked.
    pub fn linking(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            links: true,
            ..Self::new(about, window, cx)
        }
    }

    /// The filter of what waits for the person now.
    pub fn pending(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            state: Some("pending"),
            ..Self::new(about, window, cx)
        }
    }

    /// Whether it narrows the records.
    pub fn of_records(&mut self, records: bool, cx: &mut Context<Self>) {
        self.records = records;
        cx.notify();
    }

    fn date(&self, field: &Entity<DatePickerState>, cx: &Context<Self>) -> Option<Date> {
        field.read(cx).date().start()
    }
    /// What it asks of the server. A day begins and ends where the person is.
    pub fn input(&self, cx: &mut Context<Self>) -> api::HubListInput {
        let zone = cx.clock().zone.clone();
        let begin = |date: Date| {
            Some(
                date.at(0, 0, 0, 0)
                    .to_zoned_datetime(zone.clone())
                    .ok()?
                    .timestamp()
                    .as_millisecond(),
            )
        };
        let to = self
            .date(&self.to, cx)
            .and_then(|date| date.tomorrow().ok());
        api::HubListInput {
            kind: self.kind.map(str::to_owned),
            state: self.state.map(str::to_owned),
            template_id: self.template.clone(),
            category_id: self.category.clone(),
            department_id: self.department.clone(),
            original: Some(self.original),
            person_id: self.person.read(cx).ids().pop(),
            date_from: self.date(&self.from, cx).and_then(begin),
            date_to: to.and_then(begin).map(|end| end - 1),
            ..Default::default()
        }
    }
    /// The same for a report.
    pub fn counted(&self, cx: &mut Context<Self>) -> api::report_save::Filter {
        let input = self.input(cx);
        api::report_save::Filter {
            category_id: input.category_id,
            original: input.original.filter(|original| *original),
            department_id: input.department_id,
            template_id: input.template_id,
            kind: input.kind,
            state: input.state,
            date_from: input.date_from,
            date_to: input.date_to,
        }
    }
    pub fn count(&self, cx: &mut Context<Self>) -> usize {
        let dates = [&self.from, &self.to].map(|date| self.date(date, cx).is_some());
        let words = [
            self.kind.is_some(),
            self.state.is_some(),
            self.template.is_some(),
        ];
        let places = [
            self.category.is_some(),
            self.department.is_some(),
            self.original,
        ];
        let person = [!self.person.read(cx).chosen().is_empty()];
        let all = [&dates[..], &words, &places, &person].concat();
        all.into_iter().filter(|on| *on).count()
    }
    /// Shows what a report's line counted.
    pub fn set(
        &mut self,
        filter: api::report_save::Filter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = |all: &[&'static str], word: Option<String>| {
            all.iter()
                .copied()
                .find(|one| Some(*one) == word.as_deref())
        };
        self.kind = known(&KINDS, filter.kind);
        self.state = known(&STATES, filter.state);
        self.template = filter.template_id;
        self.category = filter.category_id;
        self.department = filter.department_id;
        self.original = filter.original.unwrap_or_default();
        self.person
            .update(cx, |person, cx| person.clear(window, cx));
        for (field, ms) in [(&self.from, filter.date_from), (&self.to, filter.date_to)] {
            let date = ms.map(|ms| cx.clock().at(ms).date());
            field.clone().update(cx, |field, cx| {
                field.set_date(Picked::Single(date), window, cx)
            });
        }
        cx.emit(Narrowed);
        cx.notify();
    }
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set(api::report_save::Filter::default(), window, cx);
    }

    /// Another source: one that has neither template nor category is not narrowed by them any more.
    fn choose_kind(&mut self, kind: Option<&'static str>) {
        self.kind = kind;
        if kind.is_some_and(|kind| !KINDS[..2].contains(&kind)) {
            (self.category, self.department, self.original) = (None, None, false);
        }
        if kind.is_some_and(|kind| kind != "template") {
            self.template = None;
        }
    }

    /// One of the choices, under what it is about. Without `can` it waits for another source.
    fn draw_choice<T: Clone + PartialEq + 'static>(
        &self,
        (id, label): (&'static str, &str),
        value: &Option<T>,
        choices: Vec<(Option<T>, SharedString)>,
        can: bool,
        chosen: fn(&mut Self, Option<T>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let this = cx.entity();
        let chosen = move |value, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                chosen(this, value);
                cx.emit(Narrowed);
                cx.notify();
            });
        };
        let now = choices.iter().find(|(one, _)| one == value);
        let now = now.map(|(_, name)| name.clone()).unwrap_or_default();
        let field = if !can {
            div()
                .relative()
                .child(holds(button(id), now).disabled(true))
                .named(id)
        } else {
            // As wide as what it holds and what stands over it; a long name is cut instead of pushing the others away.
            div()
                .when(!self.links, |field| field.max_w(px(WIDE)))
                .child(choice_field(id, value, choices, chosen))
        };
        labelled(cx.text(label), field, cx).into_any_element()
    }
    fn draw_kind(&self, cx: &mut Context<Self>) -> AnyElement {
        let few = self.counts || self.records;
        let kinds = if few { &KINDS[..2] } else { &KINDS };
        let kinds = kinds
            .iter()
            .map(|kind| (*kind, cx.text(&format!("approvals.subject.{kind}"))));
        let kinds = with_all(kinds.collect(), cx);
        let about = ("filter-kind", "approvals.filter.kind");
        self.draw_choice(about, &self.kind, kinds, true, Self::choose_kind, cx)
    }
    /// The sources alone, in a head: what they are about is said to who hears it.
    pub fn draw_sources(&self, cx: &mut Context<Self>) -> Div {
        let kinds = KINDS.map(|kind| (kind, cx.text(&format!("approvals.subject.{kind}"))));
        let this = cx.entity();
        let chosen = move |kind, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.choose_kind(kind);
                cx.emit(Narrowed);
                cx.notify();
            });
        };
        let kinds = with_all(kinds.into(), cx);
        small_choice_button("filter-kind", &self.kind, kinds, chosen)
    }
    fn draw_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let states = STATES.map(|state| (state, cx.text(&format!("approvals.status.{state}"))));
        self.draw_choice(
            ("filter-state", "approvals.filter.state"),
            &self.state,
            with_all(states.into(), cx),
            true,
            |this, state| this.state = state,
            cx,
        )
    }
    fn draw_template(&self, cx: &mut Context<Self>) -> AnyElement {
        let templates = self.about.read(cx).templates.ready();
        let templates = templates.into_iter().flat_map(|all| &all.templates);
        let templates = templates.map(|one| (one.id.clone(), one.title(cx).into()));
        self.draw_choice(
            ("filter-template", "approvals.filter.template"),
            &self.template,
            with_all(templates.collect(), cx),
            self.kind.is_none_or(|kind| kind == "template"),
            |this, id| this.template = id,
            cx,
        )
    }
    fn draw_category(&self, cx: &mut Context<Self>) -> AnyElement {
        let shown = |one: &&Category| self.original || one.merged_into.is_none();
        let categories = self.about.read(cx).categories().iter().filter(shown);
        let mut categories: Vec<_> = categories
            .map(|one| (one.id.clone(), SharedString::from(&one.name)))
            .collect();
        categories.push((String::new(), cx.text("approvals.unclassified")));
        self.draw_choice(
            ("filter-category", "approvals.classification"),
            &self.category,
            with_all(categories, cx),
            true,
            |this, id| this.category = id,
            cx,
        )
    }
    fn draw_department(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let catalog = self.about.read(cx).catalog.ready();
        let all = catalog.into_iter().flat_map(|all| &all.departments);
        let mut all: Vec<_> = all
            .map(|one| {
                let name = one.name.trim_start_matches('/').to_owned();
                (one.id.clone(), SharedString::from(name))
            })
            .collect();
        if all.is_empty() && !self.counts {
            return None;
        }
        if !self.counts {
            all.push((String::new(), cx.text("approvals.noDepartment")));
        }
        let this = cx.entity();
        let label = cx.text("approvals.department");
        let chosen = move |id: Option<String>, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.department = id;
                cx.emit(Narrowed);
                cx.notify();
            });
        };
        let field = departments::field(
            "filter-department",
            label.clone(),
            self.department.clone(),
            all,
            chosen,
            cx,
        );
        Some(labelled(label, field, cx).into_any_element())
    }
    /// Whether categories that were merged count as one. It is asked only where some were.
    fn draw_grouping(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut all = self.about.read(cx).categories().iter();
        all.any(|one| one.merged_into.is_some()).then(|| {
            let choices = vec![
                (None, cx.text("approvals.combined")),
                (Some(()), cx.text("approvals.original")),
            ];
            self.draw_choice(
                ("filter-grouping", "approvals.grouping"),
                &self.original.then_some(()),
                choices,
                true,
                |this, original| (this.original, this.category) = (original.is_some(), None),
                cx,
            )
        })
    }
    fn draw_day(
        &self,
        name: &'static str,
        label: &str,
        state: &Entity<DatePickerState>,
        cx: &App,
    ) -> AnyElement {
        let picker = Day::new(state)
            .cleanable(true)
            .accessibility_label(cx.text(label))
            .placeholder(cx.text("approvals.form.dateHint"));
        let field = div()
            .relative()
            .when(!self.links, |field| field.w(px(160.)))
            .child(picker)
            .named(name);
        labelled(cx.text(label), field, cx).into_any_element()
    }
    /// The field that finds who takes part. Who was found stands in its place.
    fn draw_person(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = cx.text("approvals.filter.person");
        let Some(who) = self.person.read(cx).chosen().first().cloned() else {
            let field = div()
                .relative()
                .w(px(WIDE))
                .max_w_full()
                .child(self.person.clone())
                .named("filter-person");
            return labelled(label, field, cx).into_any_element();
        };
        let paint = cx.paint();
        let ink = paint.on_secondary_container;
        let without = tiny_icon_button(
            "other-person",
            "close",
            cx.text("approvals.filter.clearPerson"),
        )
        .text_color(ink)
        .on_click(cx.listener(|this, _, window, cx| {
            this.person
                .update(cx, |person, cx| person.clear(window, cx));
            cx.emit(Narrowed);
            cx.notify();
        }));
        let pill = row()
            .relative()
            .h(px(30.))
            .rounded(px(4.))
            .bg(paint.secondary_container)
            .text_color(ink)
            .text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .ps(px(4.))
            .pe(px(2.))
            .gap(px(6.))
            .child(person(&who.id, who.name.clone(), who.picture, 22., cx))
            .child(
                div()
                    .max_w(px(200.))
                    .truncate()
                    .child(ows_ui::cut::cut(who.name)),
            )
            .child(without.named("other-person"))
            .named("filtered-person");
        labelled(label, row().h(px(36.)).child(pill), cx).into_any_element()
    }
}

impl Render for Filter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let from = self.draw_day("filter-from", "approvals.filter.from", &self.from, cx);
        let to = self.draw_day("filter-to", "approvals.filter.to", &self.to, cx);
        let mut all = vec![];
        if self.links {
            // Those that stand over a list in a dialog share its width.
            let four = [self.draw_state(cx), self.draw_template(cx), from, to];
            let share = |one| div().flex_1().min_w(px(150.)).child(one);
            all.extend(four.map(|one| share(one).into_any_element()));
        } else if self.counts {
            all.extend([from, to, self.draw_kind(cx), self.draw_template(cx)]);
            all.push(self.draw_category(cx));
            all.extend(self.draw_department(cx));
            all.push(self.draw_state(cx));
            all.extend(self.draw_grouping(cx));
        } else {
            all.extend([self.draw_kind(cx), self.draw_person(cx)]);
            if self.kind.is_none_or(|kind| KINDS[..2].contains(&kind)) {
                all.push(self.draw_category(cx));
                all.extend(self.draw_department(cx));
                all.extend(self.draw_grouping(cx));
            }
            all.extend([self.draw_state(cx), self.draw_template(cx), from, to]);
        }
        let clear = (!self.counts && self.count(cx) > 0).then(|| {
            let words = cx.text("approvals.filter.clear");
            let clear = button("clear-filters")
                .ghost()
                .accessibility_label(words.clone())
                .child(inked(None, words, cx.paint().primary, false))
                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)));
            div().relative().child(clear).named("clear-filters")
        });
        row()
            .flex_none()
            .flex_wrap()
            .items_end()
            .gap(px(12.))
            .when(!self.links, |filters| {
                filters
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(8.))
                    .bg(cx.paint().surface_tonal)
            })
            .children(all)
            .children(clear)
    }
}

/// How wide the widest of the fields is.
const WIDE: f32 = 280.;

/// A field under what it is about.
fn labelled(label: SharedString, field: impl IntoElement, cx: &App) -> Div {
    column()
        .flex_none()
        .max_w_full()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(cx.paint().on_surface_variant)
                .says(label),
        )
        .child(field)
}
/// The values of a choice, and before them that it narrows nothing.
fn with_all<T>(choices: Vec<(T, SharedString)>, cx: &App) -> Vec<(Option<T>, SharedString)> {
    let all = std::iter::once((None, cx.text("approvals.filter.all")));
    all.chain(choices.into_iter().map(|(one, name)| (Some(one), name)))
        .collect()
}
