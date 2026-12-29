//! The parts of an event's form, which are the same in the card as in the dialog and in the page.

use crate::{
    calm::{self, Ground, HIGH, Look, choice},
    form::{Form, Kind, Meet, Said, Stand, USUAL_MEETING},
    model::color,
    times::{FAR, WORDS, line_of},
};
use gpui::{AnyElement, Context, Div, Entity, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    Selectable, Sizable,
    button::{Button, ButtonVariants},
    input::InputState,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{
        Waits, Worded, button, column, held, quiet, row, small_button, symbol, tiny_icon_button,
    },
    radio::{Radio, RadioGroup},
};

/// The reminders that are offered, in minutes before.
const LEADS: [i64; 8] = [0, 5, 10, 15, 30, 60, 1440, 10_080];

/// How a reminder is chosen: off, a usual one, or one that is written.
#[derive(Clone, PartialEq)]
pub enum Lead {
    Off,
    Usual(i64),
    Own,
}
pub fn lead_text(minutes: i64, cx: &gpui::App) -> SharedString {
    let given = [("minutes", minutes.to_string().into())];
    cx.text_with("calendar.reminder.lead", &given)
}
/// The choice of a reminder, and the field for one that is written. In a form their names stand over them, on the card
/// before them.
pub fn reminder(
    over: bool,
    now: Option<i64>,
    own: bool,
    field: &Entity<InputState>,
    choose: impl Fn(Lead, &mut Window, &mut gpui::App) + Clone + 'static,
    window: &Window,
    cx: &gpui::App,
) -> Div {
    let mut options = vec![(Lead::Off, cx.text("calendar.reminder.off"))];
    options.extend(LEADS.map(|lead| (Lead::Usual(lead), lead_text(lead, cx))));
    options.push((Lead::Own, cx.text("calendar.reminder.custom")));
    let chosen = match now {
        _ if own => Lead::Own,
        None => Lead::Off,
        Some(lead) if LEADS.contains(&lead) => Lead::Usual(lead),
        Some(_) => Lead::Own,
    };
    let named = |name: SharedString, field: AnyElement| {
        if over {
            let name = div().text_color(cx.paint().on_surface_variant).says(name);
            column()
                .items_to_start()
                .child(name.pb(px(6.)))
                .child(field)
        } else {
            row().gap(px(4.)).says(name).child(field)
        }
    };
    let written = (chosen == Lead::Own).then(|| {
        let field = calm::text("reminder-minutes", field, Look::Filled, window, cx);
        let field = field.w(px(72.)).into_any_element();
        named(cx.text("calendar.reminder.minutes"), field)
    });
    let name = cx.text("calendar.myReminder");
    let chooser = choice("reminder", name.clone(), options, &chosen, true, choose, cx);
    row()
        .flex_wrap()
        .gap(px(8.))
        .child(named(name, chooser.into_any_element()))
        .children(written)
}

impl Form {
    /// Fields lie bare on the card, and are filled where there is more room.
    pub(crate) fn look(&self) -> Look {
        if self.stand == Stand::Beside {
            Look::Bare
        } else {
            Look::Filled
        }
    }
    /// A line of the form. Its icon stands in the middle of the line on the card, and beside the first field elsewhere.
    pub(crate) fn line(&self, icon: &str, body: impl IntoElement, cx: &gpui::App) -> Div {
        if self.stand == Stand::Beside {
            line_of(20., WORDS, icon, body, cx).items_center()
        } else {
            line_of(HIGH, FAR, icon, body, cx)
        }
    }

    pub(crate) fn draw_title(&self, window: &Window, cx: &Context<Self>) -> Div {
        calm::headline("event-title", &self.title, window, cx)
    }

