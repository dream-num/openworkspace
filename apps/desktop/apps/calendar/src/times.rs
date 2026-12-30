//! The part of a form that says when: days, hours, the time zone, and how it repeats.

use crate::{
    calm::{self, HIGH, LOW, Look, choice},
    form::Stand,
    model::{
        Rule, day_text, from_to, instant, next_dates, repeat_choices, repeat_text, weekday_name,
    },
    slot::Slot,
};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, EventEmitter, Focusable, Render, Role,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::time_field::{HourCycle, TimeFieldEvent, TimeFieldState};
use gpui_component::{
    Sizable,
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
    select::{SearchableVec, Select, SelectEvent, SelectState},
};
use jiff::{
    civil::{Date, Time},
    tz::{self, TimeZone},
};
use ows_ui::{
    Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    parts::{column, quiet, row, symbol},
    pick::date_field,
};

/// How a series ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ending {
    /// With the project it is made in.
    Project,
    Never,
    On,
    After,
}

/// Said when anything of it changes.
pub struct TimesChanged;

pub type Zones = SelectState<SearchableVec<SharedString>>;

pub struct Times {
    slot: Slot,
    zone: String,
    rule: Option<Rule>,
    /// A to-do has no repetition here, and an occurrence that is changed alone has none of its own.
    pub repeats: bool,
    /// Where the form stands, which says how its fields are arranged.
    pub stand: Stand,
    /// Whether it asks when the repetition ends: for a meeting that is made here.
    pub ends: bool,
    /// Until when the project goes that it is made in, with which a repetition ends unless something else is chosen.
    pub deadline: Option<Date>,
    /// It ends with the project.
    by_project: bool,
    first: Entity<DatePickerState>,
    last: Entity<DatePickerState>,
    start: Entity<TimeFieldState>,
    end: Entity<TimeFieldState>,
    zones: Entity<Zones>,
    interval: Entity<InputState>,
    count: Entity<InputState>,
    until: Entity<DatePickerState>,
    _heard: Vec<Subscription>,
}
impl EventEmitter<TimesChanged> for Times {}

