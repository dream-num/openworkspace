//! What the two calendar widgets of the desk share: the person's own events, and what is done to them in place. The
//! page's side is `modules/calendar/client/agenda-desk.ts`.

use super::{
    agenda::{
        AgendaEvent, HOUR, MINUTE, agenda_events, ceil, instant, moved_by, next_of, start_of,
    },
    words,
};
use crate::{
    Calendar,
    form::MEETING,
    layout::add_days,
    model::{self, iso, local},
};
use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Task, Window};
use jiff::civil::Date;
use ows_api::{
    calendar::{
        CalendarList, CalendarListInput, EventCreate, EventCreateInput, EventDelete,
        EventDeleteInput, EventGet, EventGetInput, EventList, EventListInput, EventRespond,
        EventRespondInput, EventUpdate, EventUpdateInput, calendar_list::Calendar as Shared,
        event_create::Time as NewTime, event_get::Event, event_list::Occurrence,
    },
    meet::{MeetingGet, MeetingGetInput},
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Loaded, Route, When, Words, Workspace,
    parts::{toast, toast_problem, toast_with},
};
use std::time::Duration;

/// How long before it begins the way into a meeting is offered.
const NEAR: i64 = 15 * MINUTE;

/// The way into the meeting of an event.
#[derive(Clone, Debug, PartialEq)]
pub enum Room {
    /// Held elsewhere, and opened in the browser.
    Away(SharedString),
    Here(Route),
}
/// Hears whether something was done.
pub type Then = Box<dyn FnOnce(bool, &mut Window, &mut App)>;

pub struct Book {
    /// The name its answers are kept under.
    name: &'static str,
    sample: bool,
    /// The first day that is read, and the first that is not.
    range: Option<(Date, Date)>,
    calendars: Loaded<Vec<Shared>>,
    found: Loaded<Vec<Occurrence>>,
    pub events: Loaded<Vec<AgendaEvent>>,
    /// Answers to an earlier question are not heard.
    turn: usize,
    /// One thing is done at a time.
    pub busy: bool,
    /// The meeting that was asked for, by its event, and the way into it where this person has one.
    asked: Option<(String, Option<Room>)>,
    _heard: Option<Subscription>,
    _minute: Task<()>,
}