    /// What it is: an event, a to-do, and what keeps the time free.
    pub(crate) fn draw_kinds(&self, cx: &mut Context<Self>) -> Div {
        let beside = self.stand == Stand::Beside;
        let out = (Kind::OutOfOffice, "out", "calendar.eventKind.outOfOffice");
        let focus = (Kind::FocusTime, "focus", "calendar.eventKind.focusTime");
        let kinds = if beside {
            let mut kinds = vec![(Kind::Event, "event", "calendar.createEvent")];
            if !self.lists.is_empty() {
                kinds.push((Kind::Task, "task", "calendar.createTask"));
            }
            if self.project.is_none() {
                kinds.extend([out, focus]);
            }
            kinds
        } else {
            let event = (Kind::Event, "event", "calendar.eventKind.default");
            vec![event, focus, out]
        };
        let ink = cx.paint().on_surface_variant;
        // The card has six of them, and gives them less room.
        let chip = |name: &'static str, text: &str, on: bool| {
            let chip = if beside {
                button(name).px(px(8.)).label(cx.text(text))
            } else {
                small_button(name)
                    .h(px(HIGH))
                    .px(px(10.))
                    .worded(cx.text(text))
            };
            held(chip.ghost().text_color(ink), on, cx).rounded(px(8.))
        };
        let mut chips: Vec<_> = kinds
            .into_iter()
            .map(|(kind, name, text)| {
                chip(name, text, self.kind == kind)
                    .on_click(cx.listener(move |this, _, _, cx| this.turn_kind(kind, cx)))
                    .named(format!("kind {name}"))
            })
            .collect();
        if beside {
            let others = [
                (
                    "place",
                    "calendar.workloc.title",
                    (|| Said::WorkLocation) as fn() -> Said,
                ),
                ("schedule", "calendar.schedule.new", || Said::Schedule),
            ];
            // A project has no booking pages.
            let others = others
                .into_iter()
                .take(if self.project.is_some() { 1 } else { 2 });
            chips.extend(others.map(|(name, text, said)| {
                chip(name, text, false)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(said())))
                    .named(format!("kind {name}"))
            }));
        }
        row()
            .flex_wrap()
            .gap_y(px(6.))
            .gap_x(px(if beside { 0. } else { 6. }))
            .children(chips)
    }

    /// Whether meetings are declined meanwhile, and what their organizers are told.
    pub(crate) fn draw_decline(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        self.kind.guards().then(|| {
            let check = Checkbox::new("decline")
                .checked(self.decline)
                .label(cx.text("calendar.eventKind.autoDecline"))
                .on_change(cx.listener(|this, on: &bool, _, cx| {
                    this.decline = *on;
                    cx.notify();
                }));
            let note = self.decline && self.stand != Stand::Beside;
            let note = note
                .then(|| calm::text("decline-note", &self.decline_note, Look::Filled, window, cx));
            let check = div().relative().child(check).named("decline");
            column()
                .gap(px(4.))
                .child(row().h(px(32.)).child(check))
                .children(note)
        })
    }

    /// Which of two starts is meant, where the clocks repeat or skip the one that is written.
    fn draw_clocks(&self, cx: &mut Context<Self>) -> Option<Div> {
        let clocks = self.clocks.as_ref()?;
        let options = clocks.options.clone();
        let at = options.iter().position(|one| *one == clocks.chosen);
        let radios = options.iter().map(|option| {
            Radio::new(SharedString::from(option.clone()))
                .label(cx.text(&format!("calendar.dst.{option}")))
        });
        let body = column()
            .relative()
            .gap(px(6.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(cx.paint().warning_container)
            .text_color(cx.paint().on_warning_container)
            .says(cx.text("calendar.dstChoice"))
            .child(
                RadioGroup::vertical("clocks")
                    .children(radios)
                    .selected_index(at)
                    .on_click(cx.listener(move |this, at: &usize, _, cx| {
                        if let Some(clocks) = &mut this.clocks {
                            clocks.chosen = clocks.options[*at].clone();
                        }
                        cx.notify();
                    })),
            );
        Some(body.named("clocks"))
    }
    /// A meeting that lasts longer than the server lets a call.
    fn draw_limit(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.over_limit(cx).then(|| {
            let usual = i64::from(USUAL_MEETING.min(self.longest));
            let say = |id: &str, count: i64| cx.text_with(id, &[("count", count.into())]);
            column()
                .relative()
                .gap(px(4.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(cx.paint().error_container)
                .text_color(cx.paint().on_error_container)
                .child(say("calendar.lanes.limit", i64::from(self.longest)))
                .child(
                    row().child(
                        Button::new("shorten")
                            .link()
                            .small()
                            .label(say("calendar.lanes.reset", usual))
                            .on_click(cx.listener(|this, _, window, cx| this.shorten(window, cx)))
                            .named("shorten"),
                    ),
                )
                .named("limit")
        })
    }

    /// The card says in words when it is, and has the fields under them once they are asked for.
    fn draw_when(&self, cx: &mut Context<Self>) -> Div {
        let (days, under) = self.times.read(cx).say(cx);
        let turned = if self.times_open { 0.5 } else { 0. };
        let sign = symbol("keyboard_arrow_down").rotate(gpui::percentage(turned));
        let said = row()
            .id("times")
            .role(gpui::Role::Button)
            .aria_label(format!("{days}, {under}"))
            .aria_expanded(self.times_open)
            .tab_index(0)
            .relative()
            .cursor_pointer()
            .items_start()
            .gap(px(8.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .hover(|line| line.bg(cx.paint().state_hover))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(days)
                    .child(quiet(under, cx).line_height(px(20.))),
            )
            .child(sign.size(px(16.)).mt(px(4.)).flex_none())
            .on_click(cx.listener(|this, _, _, cx| {
                this.times_open = !this.times_open;
                cx.notify();
            }))
            .named("times");
        let fields = self
            .times_open
            .then(|| div().ps(px(8.)).pt(px(8.)).child(self.times.clone()));
        self.line("schedule", column().child(said).children(fields), cx)
    }
    pub(crate) fn draw_times(&self, cx: &mut Context<Self>) -> Div {
        let ends = self.project.is_some() || !self.members.is_empty() || self.has_meeting(cx);
        let ends = ends && self.event.is_none();
        self.times.update(cx, |times, _| {
            (times.stand, times.ends) = (self.stand, ends)
        });
        let body = if self.stand == Stand::Beside {
            self.draw_when(cx).into_any_element()
        } else {
            self.times.clone().into_any_element()
        };
        column()
            .gap(px(10.))
            .child(body)
            .children(self.draw_clocks(cx))
            .children(self.draw_limit(cx))
    }

    /// The field that finds guests.
    pub(crate) fn draw_finder(&self, window: &Window, cx: &Context<Self>) -> Div {
        let paint = cx.paint();
        let bare = self.stand == Stand::Beside;
        let ground = if bare {
            paint.surface_tonal
        } else {
            paint.surface
        };
        let on = Ground {
            ground,
            rest: if bare {
                gpui::transparent_black()
            } else {
                paint.surface_container
            },
            line: gpui::transparent_black(),
            ink: paint.on_surface_variant,
            hover: if bare {
                paint.state_hover
            } else {
                paint.surface_container
            },
        };
        let says = cx.text("calendar.addGuests");
        calm::people(&self.finder, says, None, on, HIGH, window, cx).named("guests")
    }
    /// Guests in the card, with the way to a time that suits them.
    pub(crate) fn draw_guests(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let some = !self.guests.is_empty();
        let free = some.then(|| self.lanes.update(cx, |lanes, cx| lanes.summary(cx)));
        let find = calm::act("find-time", cx.text("calendar.findTime"), cx)
            .px(px(15.))
            .selected(self.finding)
            .on_click(cx.listener(|this, _, window, cx| {
                this.find_time(!this.finding, window, cx);
            }))
            .named("find-time");
        let body = column()
            .gap(px(6.))
            .child(self.draw_finder(window, cx))
            .children(self.draw_members(cx))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(find)
                    .children(free.flatten()),
            )
            .children(self.draw_invited(cx));
        self.line("group", body, cx)
    }

    pub(crate) fn draw_meet(&self, cx: &mut Context<Self>) -> Option<Div> {
        let attached = matches!(self.meet, Meet::Attached(_));
        if !attached && !self.services.meet {
            return None;
        }
        let body = if self.has_meeting(cx) {
            let text = if attached {
                "calendar.meet.conferencing"
            } else {
                "calendar.meet.pending"
            };
            let code = self.code.clone().filter(|_| attached);
            let without = tiny_icon_button("no-meet", "close", cx.text("calendar.meet.remove"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.meet = Meet::None;
                    cx.notify();
                }))
                .named("no-meet");
            row()
                .gap(px(8.))
                .min_h(px(HIGH))
                .py(px(4.))
                .ps(px(12.))
                .pe(px(4.))
                .rounded(px(8.))
                .bg(cx.paint().surface_container)
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .says(cx.text(text))
                        .children(code.map(|code| quiet(code, cx))),
                )
                .child(without)
        } else {
            let label = cx.text("calendar.meet.add");
            let add = if self.stand == Stand::Beside {
                calm::act("add-meet", label, cx).px(px(15.))
            } else {
                button("add-meet").label(label)
            };
            row().child(
                add.on_click(cx.listener(|this, _, window, cx| this.add_meeting(window, cx)))
                    .named("add-meet"),
            )
        };
        Some(self.line("videocam", body, cx))
    }

    pub(crate) fn draw_location(&self, window: &Window, cx: &Context<Self>) -> Div {
        let field = calm::text("location", &self.location, self.look(), window, cx);
        self.line("corporate_fare", field, cx)
    }
    pub(crate) fn draw_words(&self, cx: &mut Context<Self>) -> Div {
        let beside = self.stand == Stand::Beside;
        if beside && !self.words_open && !self.words.read(cx).changed(cx) {
            let text = match self.kind {
                Kind::Task => "calendar.tasks.addDetails",
                _ => "calendar.addDescription",
            };
            let line = calm::place("description", false, Look::Bare, cx)
                .role(gpui::Role::Button)
                .aria_label(cx.text(text))
                .tab_index(0)
                .cursor_text()
                .px(px(calm::IN - 2.))
                .text_color(cx.paint().on_surface_variant)
                .says(cx.text(text))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.words_open = true;
                    this.words.update(cx, |words, cx| words.focus(window, cx));
                    cx.notify();
                }))
                .named("description");
            return self.line("format_align_left", line, cx);
        }
        // A page has room for what is to be talked about.
        let least = match self.stand {
            Stand::Beside => 40.,
            Stand::Middle => 112.,
            Stand::Page => 168.,
        };
        self.words.update(cx, |words, _| words.least = least);
        self.line("format_align_left", self.words.clone(), cx)
    }

    /// The color it is drawn in: its own, or that of its calendar.
    fn ink(&self) -> gpui::Hsla {
        let own = self.own_calendar().map(|one| one.color.as_str());
        color(self.color.as_deref().or(own).unwrap_or_default())
    }
    /// The calendar it is in and its color, how it counts, who sees it, and when the person is reminded.
    pub(crate) fn draw_settings(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let own = self.own_calendar();
        let calendars = self.calendars.iter();
        let calendars = calendars.map(|one| (one.id.clone(), one.name.clone().into()));
        let changed = this.clone();
        // An occurrence stays with its series, and what belongs to a project with that.
        let locked = self.project.is_some() && self.event.is_none()
            || self.event.as_ref().is_some_and(|(event, occurrence)| {
                (event.recurrence.is_some() && occurrence.is_some())
                    || event.calendar.starts_with("project:")
            });
        let where_it_is = row()
            .flex_wrap()
            .gap(px(8.))
            .child(choice(
                "event-calendar",
                cx.text("calendar.calendar"),
                calendars.collect(),
                &self.calendar,
                !locked,
                move |calendar, window, cx| {
                    changed.update(cx, |this, cx| {
                        this.calendar = calendar;
                        this.follow_times(window, cx);
                    });
                },
                cx,
            ))
            .child(calm::hue(
                "event-color",
                &self.colors,
                self.ink(),
                cx.text("calendar.eventColor"),
                cx,
            ))
            .children(self.color.is_some().then(|| {
                tiny_icon_button(
                    "calendar-color",
                    "close",
                    cx.text("calendar.useCalendarColor"),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.color = None;
                    cx.notify();
                }))
                .named("calendar-color")
            }));
        let counts = vec![
            (true, cx.text("calendar.busy")),
            (false, cx.text("calendar.free")),
        ];
        let sights = ["default", "public", "private"]
            .map(|sight| {
                let text = cx.text(&format!("calendar.visibility.{sight}"));
                (sight.to_owned(), text)
            })
            .to_vec();
        let (counted, seen, reminded) = (this.clone(), this.clone(), this);
        let how: [AnyElement; 2] = [
            choice(
                "show-as",
                cx.text("calendar.showAs"),
                counts,
                &self.is_busy(cx),
                true,
                move |busy, _, cx| {
                    counted.update(cx, |this, cx| {
                        this.busy = Some(busy);
                        cx.notify();
                    });
                },
                cx,
            ),
            choice(
                "visibility",
                cx.text("calendar.visibility"),
                sights,
                &self.visibility,
                true,
                move |sight, _, cx| {
                    seen.update(cx, |this, cx| {
                        this.visibility = sight;
                        cx.notify();
                    });
                },
                cx,
            ),
        ];
        let reminders = match &self.event {
            Some((event, _)) => event.reminder_minutes.is_some() || event.invited != Some(true),
            None => own.is_none_or(|one| one.reminders_available != Some(false)),
        };
        let remind = reminders.then(|| {
            let field = reminder(
                self.stand != Stand::Beside,
                self.reminder,
                self.own_reminder,
                &self.minutes,
                move |lead, window, cx| {
                    reminded.update(cx, |this, cx| {
                        this.own_reminder = lead == Lead::Own;
                        this.reminder = match lead {
                            Lead::Off => None,
                            Lead::Usual(minutes) => Some(minutes),
                            Lead::Own => {
                                let minutes = this.reminder.unwrap_or(15);
                                this.minutes.update(cx, |field, cx| {
                                    field.set_value(minutes.to_string(), window, cx);
                                });
                                Some(minutes)
                            }
                        };
                        cx.notify();
                    });
                },
                window,
                cx,
            );
            self.line("notifications", field, cx)
        });
        let how = row().flex_wrap().gap(px(8.)).children(how);
        column()
            .gap(px(10.))
            .child(self.line("calendar_month", where_it_is, cx))
            .child(self.line("lock", how, cx))
            .children(remind)
    }
    /// The same in one line, which opens them, for the card.
    pub(crate) fn draw_settings_line(&self, cx: &mut Context<Self>) -> Div {
        let own = self.own_calendar();
        let name = own.map(|one| one.name.clone()).unwrap_or_default();
        let mut said = vec![
            cx.text(if self.is_busy(cx) {
                "calendar.busy"
            } else {
                "calendar.free"
            })
            .to_string(),
            cx.text(&format!("calendar.visibility.{}", self.visibility))
                .to_string(),
        ];
        if let Some(minutes) = self.reminder {
            said.push(lead_text(minutes, cx).to_string());
        }
        let said = said.join(" \u{b7} ");
        let body = column()
            .id("options")
            .role(gpui::Role::Button)
            .aria_label(format!("{name}, {said}"))
            .aria_expanded(self.settings_open)
            .tab_index(0)
            .relative()
            .cursor_pointer()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .hover(|line| line.bg(cx.paint().state_hover))
            .child(
                row()
                    .gap(px(8.))
                    .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name)))
                    .child(
                        div()
                            .flex_none()
                            .size(px(12.))
                            .rounded_full()
                            .bg(self.ink()),
                    ),
            )
            .child(quiet(said, cx).line_height(px(20.)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_open = !this.settings_open;
                cx.notify();
            }))
            .named("options");
        self.line("calendar_month", body, cx)
    }

    /// Which list a to-do goes to.
    pub(crate) fn draw_list(&self, cx: &mut Context<Self>) -> Div {
        let lists = self.lists.iter().map(|one| {
            // The first list has a name the server gave it, which is said in the person's language.
            let name = if one.primary && one.title == "My tasks" {
                cx.text("calendar.tasks.myTasks")
            } else {
                one.title.clone().into()
            };
            (one.id.clone(), name)
        });
        let this = cx.entity();
        let lists = choice(
            "task-list",
            cx.text("calendar.tasks.list"),
            lists.collect(),
            &self.list,
            true,
            move |list, _, cx| {
                this.update(cx, |this, cx| {
                    this.list = list;
                    cx.notify();
                });
            },
            cx,
        );
        self.line("checklist", row().child(lists), cx)
    }

    pub(crate) fn draw_problem(&self, cx: &Context<Self>) -> Option<Div> {
        let problem = self.problem.clone()?;
        let paint = cx.paint();
        Some(
            div()
                .relative()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(paint.error_container)
                .text_color(paint.on_error_container)
                .says(problem)
                .named("form-problem"),
        )
    }
    pub(crate) fn draw_save(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let waits = self.saving || self.over_limit(cx) || self.calendar.is_empty();
        button("save")
            .primary()
            .px(px(24.))
            .loading(self.saving)
            .waits(waits, cx)
            .label(
                match (&self.project, self.event.is_none(), self.guests.len()) {
                    (Some(_), true, count @ 1..) if self.kind != Kind::Task => {
                        cx.text_with("calendar.project.send", &[("count", count.into())])
                    }
                    _ => cx.text("calendar.save"),
                },
            )
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
            .named("save")
    }
}