/// A field for a time of the day, by the person's clock.
pub fn time_field<V>(
    time: Time,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Entity<TimeFieldState> {
    let cycle = if cx.clock().twelve_hours {
        HourCycle::H12
    } else {
        HourCycle::H23
    };
    cx.new(|cx| {
        let mut state = TimeFieldState::new(window, cx).hour_cycle(cycle);
        state.set_time(time, window, cx);
        state
    })
}
/// The names of the time zones there are.
pub fn zone_names(own: &str) -> Vec<SharedString> {
    let known = tz::db().available().map(|zone| zone.as_str().to_owned());
    let mut names: Vec<String> = known
        .filter(|name| name == "UTC" || name.contains('/'))
        .collect();
    names.sort_unstable();
    names.dedup();
    if !names.iter().any(|name| name == own) {
        names.insert(0, own.to_owned());
    }
    names.into_iter().map(Into::into).collect()
}
pub fn zone_select<V: 'static>(
    own: &str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Entity<Zones> {
    let names = zone_names(own);
    let value = SharedString::from(own.to_owned());
    cx.new(|cx| {
        let mut state =
            SelectState::new(SearchableVec::new(names), None, window, cx).searchable(true);
        state.set_selected_value(&value, window, cx);
        state
    })
}

impl Times {
    pub fn new(
        slot: Slot,
        zone: &str,
        rule: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rule = rule.and_then(Rule::parse);
        let number = |value: u32, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(value.to_string()))
        };
        let first = date_field(Some(slot.first), window, cx);
        let last = date_field(Some(slot.last), window, cx);
        let start = time_field(slot.start, window, cx);
        let end = time_field(slot.end, window, cx);
        let interval = number(rule.as_ref().map_or(1, |rule| rule.interval), window, cx);
        let count = number(
            rule.as_ref().and_then(|rule| rule.count).unwrap_or(2),
            window,
            cx,
        );
        let until = date_field(rule.as_ref().and_then(Rule::last), window, cx);
        let zones = zone_select(zone, window, cx);
        let heard = vec![
            cx.subscribe_in(&first, window, |this, _, event, window, cx| {
                let DatePickerEvent::Change(value) = event;
                if let Some(date) = value.start().map(|at| at.date())
                    && date != this.slot.first
                {
                    this.begin_on(date, window, cx);
                }
            }),
            cx.subscribe_in(&last, window, |this, _, event, window, cx| {
                let DatePickerEvent::Change(value) = event;
                if let Some(date) = value.start().map(|at| at.date())
                    && date != this.slot.last
                {
                    this.slot.last = date.max(this.slot.first);
                    this.show(window, cx);
                }
            }),
            cx.subscribe_in(&start, window, |this, _, event, window, cx| {
                let TimeFieldEvent::Change(time) = event;
                this.slot = this.slot.begun(this.slot.first, *time);
                this.show(window, cx);
            }),
            cx.subscribe_in(&end, window, |this, _, event, window, cx| {
                let TimeFieldEvent::Change(time) = event;
                this.slot.end = *time;
                this.show(window, cx);
            }),
            cx.subscribe_in(&zones, window, |this, _, event, _, cx| {
                let SelectEvent::Confirm(zone) = event;
                if let Some(zone) = zone {
                    this.zone = zone.to_string();
                    this.end_with_project();
                    cx.emit(TimesChanged);
                }
            }),
            cx.subscribe_in(&interval, window, |this, field, event, _, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(rule) = &mut this.rule
                    && let Ok(interval @ 1..) = field.read(cx).value().trim().parse()
                {
                    rule.interval = interval;
                    cx.emit(TimesChanged);
                }
            }),
            cx.subscribe_in(&count, window, |this, field, event, _, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(rule) = &mut this.rule
                    && rule.count.is_some()
                    && let Ok(count @ 1..) = field.read(cx).value().trim().parse()
                {
                    rule.count = Some(count);
                    cx.emit(TimesChanged);
                }
            }),
            cx.subscribe_in(&until, window, |this, _, event, _, cx| {
                let DatePickerEvent::Change(value) = event;
                if let Some(date) = value.start().map(|at| at.date()) {
                    this.end_on(date);
                    cx.emit(TimesChanged);
                }
            }),
        ];
        Self {
            slot,
            zone: zone.to_owned(),
            rule,
            repeats: true,
            stand: Stand::Beside,
            ends: false,
            deadline: None,
            by_project: false,
            first,
            last,
            start,
            end,
            zones,
            interval,
            count,
            until,
            _heard: heard,
        }
    }

    pub fn slot(&self) -> Slot {
        self.slot
    }
    pub fn zone(&self) -> &str {
        &self.zone
    }
    pub fn time_zone(&self, cx: &gpui::App) -> TimeZone {
        TimeZone::get(&self.zone).unwrap_or_else(|_| cx.clock().zone.clone())
    }
    pub fn rule(&self) -> Option<String> {
        self.rule.as_ref().map(Rule::write)
    }

    /// Takes a time that was chosen elsewhere, such as in the view of who is free.
    pub fn choose(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        self.slot = slot;
        self.show(window, cx);
    }
    /// The fields say what the slot is.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.end_with_project();
        for (field, date) in [(&self.first, self.slot.first), (&self.last, self.slot.last)] {
            let date = Picked::Single(Some(date));
            if field.read(cx).date() != date {
                field.update(cx, |field, cx| field.set_date(date, window, cx));
            }
        }
        for (field, time) in [(&self.start, self.slot.start), (&self.end, self.slot.end)] {
            if field.read(cx).time() != time {
                field.update(cx, |field, cx| field.set_time(time, window, cx));
            }
        }
        cx.emit(TimesChanged);
        cx.notify();
    }

    fn begin_on(&mut self, date: Date, window: &mut Window, cx: &mut Context<Self>) {
        // What repeats on the weekday it began with goes on to the new one.
        let before = repeat_choices(self.slot.first, true);
        let rule = self.rule();
        let same = before.iter().position(|(_, known)| *known == rule);
        if let Some(at) = same {
            self.rule = repeat_choices(date, true)[at]
                .1
                .as_deref()
                .and_then(Rule::parse);
        }
        self.slot = self.slot.begun(date, self.slot.start);
        self.show(window, cx);
    }

    fn end_on(&mut self, date: Date) {
        let zone = TimeZone::get(&self.zone).unwrap_or(TimeZone::UTC);
        let until = if self.slot.all_day {
            date.strftime("%Y%m%d").to_string()
        } else {
            let last = instant(date.at(23, 59, 59, 0), &zone);
            last.strftime("%Y%m%dT%H%M%SZ").to_string()
        };
        if let Some(rule) = &mut self.rule {
            (rule.count, rule.until) = (None, Some(until));
        }
    }

    fn repeat(&mut self, rule: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.rule = rule.as_deref().and_then(Rule::parse);
        self.by_project = self.deadline.is_some();
        self.end_with_project();
        self.interval
            .update(cx, |field, cx| field.set_value("1", window, cx));
        cx.emit(TimesChanged);
        cx.notify();
    }

    /// The project's last day, where that is not over when it begins.
    fn deadline(&self) -> Option<Date> {
        self.deadline.filter(|last| self.slot.first <= *last)
    }
    /// A repetition goes on until the project's last day, which counts from what it begins with now.
    fn end_with_project(&mut self) {
        match self.deadline() {
            Some(last) if self.by_project => self.end_on(last),
            None if self.by_project => self.end_by_nothing(),
            _ => {}
        }
    }
    fn end_by_nothing(&mut self) {
        if let Some(rule) = &mut self.rule {
            (rule.count, rule.until) = (None, None);
        }
    }

    fn ending(&self) -> Ending {
        match &self.rule {
            Some(_) if self.by_project && self.deadline().is_some() => Ending::Project,
            Some(rule) if rule.count.is_some() => Ending::After,
            Some(rule) if rule.until.is_some() => Ending::On,
            _ => Ending::Never,
        }
    }
    fn end_by(&mut self, ending: Ending, window: &mut Window, cx: &mut Context<Self>) {
        self.by_project = ending == Ending::Project;
        match ending {
            Ending::Project => self.end_with_project(),
            Ending::Never => self.end_by_nothing(),
            Ending::After => {
                let count = self.count.read(cx).value().trim().parse().unwrap_or(2);
                if let Some(rule) = &mut self.rule {
                    (rule.count, rule.until) = (Some(count), None);
                }
            }
            Ending::On => {
                let date = crate::layout::step(crate::layout::View::Month, self.slot.first, 3);
                self.end_on(date);
                self.until.update(cx, |field, cx| {
                    field.set_date(Picked::Single(Some(date)), window, cx);
                });
            }
        }
        cx.emit(TimesChanged);
        cx.notify();
    }

    /// Its days and hours in one line, and the zone and the repetition under them.
    pub fn say(&self, cx: &gpui::App) -> (SharedString, SharedString) {
        let clock = cx.clock();
        let slot = self.slot;
        let days = if slot.first == slot.last {
            day_text(slot.first, true, clock)
        } else {
            clock.dates(slot.first, slot.last)
        };
        let hours = if slot.all_day {
            cx.text("calendar.allDay").to_string()
        } else {
            from_to(slot.start, slot.end, clock)
        };
        // Dates and hours have their spaces already: a text of the catalog would put more between them in Chinese.
        let join = |one: &str, other: &str| SharedString::from(format!("{one} \u{b7} {other}"));
        let under = if self.repeats {
            let repeats = match self.rule() {
                Some(rule) => repeat_text(&rule, slot.first, cx),
                None => cx.text("calendar.repeat.none"),
            };
            join(&self.zone, &repeats)
        } else {
            self.zone.clone().into()
        };
        (join(&days, &hours), under)
    }

    /// The rule without how often of it and until when, as the menu offers it.
    fn base(&self) -> Option<String> {
        let rule = self.rule.clone()?;
        let rule = Rule {
            interval: 1,
            count: None,
            until: None,
            ..rule
        };
        Some(rule.write())
    }
    fn draw_repeat(&self, cx: &mut Context<Self>) -> AnyElement {
        let day = weekday_name(self.slot.first, cx.clock());
        let known = repeat_choices(self.slot.first, !self.slot.all_day);
        let now = self.base();
        let mut options: Vec<_> = known
            .iter()
            .map(|(id, rule)| {
                let text = cx.text_with(
                    &format!("calendar.repeat.{id}"),
                    &[("day", day.as_str().into())],
                );
                (rule.clone(), text)
            })
            .collect();
        if let Some(rule) = &now
            && !known.iter().any(|(_, known)| *known == now)
        {
            options.push((now.clone(), repeat_text(rule, self.slot.first, cx)));
        }
        let this = cx.entity();
        calm::choice_as(
            self.look(),
            "repeat",
            cx.text("calendar.repeat"),
            options,
            &now,
            true,
            move |rule, window, cx| this.update(cx, |this, cx| this.repeat(rule, window, cx)),
            cx,
        )
    }

    /// Every how many days, weeks or months.
    fn draw_interval(&self, rule: &Rule, window: &Window, cx: &Context<Self>) -> Div {
        let count = i64::from(rule.interval);
        let given = [
            ("unit", rule.every.as_str().into()),
            ("count", count.into()),
        ];
        let field = calm::text("interval", &self.interval, Look::Filled, window, cx);
        row()
            .gap(px(8.))
            .says(cx.text("calendar.repeatInterval"))
            .child(field.w(px(72.)))
            .says(cx.text_with("calendar.repeatUnit", &given))
    }

    /// Until when, or how many times.
    fn draw_ending(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let endings = [
            (Ending::On, "calendar.project.byDate"),
            (Ending::After, "calendar.project.byCount"),
            (Ending::Never, "calendar.project.noEnd"),
        ];
        let by_project = self.deadline().map(|last| {
            let given = [("date", last.to_string().into())];
            let text = cx.text_with("calendar.project.byDeadline", &given);
            (Ending::Project, text)
        });
        let endings = endings.map(|(ending, id)| (ending, cx.text(id)));
        let endings: Vec<_> = by_project.into_iter().chain(endings).collect();
        let (this, ending) = (cx.entity(), self.ending());
        let label = cx.text("calendar.project.end");
        let until = (ending == Ending::On).then(|| {
            let label = cx.text("calendar.project.byDate");
            calm::date("until", &self.until, label, window, cx)
        });
        let count = (ending == Ending::After)
            .then(|| calm::text("count", &self.count, Look::Filled, window, cx).w(px(72.)));
        row()
            .gap(px(8.))
            .child(choice(
                "ending",
                label,
                endings,
                &ending,
                true,
                move |ending, window, cx| {
                    this.update(cx, |this, cx| this.end_by(ending, window, cx));
                },
                cx,
            ))
            .children(until)
            .children(count)
    }
    /// The first days it comes to.
    fn preview(&self, cx: &Context<Self>) -> Option<SharedString> {
        let clock = cx.clock();
        let dates = next_dates(self.rule.as_ref()?, self.slot.first, 3);
        let dates: Vec<_> = dates.into_iter().map(|day| clock.date_of(day)).collect();
        let dates = Some(dates.join(" \u{b7} ")).filter(|dates| !dates.is_empty())?;
        let given = [("dates", dates.as_str().into())];
        Some(cx.text_with("calendar.project.preview", &given))
    }

    /// The start and the end, one under the other.
    fn draw_ends(&self, window: &Window, cx: &Context<Self>) -> Div {
        let paint = cx.paint();
        let timed = !self.slot.all_day;
        // Both days begin where the longer of the two words ends.
        let words = ["calendar.lanes.start", "calendar.lanes.end"];
        let wide = words.map(|id| calm::wide(&cx.text(id), window) * (13. / 14.));
        let wide = wide[0].max(wide[1]).ceil() + px(2.);
        let line = |id: &str, date: Div, time: Option<Div>| {
            let label = div()
                .w(wide)
                .flex_none()
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .says(cx.text(id));
            row()
                .gap(px(10.))
                .child(row().gap(px(8.)).child(label).child(date))
                .children(time)
        };
        let date = |name: &'static str, id: &str, state: &Entity<DatePickerState>| {
            calm::date(name, state, cx.text(id), window, cx)
        };
        let time = |name: &'static str, state: &Entity<TimeFieldState>| {
            timed.then(|| calm::time(name, state, window, cx))
        };
        let wrong = self.slot.range().is_none().then(|| {
            div()
                .relative()
                .text_size(px(12.))
                .text_color(paint.error)
                .says(cx.text("calendar.endsBefore"))
                .named("ends-before")
        });
        column()
            .gap(px(8.))
            .child(line(
                "calendar.lanes.start",
                date("first", "calendar.startDate", &self.first),
                time("start", &self.start),
            ))
            .child(line(
                "calendar.lanes.end",
                date("last", "calendar.endDate", &self.last),
                time("end", &self.end),
            ))
            .children(wrong)
    }
    fn draw_whole(&self, cx: &mut Context<Self>) -> Div {
        let whole = Checkbox::new("all-day")
            .checked(self.slot.all_day)
            .label(cx.text("calendar.allDay"))
            .on_change(cx.listener(|this, on: &bool, window, cx| {
                this.slot.all_day = *on;
                let too_often = |rule: &Rule| matches!(rule.every.as_str(), "MINUTELY" | "HOURLY");
                if *on && this.rule.as_ref().is_some_and(too_often) {
                    this.rule = None;
                }
                if !*on && this.slot.range().is_none() {
                    this.slot = Slot::of(this.slot.first, (9 * 60, 10 * 60));
                }
                this.show(window, cx);
            }));
        let whole = div().relative().child(whole).named("all-day");
        row().h(px(HIGH)).child(whole)
    }
    /// Its choices have a line around them on the small card, and are filled where there is more room.
    fn look(&self) -> Look {
        if self.stand == Stand::Beside {
            Look::Lined
        } else {
            Look::Filled
        }
    }
    fn draw_zone(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        if self.slot.all_day {
            return None;
        }
        let paint = cx.paint();
        // The triangle stands beside the name of the zone, whatever that is.
        let zone = SharedString::from(self.zone.clone());
        let writes = self.zones.focus_handle(cx).contains_focused(window, cx);
        // With a line around it nothing stands behind the triangle.
        let lined = self.look() == Look::Lined;
        let behind = if lined { 6. } else { calm::BEHIND };
        let field = calm::place("zone", writes, self.look(), cx)
            .w(calm::wide(&zone, window) + px(44. + behind))
            .when(lined, |field| field.ps(px(6.)))
            .child(
                row().w_full().child(
                    Select::new(&self.zones)
                        .small()
                        .appearance(false)
                        .pe(px(behind))
                        .icon(
                            symbol("arrow_drop_down")
                                .min_size(px(16.))
                                .text_color(paint.on_surface_variant),
                        )
                        .menu_width(px(280.))
                        .text_size(px(14.))
                        .accessibility_label(cx.text("calendar.timeZone")),
                ),
            )
            .named("time-zone");
        Some(div().flex_none().child(field))
    }
}