impl Book {
    pub fn new(name: &'static str, sample: bool, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            name,
            sample,
            range: None,
            calendars: Loaded::Waiting,
            found: Loaded::Waiting,
            events: if sample {
                Loaded::Ready(made_up(cx))
            } else {
                Loaded::Waiting
            },
            turn: 0,
            busy: false,
            asked: None,
            _heard: (!sample).then(|| cx.follow(&["calendar."], Self::read)),
            _minute: Self::every_minute(cx),
        })
    }
    /// On the minute, so that what is said about now stays true.
    fn every_minute(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |book, cx| {
            loop {
                let past = jiff::Timestamp::now().as_millisecond().rem_euclid(MINUTE);
                let rest = Duration::from_millis((MINUTE - past + 20) as u64);
                cx.background_executor().timer(rest).await;
                let told = book.update(cx, |book, cx| {
                    book.ask_room(cx);
                    cx.notify();
                });
                if told.is_err() {
                    break;
                }
            }
        })
    }

    /// The days that are shown, the last one not included. Others than before are read.
    pub fn look(&mut self, from: Date, to: Date, cx: &mut Context<Self>) {
        if self.range != Some((from, to)) {
            self.range = Some((from, to));
            self.read(cx);
        }
    }
    pub fn read(&mut self, cx: &mut Context<Self>) {
        let Some((from, to)) = self.range.filter(|_| !self.sample) else {
            return;
        };
        self.turn += 1;
        let turn = self.turn;
        let zone = Calendar::zone(cx);
        let edge = |date| Some(iso(instant(start_of(date, &zone))));
        let input = EventListInput {
            from: edge(from),
            to: edge(to),
            time_zone: Some(Calendar::zone_name(cx)),
            ..Default::default()
        };
        cx.read::<EventList>(self.name, input, move |book, answer, cx| {
            if book.turn == turn {
                let found = answer.map(|answer| answer.occurrences.unwrap_or_default());
                book.found.take(found);
                book.gather(cx);
            }
        });
        let input = CalendarListInput::default();
        cx.read::<CalendarList>(self.name, input, move |book, answer, cx| {
            if book.turn == turn {
                book.calendars.take(answer);
                book.gather(cx);
            }
        });
    }
    /// Asks again after nothing came.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.calendars = Loaded::Waiting;
        self.found = Loaded::Waiting;
        self.events = Loaded::Waiting;
        self.read(cx);
        cx.notify();
    }
    fn gather(&mut self, cx: &mut Context<Self>) {
        let me = &Workspace::of(cx).me.user.id;
        match (&self.found, &self.calendars) {
            (Loaded::Ready(found), Loaded::Ready(calendars)) => {
                let untitled = cx.text("calendar.noTitle");
                let events = agenda_events(found, calendars, me, &untitled);
                self.events = Loaded::Ready(events);
            }
            (Loaded::Failed(error), _) | (_, Loaded::Failed(error)) => {
                self.events.take(Err(error.clone()));
            }
            _ => {}
        }
        self.ask_room(cx);
        cx.notify();
    }

    /// Asks for the room of the workspace's own meeting that is about to begin or under way.
    fn ask_room(&mut self, cx: &mut Context<Self>) {
        let now = cx.clock().now().timestamp().as_millisecond();
        let next = (self.events.ready())
            .and_then(|events| next_of(events, now))
            .filter(|next| next.start - now < NEAR && next.join.is_none() && next.meeting);
        let Some(event) = next.map(|next| next.event.clone()) else {
            return;
        };
        if self.sample
            || self
                .asked
                .as_ref()
                .is_some_and(|(asked, _)| *asked == event)
        {
            return;
        }
        self.asked = Some((event.clone(), None));
        cx.work(
            move |api| room_of(&api, &event).map(|room| (event, room)),
            |book, found, _| {
                // A meeting this person cannot open has no button; the event says the rest.
                if let (Some((event, room)), Some((asked, known))) = (found, &mut book.asked)
                    && event == *asked
                {
                    *known = Some(room);
                }
            },
        );
    }
    /// The way into the meeting of the event that is next, once it is near and known.
    pub fn room(&self, next: Option<&AgendaEvent>, now: i64) -> Option<Room> {
        let next = next.filter(|next| next.start - now < NEAR)?;
        if let Some(join) = &next.join {
            return Some(Room::Away(join.clone().into()));
        }
        let (event, room) = self.asked.as_ref()?;
        room.clone()
            .filter(|_| next.meeting && *event == next.event)
    }

    /// Does something in place, one thing at a time. `done` says so. What fails is said, and read again.
    fn run<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let told = |taken: bool, window: &mut Window, cx: &mut Context<Self>| {
            if let Some(then) = then {
                window.defer(cx, move |window, cx| then(taken, window, cx));
            }
        };
        if self.sample || self.busy {
            return told(false, window, cx);
        }
        self.busy = true;
        cx.notify();
        cx.work_in(
            window,
            move |api| work(&api),
            |book, answer, window, cx| {
                book.busy = false;
                let taken = answer.is_ok();
                match answer {
                    Ok(answer) => done(book, answer, window, cx),
                    Err(error) => toast_problem(&error, window, cx),
                }
                book.read(cx);
                told(taken, window, cx);
            },
        );
    }
    /// Says what was done, with a way back.
    fn offer(
        text: SharedString,
        back: impl Fn(&Api) -> Answer<()> + Clone + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let book = cx.weak_entity();
        let undo = move |window: &mut Window, cx: &mut App| {
            let back = back.clone();
            let _ = book.update(cx, |_, cx| {
                let work = move |api: Api| back(&api);
                cx.work_in(window, work, |book, answer: Answer<()>, window, cx| {
                    if let Err(error) = answer {
                        toast_problem(&error, window, cx);
                    }
                    book.read(cx);
                });
            });
        };
        toast_with(text, cx.text("ui.undo"), undo, window, cx);
    }

    /// Puts an event in; with `focus`, time that is kept for oneself.
    pub fn add(
        &mut self,
        title: String,
        (start, end): (i64, i64),
        focus: bool,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = EventCreateInput {
            title: Some(title.clone()),
            time: span(start, end, cx),
            event_kind: focus.then(|| "focusTime".into()),
            busy: focus.then_some(true),
            ..Default::default()
        };
        self.run(
            move |api| api.call::<EventCreate>(&input),
            move |_, made, window, cx| {
                let when = words::when(start, cx);
                let given = [("title", title.into()), ("when", when.into())];
                let text = cx.text_with("calendar.desk.added", &given);
                let event = made.id;
                let back = move |api: &Api| {
                    api.call::<EventDelete>(&EventDeleteInput {
                        event: event.clone(),
                        ..Default::default()
                    })
                    .map(drop)
                };
                Self::offer(text, back, window, cx);
            },
            then,
            window,
            cx,
        );
    }

    pub fn shift(
        &mut self,
        event: &AgendaEvent,
        days: i32,
        minutes: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sample || self.busy {
            return;
        }
        let zone = Calendar::zone(cx);
        let (start, end) = moved_by(event.start, event.end, days, minutes, &zone);
        // It stands in its new place at once. What was asked for before would put it back.
        self.turn += 1;
        if let Some(events) = self.events.ready_mut() {
            for one in events.iter_mut().filter(|one| one.id == event.id) {
                (one.start, one.end) = (start, end);
            }
            events.sort_by_key(|one| (!one.all_day, one.start));
        }
        let place = {
            let event = event.clone();
            move |api: &Api, time: NewTime| {
                let whole = api.call::<EventGet>(&EventGetInput {
                    event: event.event.clone(),
                })?;
                let (scope, recurrence_id) = event.only_this();
                api.call::<EventUpdate>(&EventUpdateInput {
                    event: event.event.clone(),
                    expected_version: whole.version,
                    scope,
                    recurrence_id,
                    time: Some(time),
                    ..Default::default()
                })
                .map(drop)
            }
        };
        let (there, here) = (span(start, end, cx), span(event.start, event.end, cx));
        let (title, go) = (event.title.clone(), place.clone());
        self.run(
            move |api| go(api, there),
            move |_, (), window, cx| {
                let when = words::when(start, cx);
                let given = [("title", title.into()), ("when", when.into())];
                let text = cx.text_with("calendar.desk.moved", &given);
                let back = move |api: &Api| place(api, here.clone());
                Self::offer(text, back, window, cx);
            },
            None,
            window,
            cx,
        );
    }

    /// Gives back time kept for oneself, of a series only what is shown. Undoing keeps the same time again, as an event
    /// of its own.
    pub fn release(&mut self, event: &AgendaEvent, window: &mut Window, cx: &mut Context<Self>) {
        let one = event.clone();
        let time = if event.all_day {
            let zone = Calendar::zone(cx);
            let date = |at: i64| zone.to_datetime(instant(at)).date().to_string();
            NewTime {
                kind: "allDay".into(),
                start: date(event.start),
                end: date(event.end),
                ..Default::default()
            }
        } else {
            span(event.start, event.end, cx)
        };
        let title = event.title.clone();
        self.run(
            move |api| {
                let was = api.call::<EventGet>(&EventGetInput {
                    event: one.event.clone(),
                })?;
                let (scope, recurrence_id) = one.only_this();
                api.call::<EventDelete>(&EventDeleteInput {
                    event: one.event,
                    scope,
                    recurrence_id,
                    ..Default::default()
                })?;
                Ok(again(was, time))
            },
            move |_, again, window, cx| {
                let text = cx.text_with("calendar.desk.removed", &[("title", title.into())]);
                let back = move |api: &Api| api.call::<EventCreate>(&again).map(drop);
                Self::offer(text, back, window, cx);
            },
            None,
            window,
            cx,
        );
    }

    /// Answers an invitation, of a series for the one that is shown.
    pub fn answer(
        &mut self,
        event: &AgendaEvent,
        going: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let response = if going { "accepted" } else { "declined" };
        let input = EventRespondInput {
            event: Some(event.event.clone()),
            recurrence_id: event.recurring.then(|| event.occurrence.clone()),
            response: Some(response.into()),
            ..Default::default()
        };
        let (id, title) = (event.id.clone(), event.title.clone());
        self.run(
            move |api| api.call::<EventRespond>(&input).map(drop),
            move |book, (), window, cx| {
                let events = book.events.ready_mut().into_iter().flatten();
                for one in events.filter(|one| one.id == id) {
                    one.response = Some(response.into());
                }
                let said = if going {
                    "calendar.desk.accepted"
                } else {
                    "calendar.desk.declined"
                };
                let text = cx.text_with(said, &[("title", title.into())]);
                toast(text, window, cx);
            },
            None,
            window,
            cx,
        );
    }
}

