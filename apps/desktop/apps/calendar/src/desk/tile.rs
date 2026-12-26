//! The agenda: the date, the next event, the days ahead, the month, or the days as a timetable, by its size. What all of
//! them have is here: the time that can be changed, the answer to an invitation, the way into a meeting, and the line
//! that puts an event into a day.

use super::{
    agenda::{
        AgendaDay, AgendaEvent, Gap, HOUR, MINUTE, agenda_days, day_on, days_ahead, first_gap,
        named, next_of,
    },
    book::{Book, Room},
    ink::Tabular,
    week::Held,
    words,
};
use crate::layout::{add_days, month_days};
use gpui::{
    AppContext, Bounds, Context, ElementId, Entity, FocusHandle, FontWeight, Hsla, IntoElement,
    Pixels, Render, Role, SharedString, Stateful, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    button::{ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use jiff::{civil::Date, tz::TimeZone};
use ows_ui::{
    Loaded, MEDIUM, Named, Route, When, Words,
    desk::{
        Act, Actions, Frame, Size, Tile, Tints, Write, Wrote, act, body, problem, says, u, waits,
    },
    open, open_link,
    parts::{base_button, row, symbol, wide as words_wide},
};
use std::{cell::Cell, rc::Rc};

/// Today and the six days after it.
const DAYS: i32 = 7;

pub struct Agenda {
    pub(super) frame: Frame,
    pub(super) book: Entity<Book>,
    /// The day beside the month, and the month that is looked at. Without them it is today, also tomorrow.
    pub(super) chosen: Option<Date>,
    pub(super) month: Option<Date>,
    pub(super) adding: Option<Adding>,
    /// In the timetable: the event that is dragged, and whether the last press was one that dragged.
    pub(super) held: Option<Held>,
    pub(super) dragged: bool,
    pub(super) board: Rc<Cell<Bounds<Pixels>>>,
    pub(super) focus: FocusHandle,
    _heard: Subscription,
}
/// The line that puts an event into a day, where it is open.
pub(super) struct Adding {
    pub date: Date,
    /// When what is written would begin.
    pub start: i64,
    pub line: Entity<Write>,
    _heard: Subscription,
}
/// What every size draws with.
pub(super) struct Scene {
    pub events: Vec<AgendaEvent>,
    pub zone: TimeZone,
    pub today: Date,
    pub now: i64,
    pub tints: Tints,
    /// The event to be ready for, and the way into its meeting where that is near.
    pub next: Option<AgendaEvent>,
    pub room: Option<Room>,
}
impl Scene {
    pub fn days(&self) -> Vec<AgendaDay> {
        agenda_days(&self.events, &self.zone, self.today, DAYS)
    }
    /// The way in, for the event that has it.
    pub fn room_of(&self, event: &AgendaEvent) -> Option<&Room> {
        let next = self.next.as_ref()?;
        self.room.as_ref().filter(|_| next.id == event.id)
    }
}

impl Tile for Agenda {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let book = Book::new("desk agenda", frame.sample, cx);
        let heard = cx.observe(&book, |tile, _, cx| {
            tile.reach(cx);
            cx.notify();
        });
        let mut tile = Self {
            frame,
            book,
            chosen: None,
            month: None,
            adding: None,
            held: None,
            dragged: false,
            board: Rc::default(),
            focus: cx.focus_handle(),
            _heard: heard,
        };
        tile.reach(cx);
        tile
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        // The line belongs to the size it was opened in.
        if frame.size != self.frame.size || frame.compact != self.frame.compact {
            self.adding = None;
            self.held = None;
        }
        self.frame = frame;
        self.reach(cx);
    }
    fn headline(&self, cx: &gpui::App) -> Option<SharedString> {
        let now = now(cx);
        let soon = next_of(self.book.read(cx).events.ready()?, now)?;
        let minutes = super::agenda::ceil(soon.start - now, MINUTE) / MINUTE;
        (soon.start > now && soon.start - now < HOUR).then(|| {
            cx.text_with(
                "calendar.desk.headline",
                &[
                    ("minutes", minutes.into()),
                    ("title", soon.title.clone().into()),
                ],
            )
        })
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.book.update(cx, Book::read);
    }
}
pub(super) fn now(cx: &gpui::App) -> i64 {
    cx.clock().now().timestamp().as_millisecond()
}

impl Agenda {
    /// It has the month in it.
    fn is_wide(&self) -> bool {
        self.frame.size == Size::Large || self.frame.size == Size::Xlarge && self.frame.compact
    }
    /// Reads the days that are shown now: the week from today, and the weeks of the month beside it.
    pub(super) fn reach(&mut self, cx: &mut Context<Self>) {
        let clock = cx.clock();
        let today = clock.now().date();
        let (mut from, mut to) = (today, add_days(today, DAYS));
        if self.is_wide() {
            let weeks = month_days(self.month.unwrap_or(today), clock.first_day);
            if let (Some(first), Some(last)) = (weeks.first(), weeks.last()) {
                from = from.min(*first);
                to = to.max(add_days(*last, 1));
            }
        }
        self.book.update(cx, |book, cx| book.look(from, to, cx));
    }

    /// Goes to a place of the workspace. In the dialogs, where all is made up, nothing leads anywhere.
    pub(super) fn go(&self, route: Route, window: &Window, cx: &mut Context<Self>) {
        if !self.frame.sample {
            window.defer(cx, move |window, cx| open(route, window, cx));
        }
    }
    /// Something that leads to a place, by its name for the tour and for a screen reader.
    pub(super) fn leads(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        route: Route,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        link(id, label, self.frame.sample).on_click(cx.listener(move |tile, _, window, cx| {
            cx.stop_propagation();
            tile.go(route.clone(), window, cx);
        }))
    }
    /// The title of an event, which opens it.
    pub(super) fn title(
        &self,
        name: &'static str,
        event: &AgendaEvent,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let id = SharedString::from(format!("{name} {}", event.id));
        self.leads(id, event.title.clone(), event.route.clone(), cx)
            .min_w_0()
            .hover(|title| title.underline())
    }

    /// The time of an event. Someone who may change it does so from here.
    pub(super) fn time(
        &self,
        event: &AgendaEvent,
        tints: &Tints,
        ink: Hsla,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let text = words::range(event.start, event.end, cx);
        let said = says(text, 1, 13., 18.).tabular();
        if !event.editable {
            return said.flex_none().text_color(ink);
        }
        let label = cx.text_with(
            "calendar.desk.change",
            &[("title", event.title.clone().into())],
        );
        let look = ButtonCustomVariant::new(cx)
            .foreground(ink)
            .hover(tints.press)
            .active(tints.press);
        let (tile, event) = (cx.entity(), event.clone());
        let name = format!("time {}", event.title);
        let menu = base_button(SharedString::from(format!("time {}", event.id)))
            .custom(look)
            .h(u(28.))
            .px(u(9.))
            .mx(u(-9.))
            // As round as it can be, whatever its size.
            .rounded(px(99.))
            .font_weight(FontWeight::NORMAL)
            .accessibility_label(label)
            .tab_stop(!self.frame.sample)
            .child(said)
            .dropdown_menu(move |menu, _, cx| {
                let item = |name: &'static str, text: SharedString| {
                    let read = text.clone();
                    PopupMenuItem::element(move |_, _| {
                        div().relative().child(text.clone()).named(name)
                    })
                    .accessibility_label(read)
                };
                let shift = |days: i32, minutes: i64| {
                    let (tile, event) = (tile.clone(), event.clone());
                    move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| {
                        tile.update(cx, |tile, cx| {
                            tile.book.update(cx, |book, cx| {
                                book.shift(&event, days, minutes, window, cx);
                            });
                        });
                    }
                };
                let later = |minutes: i64| {
                    cx.text_with("calendar.desk.later", &[("minutes", minutes.into())])
                };
                let (tile, route) = (tile.clone(), event.route.clone());
                menu.item(item("later-15", later(15)).on_click(shift(0, 15)))
                    .item(item("later-30", later(30)).on_click(shift(0, 30)))
                    .item(item("next-day", cx.text("calendar.desk.nextDay")).on_click(shift(1, 0)))
                    .separator()
                    .item(item("open-event", cx.text("calendar.desk.open")).on_click(
                        move |_, window, cx| {
                            tile.update(cx, |tile, cx| tile.go(route.clone(), window, cx));
                        },
                    ))
            });
        div().relative().flex_none().child(menu).named(name)
    }

    /// Going or not, asked where the invitation stands. Going is the stronger of the two, also beside a filled Join.
    pub(super) fn answer(
        &self,
        event: &AgendaEvent,
        low: bool,
        joining: bool,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let (tints, busy) = (self.frame.tints(cx), self.book.read(cx).busy);
        let (strong, weak) = if joining {
            (Act::Tonal, Act::Text)
        } else {
            (Act::Filled, Act::Tonal)
        };
        let button = |id: &'static str, text: &str, kind: Act, going: bool| {
            let event = event.clone();
            small(act(id, cx.text(text), kind, &self.frame, &tints), low)
                .shares(self.shares(low))
                .off(busy)
                .on_click(cx.listener(move |tile, _, window, cx| {
                    tile.book
                        .update(cx, |book, cx| book.answer(&event, going, window, cx));
                }))
        };
        row()
            .id(SharedString::from(format!("answer {}", event.id)))
            .role(Role::Group)
            .aria_label(cx.text("calendar.going"))
            .map(|both| {
                if self.shares(low) {
                    both.flex_1().min_w_0().flex_wrap().gap(u(6.))
                } else {
                    both.flex_none().gap(u(8.))
                }
            })
            .child(button("going", "calendar.desk.go", strong, true))
            .child(button("not-going", "calendar.desk.skip", weak, false))
    }
    /// Whether the two answers share the width of the tile, as in the small one of a narrow window.
    fn shares(&self, low: bool) -> bool {
        self.frame.compact && !low
    }
    /// How high the answers stand in the small tile of a narrow window: one above the other where a language needs more
    /// room than the tile has.
    pub(super) fn high_of_answers(&self, cx: &Context<Self>) -> f32 {
        let wide = ["calendar.desk.go", "calendar.desk.skip"]
            .map(|text| words_wide(&cx.text(text), 13., MEDIUM, cx) + 22.);
        let one_row = wide[0] + wide[1] + 6. <= self.frame.room().0;
        if one_row { 32. } else { 70. }
    }
    pub(super) fn enter(&self, room: &Room, window: &Window, cx: &mut Context<Self>) {
        match room {
            Room::Here(route) => self.go(route.clone(), window, cx),
            Room::Away(link) => {
                let link = link.clone();
                window.defer(cx, move |window, cx| open_link(&link, window, cx));
            }
        }
    }
    pub(super) fn join(&self, room: &Room, low: bool, cx: &Context<Self>) -> Actions {
        let room = room.clone();
        let label = cx.text("calendar.feed.join");
        let button = act(
            "join",
            label,
            Act::Filled,
            &self.frame,
            &self.frame.tints(cx),
        );
        small(button.icon("videocam"), low)
            .on_click(cx.listener(move |tile, _, window, cx| tile.enter(&room, window, cx)))
    }

    /// A round button of 28 at a head.
    pub(super) fn round(
        &self,
        id: impl Into<SharedString>,
        icon: &'static str,
        label: impl Into<SharedString>,
        said: impl Into<SharedString>,
        tints: &Tints,
    ) -> Stateful<gpui::Div> {
        let (id, said, tints) = (id.into(), said.into(), *tints);
        row()
            .id(id.clone())
            .role(Role::Button)
            .aria_label(label)
            .relative()
            .flex_none()
            .justify_center()
            .size(u(28.))
            .rounded_full()
            .when(!tints.sample, |button| button.tab_index(0))
            .cursor_pointer()
            .text_color(tints.soft)
            .hover(move |button| button.bg(tints.press).text_color(tints.on))
            .focus_visible(move |button| button.opacity(1.).bg(tints.press).text_color(tints.on))
            .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
            .child(symbol(icon).size(u(18.)))
            .named(id)
    }

    /// Opens the line in a day. It names the time the event would take, and gives way to one written before the title.
    pub(super) fn begin(
        &mut self,
        date: Date,
        gap: Gap,
        draw: impl FnOnce(Write) -> Write,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.frame.sample {
            return;
        }
        let start = gap.start;
        let label = cx.text_with(
            "calendar.desk.addAt",
            &[("time", words::clock(start, cx).into())],
        );
        let (frame, action) = (self.frame, cx.text("calendar.desk.add"));
        let line =
            cx.new(|cx| draw(Write::new(frame, label, action, "add", "", window, cx).most(500)));
        line.update(cx, |line, cx| line.focus(window, cx));
        let heard = cx.subscribe_in(&line, window, |tile, _, event, window, cx| match event {
            Wrote::Cancel => {
                tile.adding = None;
                cx.notify();
            }
            Wrote::Send(text) => tile.add(text, window, cx),
        });
        self.adding = Some(Adding {
            date,
            start,
            line,
            _heard: heard,
        });
        cx.notify();
    }
    fn add(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adding) = &self.adding else { return };
        let book = self.book.read(cx);
        let Some(events) = book.events.ready() else {
            return;
        };
        let day = day_on(events, adding.date, &cx.clock().zone);
        let (minutes, title) = named(text);
        let start = minutes.map_or(adding.start, |minutes| day.start + minutes * MINUTE);
        let mut after = (day.events.iter()).filter(|one| !one.all_day && one.start > start);
        let next = after.next().map_or(i64::MAX, |one| one.start);
        let end = (start + 15 * MINUTE).max((start + HOUR).min(next));
        let (tile, title) = (cx.weak_entity(), title.to_owned());
        let then = move |taken: bool, window: &mut Window, cx: &mut gpui::App| {
            let _ = tile.update(cx, |tile, cx| {
                let Some(adding) = tile.adding.take_if(|_| taken) else {
                    if let Some(adding) = &tile.adding {
                        (adding.line).update(cx, |line, cx| line.sent(false, window, cx));
                    }
                    return;
                };
                drop(adding);
                cx.notify();
            });
        };
        self.book.update(cx, |book, cx| {
            book.add(title, (start, end), false, Some(Box::new(then)), window, cx);
        });
    }
    /// Opens the line at the first free time of a day, or closes it again.
    pub(super) fn add_to(
        &mut self,
        day: &AgendaDay,
        draw: impl FnOnce(Write) -> Write,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_adding(day.date) {
            self.adding = None;
            return cx.notify();
        }
        self.begin(day.date, first_gap(day, now(cx)), draw, window, cx);
    }
    pub(super) fn is_adding(&self, date: Date) -> bool {
        self.adding.as_ref().is_some_and(|one| one.date == date)
    }
}
/// What leads somewhere, without the place it leads to. In a sample it is only looked at, and no stop of Tab.
pub(super) fn link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    sample: bool,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(label)
        .relative()
        .when(!sample, |link| link.tab_index(0))
        .cursor_pointer()
}
fn small(button: Actions, low: bool) -> Actions {
    if low { button.low() } else { button }
}
/// The day of the calendar a widget leads to.
pub(super) fn day_route(date: Date) -> Route {
    Route::of(["calendar", "day", date.to_string().as_str()])
}