/// A day of the week that is on or off.
pub fn day_chip(
    name: impl Into<SharedString>,
    text: String,
    label: String,
    on: bool,
    cx: &gpui::App,
) -> gpui::Stateful<Div> {
    let paint = cx.paint();
    let name = name.into();
    row()
        .id(name.clone())
        .role(Role::CheckBox)
        .aria_label(SharedString::from(label))
        .tab_index(0)
        .relative()
        .justify_center()
        .h(px(28.))
        .min_w(px(28.))
        .px(px(4.))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(12.))
        .border_1()
        .map(|chip| {
            if on {
                chip.bg(paint.primary)
                    .border_color(paint.primary)
                    .text_color(paint.on_primary)
            } else {
                chip.border_color(paint.outline_variant)
                    .hover(|chip| chip.bg(paint.state_hover))
            }
        })
        .says(text)
        .named(format!("day-chip {name}"))
}

/// Where the words of a card's lines begin, beside the icons.
pub const WORDS: f32 = 36.;
/// The same in a form that has more room.
pub const FAR: f32 = 40.;

/// A part of a card with the icon that says what it is.
pub fn line(icon: &str, body: impl IntoElement, cx: &gpui::App) -> Div {
    line_of(LOW, WORDS, icon, body, cx)
}
/// The same beside fields that are `high`, whose words begin `at`.
pub fn line_of(high: f32, at: f32, icon: &str, body: impl IntoElement, cx: &gpui::App) -> Div {
    row()
        .items_start()
        .gap(px(at - 20.))
        .child(
            row().h(px(high)).flex_none().child(
                symbol(icon)
                    .size(px(20.))
                    .text_color(cx.paint().on_surface_variant),
            ),
        )
        .child(div().flex_1().min_w_0().child(body))
}

