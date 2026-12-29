//! The calendar of a project inside the project (`InlineSchedule` of the page): its days without what else the app has
//! around them, or one form or one event alone, in a dialog over the project.

use crate::{
    Calendar,
    details::Details,
    form::{Kind, Meet, Plan},
    layout::{View, add_days},
    links::is_of,
    model::Shown,
};
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Entity, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use jiff::civil::Date;
use ows_api::calendar::{
    CalendarList, CalendarListInput, EventList, EventListInput, calendar_list::Calendar as Shared,
    event_list::Occurrence,
};
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, When, Words,
    checkbox::Checkbox,
    open,
    parts::{
        Worded, column, icon_button, pointed, quiet, row, small_button, symbol, toast_note,
        toast_problem, waiting,
    },
    surface::{Happened, Surface, Want},
    tip::Tip,
};
use std::collections::{BTreeSet, HashSet};

/// A window this narrow shows a day where a wider one has room for a week.
const NARROW: f32 = 600.;

pub(crate) struct Within {
    pub surface: Entity<Surface>,
    /// The person's own events stand among those of the project.
    pub overlay: bool,
    /// The day the project asked for last.
    day: Date,
    _heard: Subscription,
}

pub fn draw(surface: Entity<Surface>, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| {
        let heard = cx.observe_in(&surface, window, |this: &mut Calendar, _, window, cx| {
            this.follow_project(window, cx);
        });
        let day = surface.read(cx).day;
        let within = Within {
            surface,
            overlay: false,
            day,
            _heard: heard,
        };
        let mut this = Calendar::with(Some(within), window, cx);
        if this.is_alone(cx) {
            this.show_alone(window, cx);
        }
        this
    })
    .into()
}