/// The input that makes an event again as it was, at a time of its own.
fn again(was: Event, time: NewTime) -> EventCreateInput {
    EventCreateInput {
        calendar: Some(was.calendar),
        title: Some(was.title),
        time,
        description: was.description,
        location: was.location,
        color: was.color.map(Some),
        event_kind: was.event_kind,
        auto_decline: was.auto_decline,
        decline_message: was.decline_message,
        busy: Some(was.busy),
        visibility: Some(was.visibility),
        attendees: Some(was.attendees.into_iter().map(|one| one.id).collect()),
        attachments: Some(was.attachments.iter().map(crate::marks::alike).collect()),
        reminder_minutes: was.reminder_minutes.map(Some),
        ..Default::default()
    }
}
fn room_of(api: &Api, event: &str) -> Option<Room> {
    let event = event.to_owned();
    let whole = api.call::<EventGet>(&EventGetInput { event }).ok()?;
    let mut attached = whole.attachments.into_iter();
    let meeting = attached.find(|one| one.r#type == MEETING)?.id;
    let input = MeetingGetInput {
        meeting: Some(meeting),
        ..Default::default()
    };
    let code = api.call::<MeetingGet>(&input).ok()?.meeting.code;
    Some(Room::Here(Route::of(["meet", code.as_str()])))
}
/// A time on the person's clock, as the server takes it.
fn span(start: i64, end: i64, cx: &App) -> NewTime {
    let zone = Calendar::zone(cx);
    let wall = |at: i64| local(zone.to_datetime(instant(at)));
    NewTime {
        kind: "zoned".into(),
        start: wall(start),
        end: wall(end),
        time_zone: Some(Calendar::zone_name(cx)),
        dst: None,
    }
}

/// A few believable days for the dialogs, where nobody's own are asked for.
fn made_up(cx: &App) -> Vec<AgendaEvent> {
    let now = cx.clock().now();
    let (zone, today) = (Calendar::zone(cx), now.date());
    let soon = ceil(now.timestamp().as_millisecond(), HOUR);
    let at = |day: i32, hour: i64| start_of(add_days(today, day), &zone) + hour * HOUR;
    let quarter = HOUR / 4;
    let [review, planning, call, lunch] = [
        "calendar.desk.sample.review",
        "calendar.desk.sample.planning",
        "calendar.desk.sample.call",
        "calendar.desk.sample.lunch",
    ]
    .map(|id| cx.text(id));
    let [blue, green, pink, purple, orange] =
        ["#1967d2", "#0b8043", "#d81b60", "#8e24aa", "#f09300"].map(model::color);
    [
        (&review, soon, 4, blue),
        (&planning, soon + 2 * HOUR, 3, green),
        (&call, soon + 14 * quarter, 4, pink),
        (&lunch, at(1, 12), 4, green),
        (&call, at(1, 15), 3, pink),
        (&review, at(2, 10), 6, blue),
        (&planning, at(2, 14), 4, purple),
        (&review, at(3, 11), 4, blue),
        (&call, at(4, 14), 4, orange),
        (&lunch, at(4, 12), 4, green),
        (&planning, at(5, 10), 4, purple),
    ]
    .into_iter()
    .enumerate()
    .map(|(id, (title, start, quarters, color))| AgendaEvent {
        id: id.to_string(),
        event: id.to_string(),
        title: title.clone(),
        route: Route::of(["calendar"]),
        start,
        end: start + quarters * quarter,
        all_day: false,
        color,
        location: None,
        join: None,
        meeting: false,
        occurrence: String::new(),
        recurring: false,
        editable: false,
        invited: false,
        response: None,
        focus: false,
    })
    .collect()
}