/// A part of the form where that has more room.
fn far(icon: &str, body: impl IntoElement, cx: &gpui::App) -> Div {
    line_of(HIGH, FAR, icon, body, cx)
}

impl Render for Times {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ends = self.draw_ends(window, cx);
        let whole = self.draw_whole(cx);
        let zone = self.draw_zone(window, cx);
        let repeat = self.repeats.then(|| self.draw_repeat(cx));
        let around = || row().flex_wrap().gap(px(8.));
        if self.stand == Stand::Beside {
            let more = around().gap(px(10.));
            let more = more.child(whole).children(zone).children(repeat);
            return column().gap(px(8.)).child(ends).child(more);
        }
        let rule = self.rule.clone().filter(|_| self.repeats);
        let interval = rule.as_ref();
        let interval = interval.map(|rule| self.draw_interval(rule, window, cx));
        let ending = rule.filter(|_| self.ends);
        let preview = ending.is_some().then(|| self.preview(cx)).flatten();
        let ending = ending.map(|_| self.draw_ending(window, cx));
        let repeat = around()
            .child(whole)
            .children(repeat)
            .children(interval)
            .children(ending)
            .children(preview.map(|dates| {
                let dates = quiet(dates, cx).relative().w_full();
                dates.named("upcoming")
            }));
        if self.stand == Stand::Page {
            let when = around().items_start().gap_x(px(48.));
            return column()
                .gap(px(10.))
                .child(when.child(ends).children(zone))
                .child(repeat);
        }
        row()
            .flex_wrap()
            .items_start()
            .gap_x(px(12.))
            .gap_y(px(8.))
            .child(far("schedule", ends, cx).w(px(376.)))
            .children(zone.map(|zone| far("language", zone, cx).flex_none()))
            .child(far("repeat", repeat, cx).max_w_full())
    }
}
impl Focusable for Times {
    fn focus_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
        self.first.focus_handle(cx)
    }
}