impl Render for Agenda {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let shown = body(&frame, &tints, false);
        let book = self.book.read(cx);
        let events = match &book.events {
            Loaded::Ready(events) => events.clone(),
            Loaded::Waiting => return shown.child(waits(cx)),
            Loaded::Failed(_) => {
                let retry = cx.listener(|tile: &mut Self, _, _, cx| {
                    tile.book.update(cx, Book::retry);
                });
                return shown.child(problem(&frame, retry, cx));
            }
        };
        let (now, zone) = (now(cx), cx.clock().zone.clone());
        let today = cx.clock().now().date();
        let next = next_of(&events, now).cloned();
        let room = book.room(next.as_ref(), now);
        let scene = Scene {
            events,
            zone,
            today,
            now,
            tints,
            next,
            room,
        };
        match frame.size {
            Size::Icon => shown.child(self.draw_today(&scene, cx)),
            Size::Small => shown.children(self.draw_next(&scene, cx)),
            Size::Medium => {
                let days = days_ahead(scene.days(), if frame.compact { 3 } else { 5 });
                shown.child(self.draw_ahead(&scene, days, cx))
            }
            Size::Xlarge if !frame.compact => {
                let days = days_ahead(scene.days(), 5);
                shown.child(self.draw_week(&scene, days, cx))
            }
            _ => {
                let only_month = frame.compact && frame.size == Size::Large;
                let month = self.draw_month(&scene, only_month, cx);
                if only_month {
                    return shown.child(month.flex_1());
                }
                let date = self.chosen.unwrap_or(today);
                let plan = self.draw_plan(&scene, date, cx);
                let both = div().flex().size_full().min_h_0();
                shown.child(if frame.compact {
                    both.flex_col()
                        .gap(u(12.))
                        .child(month.flex_1())
                        .child(plan.flex_none().h(u(200.)))
                } else {
                    // The month takes 44 of a hundred, and no more than it needs.
                    let wide = (frame.room().0 * 0.44).min(340.);
                    both.gap(u(28.))
                        .child(month.flex_none().w(u(wide)))
                        .child(plan.flex_1())
                })
            }
        }
    }
}
