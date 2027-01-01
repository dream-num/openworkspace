//! An event or a to-do as it is written: one form, whether it stands as a card beside its place among the days, as a
//! dialog or in their place. What is typed goes with it from one to the other.

use crate::{
    free::Free,
    lanes::{Lanes, SlotChosen},
    model::iso,
    slot::Slot,
    times::{Times, TimesChanged},
    words::Words,
};
use gpui::{
    AppContext, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Point,
    ScrollHandle, SharedString, Subscription, Window,
};
use gpui_component::{
    color_picker::{ColorPickerEvent, ColorPickerState},
    input::{InputEvent, InputState},
};
use jiff::tz::TimeZone;
use ows_api::{
    calendar::{
        ExternalAccountList, ExternalAccountListInput, ResourceList, ResourceListInput,
        calendar_list::Calendar as Shared,
        event_create::{DescriptionLine as Line, GuestPermissions},
        event_get::Event,
        event_list::Occurrence,
        external_account_list::Account,
        resource_list::Resource,
    },
    meet::{MeetingGet, MeetingGetInput},
    rtc::{ServiceGet, ServiceGetInput},
    todos::{ListList, ListListInput, list_list::List},
};
use ows_ui::{
    Calls, Words as _, Workspace,
    pick::{Chosen, People, Someone},
};
use std::{cell::Cell, rc::Rc};

/// How long a meeting is that is made with a click, and how long one may last where the server names no limit.
pub const USUAL_MEETING: i32 = 30;
const LONGEST_MEETING: i32 = 1440;
pub const MEETING: &str = "meet.meeting";
pub const FILE: &str = "drive.file";
/// Before the address of a guest who is on Google's side of a calendar.
pub const GOOGLE_GUEST: &str = "google-guest:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Event,
    Task,
    OutOfOffice,
    FocusTime,
}
impl Kind {
    /// As the server names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Event | Self::Task => "default",
            Self::OutOfOffice => "outOfOffice",
            Self::FocusTime => "focusTime",
        }
    }
    pub(crate) fn of(name: Option<&str>) -> Self {
        match name {
            Some("outOfOffice") => Self::OutOfOffice,
            Some("focusTime") => Self::FocusTime,
            _ => Self::Event,
        }
    }
    /// Whether it keeps others from meeting with the person.
    pub fn guards(self) -> bool {
        matches!(self, Self::OutOfOffice | Self::FocusTime)
    }
}

/// Where the form stands, and with it how much of it is seen at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    /// A card beside its place among the days.
    #[default]
    Beside,
    /// A dialog, for what is made without a place and for what is changed.
    Middle,
    /// In place of the days, behind "More options" of the card.
    Page,
}

/// What the form tells the calendar.
pub enum Said {
    Saved(SharedString),
    Closed,
    /// The task editor lost its service while it was open.
    TasksOff,
    /// Its head was taken hold of at this place, to move the card.
    Held(Point<Pixels>),
    /// It wants all the room.
    InFull,
    /// Its time or its title changed.
    Changed,
    /// Another day is looked at for a free time.
    WorkLocation,
    Schedule,
}

/// Whether there is a video meeting.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Meet {
    /// Nobody chose: one is added where the calendar does so for guests.
    #[default]
    Unsaid,
    None,
    Wanted,
    Attached(String),
}

/// What the workspace offers for an event.
#[derive(Clone, Debug, Default)]
pub struct Services {
    pub meet: bool,
    pub drive: bool,
    pub documents: bool,
    pub suggest: bool,
}
impl Services {
    pub fn of(cx: &gpui::App) -> Self {
        let workspace = Workspace::of(cx);
        let role = workspace.me.workspace.as_ref().map(|one| one.role.as_str());
        let drive = workspace.has("drive");
        Self {
            meet: workspace.has("meet") && role != Some("guest"),
            drive,
            documents: drive && workspace.has("office"),
            suggest: workspace.has("models"),
        }
    }
}

/// What a link says about the event it opens a form for.
#[derive(Default)]
pub struct Plan {
    pub title: String,
    pub guests: Vec<Someone>,
    pub members: Vec<Someone>,
    pub meet: Meet,
    pub finding: bool,
}

