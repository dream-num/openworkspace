//! Help with finding a time: one that suits both of two people, and a few the workspace's model suggests for a request
//! in words, with a room where one is wanted.

use crate::{
    calm::{self, Look},
    form::Form,
};
use gpui::{
    AppContext, Context, Div, Entity, EventEmitter, FontWeight, Render, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{Disableable, input::InputState};
use jiff::Timestamp;
use ows_api::calendar::{
    AiSchedule, AiScheduleInput, AiScheduleOutput, SchedulingSuggest, SchedulingSuggestInput,
    SchedulingSuggestOutput, ai_schedule::Suggestion,
};
use ows_client::CallError;
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    parts::{button, column, quiet, row, tonal},
    pieces::star,
    when::Clock,
};

/// Said when a time is taken: the instants, a title for what has none, and a room.
pub struct Taken {
    pub start: Timestamp,
    pub end: Timestamp,
    pub title: Option<String>,
    pub room: Option<String>,
}

/// What is asked for, as the form has it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    pub guests: Vec<String>,
    pub date: String,
    pub start: String,
    pub minutes: i64,
    pub zone: String,
    pub without: Option<String>,
    /// One guest and one calendar: a time for both can be found without a model.
    pub simple: bool,
}

pub struct Helper {
    pub wish: Wish,
    words: Entity<InputState>,
    room: bool,
    waiting: bool,
    simple: Option<Result<SchedulingSuggestOutput, CallError>>,
    clever: Option<Result<AiScheduleOutput, CallError>>,
}
impl EventEmitter<Taken> for Helper {}

impl Helper {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("calendar.ai.promptPlaceholder");
        Self {
            wish: Wish::default(),
            words: cx.new(|cx| InputState::new(window, cx).placeholder(hint)),
            room: false,
            waiting: false,
            simple: None,
            clever: None,
        }
    }
    pub fn follow(&mut self, wish: Wish) {
        if self.wish != wish {
            self.wish = wish;
            self.simple = None;
            self.clever = None;
        }
    }

    fn suggest(&mut self, cx: &mut Context<Self>) {
        let asked = self.wish.clone();
        let input = SchedulingSuggestInput {
            guest: asked.guests.first().cloned().unwrap_or_default(),
            date: asked.date.clone(),
            time_zone: asked.zone.clone(),
            preferred_start: asked.start.clone(),
            duration_minutes: asked.minutes,
            preference: None,
        };
        self.waiting = true;
        cx.call::<SchedulingSuggest>(input, move |this, answer, _| {
            this.waiting = false;
            if this.wish == asked {
                this.simple = Some(answer);
            }
        });
        cx.notify();
    }
    fn ask(&mut self, cx: &mut Context<Self>) {
        let asked = self.wish.clone();
        let words = self.words.read(cx).value().trim().to_owned();
        let input = AiScheduleInput {
            prompt: Some(words).filter(|words| !words.is_empty()),
            attendees: Some(asked.guests.clone()).filter(|guests| !guests.is_empty()),
            date: Some(asked.date.clone()),
            days: Some(3),
            time_zone: asked.zone.clone(),
            duration_minutes: Some(asked.minutes.clamp(15, 480)),
            preferred_start: Some(asked.start.clone()),
            max_suggestions: Some(3),
            need_room: Some(self.room),
            exclude_event_id: asked.without.clone(),
            ..Default::default()
        };
        self.waiting = true;
        self.clever = None;
        cx.call::<AiSchedule>(input, move |this, answer, _| {
            this.waiting = false;
            if this.wish == asked {
                this.clever = Some(answer);
            }
        });
        cx.notify();
    }

    /// The clock of the zone the event is in.
    fn clock(&self, cx: &Context<Self>) -> Clock {
        let mut clock = cx.clock().clone();
        clock.place(&self.wish.zone);
        clock
    }
    fn span(&self, start: &str, end: &str) -> Option<(Timestamp, Timestamp)> {
        Some((start.parse().ok()?, end.parse().ok()?))
    }

    pub(crate) fn draw_simple(&self, cx: &mut Context<Self>) -> Div {
        let words = |text: SharedString| div().py(px(4.)).says(text);
        let said = match &self.simple {
            None => self
                .waiting
                .then(|| words(cx.text("calendar.checkingTime"))),
            Some(Err(error)) => Some(words(cx.problem(error))),
            Some(Ok(answer)) if answer.state == "noCommonTime" => {
                Some(words(cx.text("calendar.noJointOpening")))
            }
            Some(Ok(answer)) => {
                let (start, end) = (answer.start.as_deref(), answer.end.as_deref());
                let span = self.span(start.unwrap_or_default(), end.unwrap_or_default());
                Some(match span {
                    None => words(cx.text("calendar.noAvailability")),
                    Some((start, end)) => {
                        let clock = self.clock(cx);
                        let say = |at: Timestamp| clock.time(at.as_millisecond());
                        let given = [("start", say(start).into()), ("end", say(end).into())];
                        let take = calm::act("use-time", cx.text("calendar.useTime"), cx)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(Taken {
                                    start,
                                    end,
                                    title: None,
                                    room: None,
                                });
                            }))
                            .named("use-time");
                        row()
                            .flex_wrap()
                            .gap_x(px(4.))
                            .says(cx.text_with("calendar.suggestedTime", &given))
                            .child(take)
                    }
                })
            }
        };
        let suggest = calm::act("suggest-time", cx.text("calendar.suggestTime"), cx)
            .loading(self.waiting)
            .on_click(cx.listener(|this, _, _, cx| this.suggest(cx)))
            .named("suggest-time");
        column().child(row().child(suggest)).children(said)
    }

    fn draw_slot(
        &self,
        at: usize,
        one: &Suggestion,
        title: Option<&String>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let paint = cx.paint();
        let (start, end) = self.span(&one.start, &one.end)?;
        let text = self
            .clock(cx)
            .span(start.as_millisecond(), end.as_millisecond());
        let room = one.room.as_ref().map(|room| {
            cx.text_with(
                "calendar.ai.roomRecommended",
                &[
                    ("name", room.name.as_str().into()),
                    (
                        "building",
                        room.building_name.as_deref().unwrap_or("").into(),
                    ),
                ],
            )
        });
        let (title, room_id) = (
            title.cloned(),
            one.room.as_ref().map(|room| room.id.clone()),
        );
        let says = column()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .text_size(px(12.))
            .line_height(px(16.))
            .child(div().font_weight(FontWeight::BOLD).says(text))
            .says(one.reason.clone())
            .children(room.map(|room| quiet(room, cx)));
        let take = calm::act(("use-slot", at), cx.text("calendar.ai.useSlot"), cx)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(Taken {
                    start,
                    end,
                    title: title.clone(),
                    room: room_id.clone(),
                });
            }))
            .named(format!("use-slot {at}"));
        Some(
            row()
                .flex_wrap()
                .gap(px(8.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .child(says)
                .child(take),
        )
    }
}