impl Calendar {
    /// Where it stands in a project: how that sees it.
    pub(crate) fn project<'a>(&self, cx: &'a App) -> Option<&'a Surface> {
        self.within.as_ref().map(|within| within.surface.read(cx))
    }
    /// Only a form or an event of it is wanted, over something else.
    pub(crate) fn is_alone(&self, cx: &App) -> bool {
        self.project(cx).is_some_and(|one| one.want != Want::Days)
    }
    /// What it begins with in a project.
    pub(crate) fn begin_within(&mut self, window: &Window, cx: &App) {
        let Some(surface) = self.project(cx) else {
            return;
        };
        let narrow = window.viewport_size().width <= px(NARROW);
        let alone = surface.want != Want::Days;
        self.view = if narrow || alone {
            View::Day
        } else {
            View::Week
        };
        self.date = surface.day;
        self.small = surface.day.first_of_month();
        self.take_project(cx);
    }
    fn take_project(&mut self, cx: &App) {
        let Some(surface) = self.project(cx) else {
            return;
        };
        let all = |ids: &BTreeSet<String>| ids.iter().cloned().collect::<HashSet<_>>();
        self.only = Some(surface.calendar.clone());
        self.linked = crate::project::Linked {
            tasks: all(&surface.items),
            events: all(&surface.events),
            calendars: all(&surface.calendars),
        };
    }
    /// The project says something else now.
    fn follow_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_project(cx);
        self.arrange(cx);
        let day = self.project(cx).map(|one| one.day);
        if let (Some(within), Some(day)) = (&mut self.within, day)
            && within.day != day
        {
            within.day = day;
            self.turn(self.view, day, window, cx);
        }
        self.follow_featured(cx);
        cx.notify();
    }

    /// The project's calendar, one it is linked with, or one of its events.
    pub(crate) fn is_of_project(&self, it: &Occurrence) -> bool {
        self.only.as_ref() == Some(&it.calendar)
            || self.linked.events.contains(&it.event)
            || self.linked.calendars.contains(&it.calendar)
    }
    /// Whether it is among the days in a project.
    pub(crate) fn is_within(&self, it: &Occurrence, surface: &Surface) -> bool {
        let matching = surface.matching.as_ref();
        let overlay = self.within.as_ref().is_some_and(|one| one.overlay);
        let own = || {
            let own = self.calendar(&it.calendar);
            overlay && own.is_some_and(|one| one.primary)
        };
        self.is_of_project(it) && matching.is_none_or(|(_, events)| events.contains(&it.event))
            || own()
    }
    /// In a project that alone is changed which is the project's.
    pub(crate) fn may_change(&self, it: &Occurrence, cx: &App) -> bool {
        let project = self.project(cx);
        it.can_edit && project.is_none_or(|one| one.writable && self.is_of_project(it))
    }
    /// The calendars something new can be put into.
    pub(crate) fn destinations(&self, cx: &App) -> Vec<Shared> {
        let all = self.calendars.ready().cloned().unwrap_or_default();
        let Some(project) = self.project(cx) else {
            return all;
        };
        let into = |one: &Shared| project.writable && one.id == project.calendar;
        all.into_iter().filter(into).collect()
    }

    /// Tells the project what happened.
    pub(crate) fn tell(&self, happened: Happened, cx: &mut Context<Self>) {
        if let Some(within) = &self.within {
            within.surface.update(cx, |_, cx| cx.emit(happened));
        }
    }
    /// Another day is looked at, which the project remembers.
    pub(crate) fn turned(&mut self, day: Date, cx: &mut Context<Self>) {
        if let Some(within) = &mut self.within {
            within.day = day;
        }
        self.tell(Happened::Turned(day), cx);
    }
    /// What alone was wanted is closed.
    pub(crate) fn over(&self, cx: &mut Context<Self>) {
        if self.is_alone(cx) {
            self.tell(Happened::Closed, cx);
        }
    }
    /// Something of it was saved: an event that is new, and the day it is on.
    pub(crate) fn changed(
        &mut self,
        made: Option<(String, Date)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.within.is_some() {
            let (id, day) = made.unzip();
            if let Some(day) = day.filter(|_| !self.is_alone(cx)) {
                self.turn(self.view, day, window, cx);
            }
            self.tell(Happened::Changed(id), cx);
        }
    }

    /// Reads what the form or the event needs, and opens it.
    fn show_alone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(want) = self.project(cx).map(|one| one.want.clone()) else {
            return;
        };
        let zone = Self::zone(cx);
        let edge = |by: i32| {
            let day = add_days(self.date, by);
            crate::model::iso(crate::model::instant(day.at(0, 0, 0, 0), &zone))
        };
        let events = matches!(want, Want::Event { .. }).then(|| EventListInput {
            from: Some(edge(0)),
            to: Some(edge(1)),
            time_zone: Some(Self::zone_name(cx)),
            ..Default::default()
        });
        cx.work_in(
            window,
            move |api| -> Result<_, CallError> {
                let calendars = api.call::<CalendarList>(&CalendarListInput {})?;
                let events = events.map(|input| api.call::<EventList>(&input));
                let events = events.transpose()?.and_then(|found| found.occurrences);
                Ok((calendars, events.unwrap_or_default()))
            },
            move |this, answer, window, cx| {
                let (calendars, events) = match answer {
                    Ok(answer) => answer,
                    Err(error) => {
                        toast_problem(&error, window, cx);
                        return this.over(cx);
                    }
                };
                this.calendars = Loaded::Ready(calendars);
                this.arrange(cx);
                let is_open = match want {
                    Want::Days => true,
                    Want::New { title, meets } => {
                        let meet = if meets { Meet::Wanted } else { Meet::Unsaid };
                        let plan = Plan {
                            title,
                            meet,
                            ..Default::default()
                        };
                        this.create_with(Kind::Event, plan, window, cx);
                        this.dialog.is_some()
                    }
                    Want::Event { id, occurrence } => {
                        let mut events = events.into_iter().filter(|one| one.event == id);
                        let found = events.find(|one| is_of(one, occurrence.as_deref()));
                        let found = found.filter(|one| this.is_of_project(one));
                        let found = found.and_then(Shown::of);
                        let there = found.is_some();
                        if let Some(found) = found {
                            let details = this.details_of(found, window, cx);
                            this.show_details(details, window, cx);
                        }
                        there
                    }
                };
                if !is_open {
                    let text = cx.text("calendar.anchor.unavailable");
                    toast_note(text, window, cx);
                    this.over(cx);
                }
            },
        );
    }

    /// Whether the event has a row of its own on the project's timeline, where the person says which have.
    pub(crate) fn featured(&self, event: &str, cx: &App) -> Option<bool> {
        let project = self.project(cx)?;
        let may = project.writable && project.events.contains(event);
        may.then(|| project.featured.contains(event))
    }

    /// The bar over the days.
    pub(crate) fn draw_top(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let view = self.view.name();
        let ready = self.calendars.ready().is_some();
        let views_only = (ready && !self.may_create(cx)).then(|| {
            let text = quiet(cx.text("calendar.viewOnly"), cx);
            text.relative().flex_none().named("view-only")
        });
        let overlay = self.within.as_ref().is_some_and(|one| one.overlay);
        let own = Checkbox::new("own-calendar")
            .label(cx.text("calendar.project.personal"))
            .checked(overlay)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                if let Some(within) = &mut this.within {
                    within.overlay = *on;
                }
                this.arrange(cx);
                cx.notify();
            }));
        let own = div()
            .id("own-calendar-hint")
            .flex_none()
            .tip(cx.text("calendar.project.personalHint"))
            .child(pointed(own, "own-calendar"));
        let there = Route::of(["calendar", self.view.name(), &self.date.to_string()]);
        let there = there.with("projectCalendar", self.only.as_deref().unwrap_or_default());
        let whole = small_button("whole-calendar")
            .ghost()
            .text_color(paint.primary)
            .tooltip(cx.text("calendar.project.openTab"))
            .worded(cx.text("calendar.project.open"))
            .child(symbol("open_in_new").size(px(16.)))
            .on_click(move |_, window, cx| open(there.clone(), window, cx));
        let step =
            |name: &'static str, icon: &'static str, id: &str, by: i32, cx: &mut Context<Self>| {
                icon_button(name, icon, cx.text(&format!("calendar.{id}.{view}")))
                    .on_click(cx.listener(move |this, _, window, cx| this.step(by, window, cx)))
                    .named(name)
            };
        row()
            .flex_none()
            .flex_wrap()
            .gap(px(6.))
            .px(px(12.))
            .py(px(10.))
            .child(
                small_button("today")
                    .worded(cx.text("calendar.today"))
                    .on_click(cx.listener(|this, _, window, cx| this.today(window, cx)))
                    .named("today"),
            )
            .child(step("before", "chevron_left", "previous", -1, cx))
            .child(step("after", "chevron_right", "next", 1, cx))
            .child(
                div()
                    .relative()
                    .flex_grow_1()
                    .flex_shrink_0()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .says(self.period(cx))
                    .named("title"),
            )
            .children(views_only)
            .child(own)
            .child(self.draw_view_menu(cx))
            .child(whole.named("whole-calendar"))
            .into_any_element()
    }
    /// The months the days are of, as the page says them over its calendar.
    fn period(&self, cx: &App) -> SharedString {
        let clock = cx.clock();
        let days = &self.drawn.days;
        let (first, last) = (days[0], days[days.len() - 1]);
        let months = |day: Date| (day.year(), day.month());
        match self.view {
            View::Day => clock.dated_in_full(self.date),
            View::Month => clock.month_of(self.date, true),
            View::Year => self.date.year().to_string(),
            _ if months(first) == months(last) => clock.month_of(first, true),
            _ => clock.months(first, last),
        }
        .into()
    }

    /// Its days in the project, or what keeps them away.
    pub(crate) fn draw_within(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(full) = &self.full {
            return div()
                .size_full()
                .child(full.view.clone())
                .into_any_element();
        }
        let gone = self.calendars.ready().is_some() && self.scope().is_none();
        let trouble = self.trouble.clone();
        let trouble = trouble.or_else(|| gone.then(|| cx.text("calendar.anchor.unavailable")));
        if let Some(trouble) = trouble {
            return div()
                .relative()
                .mx(px(16.))
                .my(px(8.))
                .text_color(cx.paint().error)
                .says(trouble)
                .named("trouble")
                .into_any_element();
        }
        let body = if matches!(self.calendars, Loaded::Waiting) {
            waiting(cx).into_any_element()
        } else {
            self.draw_view(cx)
        };
        column()
            .size_full()
            .child(self.draw_top(cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(Self::draw_drag(cx))
            .children(self.draw_float(window, cx))
            .into_any_element()
    }
    /// Reads the details again that say whether they are featured.
    pub(crate) fn follow_featured(&mut self, cx: &mut Context<Self>) {
        let Some(details) = self.opened() else { return };
        let featured = self.featured(&details.read(cx).shown.it.event, cx);
        details.update(cx, |details: &mut Details, cx| {
            details.featured = featured;
            cx.notify();
        });
    }
}