/// The project whose calendar it is written in.
#[derive(Clone, Debug, Default)]
pub struct Project {
    pub deadline: Option<jiff::civil::Date>,
}

/// What a form begins with.
pub struct Start {
    pub project: Option<Project>,
    pub kind: Kind,
    pub slot: Slot,
    pub zone: String,
    pub title: String,
    pub calendar: Option<String>,
    pub location: String,
    pub description: (Vec<Line>, String),
    pub rule: Option<String>,
    pub guests: Vec<Someone>,
    /// The members of the conversation or the project it was asked for in, whom one press invites.
    pub members: Vec<Someone>,
    pub meet: Meet,
    /// It begins with a time that suits everybody.
    pub finding: bool,
    pub stand: Stand,
    /// The event that is changed: it does not stand in its own way.
    pub event: Option<String>,
}
impl Start {
    pub fn at(slot: Slot, zone: String) -> Self {
        Self {
            project: None,
            kind: Kind::Event,
            slot,
            zone,
            title: String::new(),
            calendar: None,
            location: String::new(),
            description: Default::default(),
            rule: None,
            guests: vec![],
            members: vec![],
            meet: Meet::Unsaid,
            finding: false,
            stand: Stand::Beside,
            event: None,
        }
    }
}

/// Everything a change of an event is measured by.
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub title: String,
    pub location: String,
    pub words: Vec<Line>,
    pub calendar: String,
    pub kind: Kind,
    pub decline: bool,
    pub decline_note: String,
    pub color: Option<String>,
    pub busy: bool,
    pub visibility: String,
    pub reminder: Option<i64>,
    pub guests: Vec<String>,
    pub outside: Vec<String>,
    pub permissions: (bool, bool, bool),
    pub meet: bool,
    pub files: Vec<String>,
    pub rooms: Vec<String>,
    pub rule: Option<String>,
    pub slot: Slot,
    pub zone: String,
}

/// What was asked of the clocks, where they skip or repeat the start.
#[derive(Clone, Debug)]
pub struct Clocks {
    pub skipped: bool,
    pub options: Vec<String>,
    pub chosen: String,
}