impl Render for Helper {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let found = match &self.clever {
            None => vec![],
            Some(Err(error)) => vec![quiet(cx.problem(error), cx)],
            Some(Ok(answer)) if answer.state == "noCommonTime" => {
                vec![quiet(cx.text("calendar.noJointOpening"), cx)]
            }
            Some(Ok(answer)) if answer.suggestions.is_empty() => {
                vec![quiet(cx.text("calendar.noAvailability"), cx)]
            }
            Some(Ok(answer)) => {
                let title = answer.draft.as_ref().and_then(|draft| draft.title.as_ref());
                let slots = answer.suggestions.iter().enumerate();
                slots
                    .filter_map(|(at, one)| self.draw_slot(at, one, title, cx))
                    .collect()
            }
        };
        let room = Checkbox::new("need-room")
            .checked(self.room)
            .label(cx.text("calendar.ai.needRoom"))
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.room = *on;
                cx.notify();
            }));
        column()
            .relative()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_tonal)
            .child(
                row()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(MEDIUM)
                    .child(star(16.))
                    .says(cx.text("calendar.ai.title")),
            )
            .child(calm::text("wish", &self.words, Look::Filled, window, cx))
            .child(div().relative().child(room).named("need-room"))
            .child(
                tonal(button("find-slots"), cx)
                    .w_full()
                    .loading(self.waiting)
                    .disabled(self.waiting)
                    .label(cx.text("calendar.ai.findSlots"))
                    .on_click(cx.listener(|this, _, _, cx| this.ask(cx)))
                    .named("find-slots"),
            )
            .children(found)
            .named("helper")
    }
}

impl Form {
    pub(crate) fn wish(&self, cx: &gpui::App) -> Wish {
        let times = self.times.read(cx);
        let slot = times.slot();
        let (guests, outside) = self.invited();
        let minutes = slot
            .range()
            .map_or(0, |(start, end)| i64::from(end - start));
        let own = self.own_calendar();
        let simple = self.event.is_none()
            && times.rule().is_none()
            && slot.first == slot.last
            && outside.is_empty()
            && guests.len() == 1
            && self.people().len() == 1
            && own.is_some_and(|one| one.primary);
        Wish {
            guests,
            date: slot.first.to_string(),
            start: slot.start.strftime("%H:%M").to_string(),
            minutes,
            zone: times.zone().to_owned(),
            without: self.event.as_ref().map(|(event, _)| event.id.clone()),
            simple,
        }
    }
    /// Takes the time that was suggested.
    pub(crate) fn take_help(
        &mut self,
        _: &Entity<Helper>,
        taken: &Taken,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zone = self.times.read(cx).time_zone(cx);
        let (start, end) = (zone.to_datetime(taken.start), zone.to_datetime(taken.end));
        let slot = crate::slot::Slot {
            first: start.date(),
            last: end.date(),
            start: start.time(),
            end: end.time(),
            all_day: false,
        };
        self.times
            .update(cx, |times, cx| times.choose(slot, window, cx));
        if let Some(title) = &taken.title
            && self.title.read(cx).value().trim().is_empty()
        {
            let title = title.clone();
            self.title
                .update(cx, |field, cx| field.set_value(title, window, cx));
        }
        if let Some(room) = &taken.room
            && !self.booked.contains(room)
        {
            self.booked.push(room.clone());
        }
        cx.notify();
    }
}