pub struct Form {
    pub(crate) project: Option<Project>,
    /// The event that was made, and the day it is on.
    pub(crate) new_event: Option<(String, jiff::civil::Date)>,
    pub(crate) kind: Kind,
    pub(crate) stand: Stand,
    /// What is changed, and which of its occurrences was opened.
    pub(crate) event: Option<(Event, Option<Occurrence>)>,
    pub(crate) before: Option<Content>,
    /// The title and the guests a new one began with: closing loses nothing then.
    given: (String, Vec<String>),
    /// A new one as it was offered.
    begun: Option<Content>,
    pub(crate) title: Entity<InputState>,
    pub(crate) times: Entity<Times>,
    pub(crate) times_open: bool,
    /// The time that was offered, until another is chosen.
    offered: Option<Slot>,
    pub(crate) guests: Vec<Someone>,
    pub(crate) members: Vec<Someone>,
    /// Finds the next guest, and is empty again once one is taken.
    pub(crate) finder: Entity<People>,
    pub(crate) location: Entity<InputState>,
    pub(crate) words: Entity<Words>,
    /// The card has one line for the description until something is written in it.
    pub(crate) words_open: bool,
    pub(crate) calendars: Vec<Shared>,
    pub(crate) calendar: String,
    pub(crate) colors: Entity<ColorPickerState>,
    pub(crate) color: Option<String>,
    pub(crate) busy: Option<bool>,
    pub(crate) visibility: String,
    pub(crate) reminder: Option<i64>,
    /// The minutes of the reminder are written, not chosen.
    pub(crate) own_reminder: bool,
    pub(crate) minutes: Entity<InputState>,
    pub(crate) settings_open: bool,
    pub(crate) decline: bool,
    pub(crate) decline_note: Entity<InputState>,
    pub(crate) permissions: GuestPermissions,
    pub(crate) meet: Meet,
    /// The code of the meeting that belongs to it.
    pub(crate) code: Option<String>,
    /// The meeting that was made for it when saving failed after that.
    pub(crate) made: Option<String>,
    pub(crate) longest: i32,
    /// Files by their id, with the name where it is known.
    pub(crate) files: Vec<(String, Option<String>)>,
    pub(crate) rooms: Vec<Resource>,
    pub(crate) booked: Vec<String>,
    pub(crate) lanes: Entity<Lanes>,
    /// The person's own hours, while nobody else is asked.
    pub(crate) free: Entity<Free>,
    pub(crate) finding: bool,
    /// The history of the event is unfolded.
    pub(crate) telling: bool,
    pub(crate) lists: Vec<List>,
    pub(crate) list: String,
    pub(crate) clocks: Option<Clocks>,
    pub(crate) accounts: Vec<Account>,
    pub(crate) write_outside: bool,
    pub(crate) helper: Entity<crate::helper::Helper>,
    pub(crate) helping: bool,
    pub(crate) services: Services,
    pub(crate) saving: bool,
    pub(crate) problem: Option<SharedString>,
    pub(crate) asked_rooms: String,
    pub(crate) scroll: ScrollHandle,
    /// Where the guests stand in a narrow dialog, under the rest.
    pub(crate) below: Rc<Cell<Bounds<Pixels>>>,
    pub(crate) focus: FocusHandle,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Said> for Form {}

/// Whom an attendee is, as a field of people shows them.
pub fn someone(id: &str, name: Option<&str>, picture: Option<String>) -> Someone {
    let address = id.strip_prefix(GOOGLE_GUEST).unwrap_or(id);
    let kind = if id.starts_with("group:") {
        "group"
    } else if id.starts_with(GOOGLE_GUEST) || id.contains('@') {
        "address"
    } else {
        "person"
    };
    Someone {
        kind: kind.into(),
        id: address.into(),
        name: name.unwrap_or(address).into(),
        email: (kind == "address").then(|| address.into()),
        picture,
        ..Default::default()
    }
}

impl Form {
    pub fn new(
        start: Start,
        calendars: &[Shared],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let services = Services::of(cx);
        let writable: Vec<_> = calendars
            .iter()
            .filter(|one| crate::model::may_write(one))
            .cloned()
            .collect();
        let calendar = start
            .calendar
            .filter(|id| writable.iter().any(|one| one.id == *id))
            .or_else(|| {
                writable
                    .iter()
                    .find(|one| one.primary)
                    .map(|one| one.id.clone())
            })
            .or_else(|| writable.first().map(|one| one.id.clone()))
            .unwrap_or_default();
        let own = writable.iter().find(|one| one.id == calendar);
        // The dialog offers none by itself, as the page's does.
        let reminder = own.and_then(|one| one.default_reminder_minutes);
        let reminder = reminder.filter(|_| start.stand != Stand::Middle);
        let field = |id: &str, value: &str, window: &mut Window, cx: &mut Context<Self>| {
            let (hint, value) = (cx.text(id), value.to_owned());
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .default_value(value)
            })
        };
        let title = field("calendar.addTitle", &start.title, window, cx);
        let location = field("calendar.addLocation", &start.location, window, cx);
        let decline_note = field("calendar.declineNote", "", window, cx);
        let written = reminder.map(|minutes: i64| minutes.to_string());
        let written = written.unwrap_or_default();
        let minutes = field("calendar.reminder.minutes", &written, window, cx);
        let (lines, text) = start.description;
        let words = cx.new(|cx| Words::new(&lines, &text, window, cx));
        let (zone, rule) = (start.zone, start.rule);
        let times = cx.new(|cx| Times::new(start.slot, &zone, rule.as_deref(), window, cx));
        let here = times.read(cx).time_zone(cx);
        let offered = start.stand == Stand::Middle && start.event.is_none();
        let offered = offered.then_some(start.slot);
        let lanes = cx.new(|cx| Lanes::new(start.slot, here, start.event, cx));
        let me = Workspace::of(cx).me.user.id.clone();
        let hint = cx.text("calendar.addGuests");
        let finder = cx.new(|cx| {
            People::new(hint, window, cx)
                .finds(
                    &["person", "group", "agent", "label"],
                    &[
                        "directory",
                        "group",
                        "contact",
                        "other",
                        "external",
                        "label",
                        "agent",
                    ],
                )
                .addresses()
                .patient()
                .without([me])
        });
        let colors = cx.new(|cx| ColorPickerState::new(window, cx));
        let free = cx.new(|cx| Free::new(start.slot, cx));
        let helper = cx.new(|cx| crate::helper::Helper::new(window, cx));
        let heard = vec![
            cx.follow_modules(&["todos"], Self::read_lists),
            cx.follow_modules(&["meet", "drive", "office", "models"], |this, cx| {
                this.services = Services::of(cx);
                if !this.services.meet && this.meet == Meet::Wanted {
                    this.meet = Meet::None;
                }
                cx.notify();
            }),
            cx.subscribe_in(&title, window, |this, _, event, window, cx| match event {
                InputEvent::Change => cx.emit(Said::Changed),
                InputEvent::PressEnter { .. } => this.save(window, cx),
                _ => {}
            }),
            cx.subscribe_in(&location, window, Self::hear_enter),
            cx.subscribe_in(&decline_note, window, Self::hear_enter),
            cx.subscribe_in(&minutes, window, |this, field, event, _, cx| {
                if matches!(event, InputEvent::Change)
                    && let Ok(minutes @ 0..=10_080) = field.read(cx).value().trim().parse()
                {
                    this.reminder = Some(minutes);
                }
            }),
            cx.subscribe_in(&times, window, |this, _, _: &TimesChanged, window, cx| {
                this.clocks = None;
                this.follow_times(window, cx);
            }),
            cx.subscribe_in(&finder, window, |this, finder, _: &Chosen, window, cx| {
                let chosen = finder.update(cx, |finder, cx| {
                    let chosen = finder.chosen().to_vec();
                    finder.clear(window, cx);
                    chosen
                });
                this.guests.extend(chosen);
                this.settle_guests(window, cx);
                this.follow_times(window, cx);
            }),
            cx.subscribe_in(&free, window, |this, _, chosen: &SlotChosen, window, cx| {
                this.times
                    .update(cx, |times, cx| times.choose(chosen.0, window, cx));
            }),
            cx.subscribe_in(
                &lanes,
                window,
                |this, _, chosen: &SlotChosen, window, cx| {
                    this.times
                        .update(cx, |times, cx| times.choose(chosen.0, window, cx));
                },
            ),
            cx.subscribe_in(&colors, window, |this, _, event, _, cx| {
                let ColorPickerEvent::Change(color) = event;
                this.color = color.map(crate::model::hex);
                cx.notify();
            }),
            cx.subscribe_in(&helper, window, Self::take_help),
        ];
        if let Some(project) = &start.project {
            times.update(cx, |times, _| times.deadline = project.deadline);
        }
        let mut this = Self {
            project: start.project,
            new_event: None,
            kind: start.kind,
            stand: start.stand,
            event: None,
            before: None,
            given: (
                start.title.trim().to_owned(),
                start.guests.iter().map(|one| one.id.clone()).collect(),
            ),
            begun: None,
            title,
            times,
            times_open: false,
            offered,
            guests: start.guests,
            members: start.members,
            finder,
            location,
            words,
            words_open: false,
            calendars: writable,
            calendar,
            colors,
            color: None,
            busy: None,
            visibility: "default".into(),
            reminder,
            own_reminder: false,
            minutes,
            settings_open: false,
            decline: true,
            decline_note,
            permissions: GuestPermissions {
                modify: false,
                invite: start.stand == Stand::Page,
                see_list: true,
            },
            meet: match start.meet {
                Meet::Wanted if !services.meet => Meet::None,
                meet => meet,
            },
            code: None,
            made: None,
            longest: LONGEST_MEETING,
            files: vec![],
            rooms: vec![],
            booked: vec![],
            lanes,
            free,
            finding: start.finding,
            telling: false,
            lists: vec![],
            list: String::new(),
            clocks: None,
            accounts: vec![],
            write_outside: false,
            helper,
            helping: false,
            services,
            saving: false,
            problem: None,
            asked_rooms: String::new(),
            scroll: ScrollHandle::new(),
            below: Rc::default(),
            focus: cx.focus_handle(),
            _heard: heard,
        };
        this.read(cx);
        this.settle_guests(window, cx);
        this.follow_times(window, cx);
        this.title.update(cx, |title, cx| title.focus(window, cx));
        this.begun = Some(this.content(cx));
        this
    }

    /// Enter in a field of one line saves, as in the page's form.
    fn hear_enter(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.save(window, cx);
        }
    }

    fn read_lists(&mut self, cx: &mut Context<Self>) {
        if !Workspace::of(cx).has("todos") {
            self.lists.clear();
            self.list.clear();
            if self.kind == Kind::Task {
                cx.emit(Said::TasksOff);
            }
            cx.notify();
            return;
        }
        cx.call::<ListList>(ListListInput {}, |this, answer, cx| {
            if !Workspace::of(cx).has("todos") {
                return;
            }
            let lists = answer.unwrap_or_default().into_iter();
            let in_project = this.project.is_some();
            this.lists = lists
                .filter(|one| one.access != "read")
                .filter(|one| !in_project || one.id == this.calendar)
                .collect();
            let usual = this
                .lists
                .iter()
                .find(|one| one.primary)
                .or(this.lists.first());
            this.list = usual.map(|one| one.id.clone()).unwrap_or_default();
        });
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.read_lists(cx);
        if self.services.meet && Workspace::of(cx).has("rtc") {
            cx.call::<ServiceGet>(ServiceGetInput {}, |this, answer, _| {
                let longest = answer
                    .ok()
                    .and_then(|one| one.defaults.max_duration_minutes);
                this.longest = longest.map_or(LONGEST_MEETING, |longest| longest as i32);
            });
        }
        if let Meet::Attached(id) = &self.meet {
            let input = MeetingGetInput {
                meeting: Some(id.clone()),
                ..Default::default()
            };
            cx.call::<MeetingGet>(input, |this, answer, _| {
                this.code = answer.ok().map(|one| one.meeting.code);
            });
        }
        cx.call::<ExternalAccountList>(ExternalAccountListInput {}, |this, answer, _| {
            let accounts = answer.map(|one| one.accounts).unwrap_or_default();
            this.accounts = accounts.into_iter().filter(|one| one.can_write).collect();
        });
    }

    /// What goes by the time and the guests: who is free, which rooms are, and the place among the days.
    pub(crate) fn follow_times(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let times = self.times.read(cx);
        let (slot, zone) = (times.slot(), times.time_zone(cx));
        let guests = self.people();
        if !self.guests.is_empty() || self.finding {
            self.lanes
                .update(cx, |lanes, cx| lanes.follow(slot, zone.clone(), guests, cx));
        }
        if self.finding {
            let (calendar, zone) = (self.calendar.clone(), zone.clone());
            self.free
                .update(cx, |free, cx| free.follow(slot, zone, calendar, cx));
        }
        self.read_rooms(slot, &zone, cx);
        cx.emit(Said::Changed);
        cx.notify();
    }
    fn read_rooms(&mut self, slot: Slot, zone: &TimeZone, cx: &mut Context<Self>) {
        let range = slot.instants(zone).filter(|_| !slot.all_day);
        let input = ResourceListInput {
            from: range.map(|range| iso(range.0)),
            to: range.map(|range| iso(range.1)),
            exclude_event_id: self.event.as_ref().map(|(event, _)| event.id.clone()),
            ..Default::default()
        };
        let asked = format!("{:?}", (&input.from, &input.to));
        if self.asked_rooms == asked {
            return;
        }
        self.asked_rooms = asked.clone();
        cx.call::<ResourceList>(input, move |this, answer, _| {
            if let Ok(answer) = answer
                && this.asked_rooms == asked
            {
                this.rooms = answer.resources;
            }
        });
    }

    pub(crate) fn is_busy(&self, cx: &gpui::App) -> bool {
        self.busy
            .unwrap_or(!self.times.read(cx).slot().all_day || self.kind.guards())
    }
    pub(crate) fn own_calendar(&self) -> Option<&Shared> {
        self.calendars.iter().find(|one| one.id == self.calendar)
    }
    /// Whether a video meeting comes with it.
    pub(crate) fn has_meeting(&self, cx: &gpui::App) -> bool {
        match &self.meet {
            Meet::None => false,
            Meet::Wanted | Meet::Attached(_) => true,
            Meet::Unsaid => {
                let usual = self
                    .calendars
                    .iter()
                    .any(|one| one.default_conferencing == Some(true));
                usual
                    && self.kind == Kind::Event
                    && self.services.meet
                    && !self.guests.is_empty()
                    && self.fits_meeting(cx)
            }
        }
    }
    /// A meeting has a time of the day and lasts no longer than the server lets a call.
    fn fits_meeting(&self, cx: &gpui::App) -> bool {
        let slot = self.times.read(cx).slot();
        let range = slot.range().filter(|_| !slot.all_day);
        range.is_some_and(|(start, end)| end - start <= self.longest)
    }
    pub(crate) fn over_limit(&self, cx: &gpui::App) -> bool {
        self.kind != Kind::Task && self.has_meeting(cx) && !self.fits_meeting(cx)
    }

    pub(crate) fn content(&self, cx: &gpui::App) -> Content {
        let times = self.times.read(cx);
        let (guests, outside) = self.invited();
        let text = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
        let permissions = &self.permissions;
        Content {
            title: text(&self.title),
            location: text(&self.location),
            words: self.words.read(cx).lines(cx),
            calendar: self.calendar.clone(),
            kind: self.kind,
            decline: self.decline,
            decline_note: text(&self.decline_note),
            color: self.color.clone(),
            busy: self.is_busy(cx),
            visibility: self.visibility.clone(),
            reminder: self.reminder,
            guests,
            outside,
            permissions: (permissions.modify, permissions.invite, permissions.see_list),
            meet: self.has_meeting(cx),
            files: self.files.iter().map(|(id, _)| id.clone()).collect(),
            rooms: self.booked.clone(),
            rule: times.rule(),
            slot: times.slot(),
            zone: times.zone().to_owned(),
        }
    }
    /// Whether anything was written that closing would lose.
    pub(crate) fn is_dirty(&self, cx: &gpui::App) -> bool {
        match &self.before {
            Some(before) => *before != self.content(cx),
            None => {
                let (title, guests) = &self.given;
                self.title.read(cx).value().trim() != title
                    || self.words.read(cx).changed(cx)
                    || !self.guests.iter().map(|one| &one.id).eq(guests)
            }
        }
    }

    /// Whether anything in it was changed at all, if only its time. A press beside it then leaves it open.
    pub(crate) fn is_touched(&self, cx: &gpui::App) -> bool {
        let is_changed = self.begun.as_ref().is_some_and(|begun| {
            let now = Content {
                // The person's own calendar may have come after the form.
                calendar: begun.calendar.clone(),
                ..self.content(cx)
            };
            self.before.is_none() && now != *begun
        });
        is_changed || self.saving || self.is_dirty(cx)
    }

    pub(crate) fn turn_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if kind == Kind::Task && !Workspace::of(cx).has("todos") {
            return;
        }
        self.kind = kind;
        self.problem = None;
        if kind == Kind::OutOfOffice {
            self.decline = true;
        }
        self.times.update(cx, |times, cx| {
            times.repeats = kind != Kind::Task;
            cx.notify();
        });
        cx.emit(Said::Changed);
        cx.notify();
    }
    pub(crate) fn add_meeting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.meet = Meet::Wanted;
        // The hour that was offered is long for a meeting. A time that was chosen stays.
        let slot = self.times.read(cx).slot();
        if self.offered == Some(slot) && !slot.all_day && slot.first == slot.last {
            self.shorten(window, cx);
        }
        cx.notify();
    }
    /// Gives it the usual length of a meeting.
    pub(crate) fn shorten(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let slot = self.times.read(cx).slot();
        let start = i32::from(slot.start.hour()) * 60 + i32::from(slot.start.minute());
        let slot = Slot::of(slot.first, (start, start + USUAL_MEETING.min(self.longest)));
        self.times
            .update(cx, |times, cx| times.choose(slot, window, cx));
    }
    pub(crate) fn find_time(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = on;
        self.follow_times(window, cx);
    }
    /// Takes the place of the days, and what was typed along.
    pub(crate) fn go_full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stand = Stand::Page;
        self.permissions.invite = true;
        self.finding = false;
        cx.emit(Said::InFull);
        self.follow_times(window, cx);
    }
}

impl Focusable for Form {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}
