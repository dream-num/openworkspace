//! Draws an event as it is read.

use crate::{
    calm::{self, LOW},
    details::{Details, Left},
    fields::{lead_text, reminder},
    model::{appointment_text, color, own_time_text, title_of, when_text},
    stage::MARGIN,
    words,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Focusable, FontWeight, Render, Role, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};
use jiff::{Timestamp, tz::TimeZone};
use ows_api::calendar::event_get::{Event, ScheduleChange};
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Route, Sides, When, Words, Workspace, open, open_link,
    parts::{
        Pressed, Worded, bare, button, column, failed, glyph, icon_button, row, small_button,
        symbol, tonal, waiting_rows,
    },
    who::{self, Card},
};

/// A part of the card with the icon that says what it is.
pub fn fact(icon: &str, body: impl IntoElement, cx: &App) -> Div {
    row()
        .items_start()
        .gap(px(24.))
        .py(px(8.))
        .ps(px(26.))
        .pe(px(24.))
        .child(
            symbol(icon)
                .size(px(20.))
                .flex_none()
                .text_color(cx.paint().on_surface_variant),
        )
        .child(div().flex_1().min_w_0().child(body))
}
/// The same beside something that is pressed or written in, whose middle the icon stands at.
fn control(icon: &str, body: impl IntoElement, cx: &App) -> Div {
    // As much higher as it is than the icon, half of it over that.
    fact(icon, div().my(px((LOW - 20.) / -2.)).child(body), cx)
}

/// When a change moved an event from or to, on the person's clock. The day is said once where it is the same.
fn range(span: &str, zone: &TimeZone) -> String {
    let part = |text: &str| match text.parse::<Timestamp>() {
        Ok(at) => zone.to_datetime(at).strftime("%Y-%m-%d %H:%M").to_string(),
        Err(_) => text.chars().take(16).collect::<String>().replace('T', " "),
    };
    let Some((from, to)) = span.split_once(" \u{2013} ") else {
        return part(span);
    };
    let (from, to) = (part(from), part(to));
    let same = to.len() > 10 && from.get(..10) == to.get(..10);
    format!("{from} \u{2013} {}", if same { &to[11..] } else { &to })
}

/// Who made an event, and behind a button every change of it, the last one first.
pub fn draw_history(
    event: &Event,
    open: bool,
    turn: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Option<Div> {
    let changes = event.schedule_changes.as_ref();
    let changes = changes.filter(|all| !all.is_empty())?;
    let paint = cx.paint();
    let clock = cx.clock();
    let created = |change: &ScheduleChange| change.fields.iter().any(|one| one == "created");
    let told = |at: usize, change: &ScheduleChange| {
        let id = if created(change) {
            "calendar.project.created"
        } else if change.from.is_some() || change.to.is_some() {
            "calendar.project.moved"
        } else {
            "calendar.project.changed"
        };
        let name = change.name.as_deref().unwrap_or(&change.by);
        let who = who::chip(("changed", at), Card::person(&change.by, name), 20., cx);
        let who = div().relative().along().min_w_0().child(who);
        who::told(id, "name", who.named(format!("changed {name}")), vec![], cx)
    };
    let line = || {
        row()
            .flex_wrap()
            .justify_between()
            .gap_x(px(12.))
            .gap_y(px(4.))
    };
    let creator = changes.iter().find(|change| created(change));
    let turned = if open { 0.5 } else { 0. };
    let chevron = symbol("keyboard_arrow_down").rotate(gpui::percentage(turned));
    let more = bare(small_button("history-more"), cx)
        .h(px(32.))
        .px(px(10.))
        .rounded_full()
        .aria_expanded(open)
        .child(
            row()
                .gap(px(4.))
                .text_size(px(13.))
                .says(cx.text("calendar.project.history"))
                .child(chevron.size(px(16.))),
        )
        .on_click(turn)
        .named("history-more");
    let head = line()
        .children(creator.map(|change| told(0, change)))
        .child(row().ms_auto().child(more));
    let list = open.then(|| {
        let entries = changes.iter().rev().enumerate().map(|(at, change)| {
            let when = change.at.parse::<Timestamp>().ok();
            let when = when.map(|at| clock.long(at.as_millisecond()));
            let from = change.from.as_ref().map(|from| range(from, &clock.zone));
            let to = change.to.as_ref().map(|to| range(to, &clock.zone));
            let spans = from
                .into_iter()
                .chain(to.map(|to| format!("\u{2192} {to}")));
            let small = |text: String| div().text_size(px(12.)).says(text);
            column()
                .py(px(8.))
                .gap(px(3.))
                .when(at > 0, |entry| {
                    entry.border_t_1().border_color(paint.outline_variant)
                })
                .child(line().child(told(at + 1, change)).children(when.map(small)))
                .children(spans.map(small))
        });
        let list = column().id("history-list").max_h(px(220.));
        list.overflow_y_scroll()
            .children(entries.collect::<Vec<_>>())
    });
    let body = column()
        .relative()
        .pt(px(8.))
        .border_t_1()
        .border_color(paint.outline_variant)
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(paint.on_surface_variant)
        .child(head)
        .children(list);
    Some(body.named("history"))
}

impl Details {
    fn draw_actions(&self, cx: &mut Context<Self>) -> Div {
        let event = self.event.ready();
        let it = &self.shown.it;
        let allowed = event.and_then(|event| event.guest_permissions.as_ref());
        let guest = event.filter(|event| !event.can_edit).and(allowed);
        let guest = guest.filter(|allowed| allowed.modify || allowed.invite);
        row()
            .justify_to_end()
            .gap(px(16.))
            .px(px(14.))
            .pt(px(14.))
            .pb(px(6.))
            .children(guest.map(|allowed| {
                let id = if allowed.modify {
                    "calendar.editEvent"
                } else {
                    "calendar.guestInvite"
                };
                icon_button("guest-changes", "edit", cx.text(id))
                    .on_click(cx.listener(|this, _, window, cx| this.ask_guest_changes(window, cx)))
                    .named("guest-changes")
            }))
            .children(event.filter(|_| it.can_edit).map(|event| {
                let event = event.clone();
                icon_button("edit", "edit", cx.text("calendar.editEvent"))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Left::Edit(Box::new(event.clone()), false));
                    }))
                    .named("edit")
            }))
            .children(it.can_edit.then(|| {
                icon_button("delete", "delete", cx.text("calendar.deleteEvent"))
                    .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx)))
                    .named("delete")
            }))
            .child(
                icon_button("close-details", "close", cx.text("calendar.close"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Left::Closed)))
                    .named("close-details"),
            )
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        let it = &self.shown.it;
        let own_time = own_time_text(&it.time, &self.shown.placed, cx);
        let repeats = it.recurring.then(|| cx.text("calendar.repeats"));
        let muted = |text: SharedString| div().text_color(cx.paint().on_surface_variant).says(text);
        let applied = it.applied.as_ref().filter(|applied| *applied != "exact");
        row()
            .items_start()
            .gap(px(24.))
            .ps(px(28.))
            .pe(px(24.))
            .pb(px(22.))
            .child(
                div()
                    .mt(px(7.))
                    .size(px(14.))
                    .flex_none()
                    .rounded(px(4.))
                    .bg(color(&it.color)),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(14.))
                    .child(
                        div()
                            .relative()
                            .text_size(px(22.))
                            .line_height(px(28.))
                            .says(title_of(it, cx))
                            .named("details-title"),
                    )
                    .child(
                        muted(when_text(&self.shown.placed, cx.clock()).into())
                            .relative()
                            .named("details-when"),
                    )
                    .children(own_time.map(|text| muted(text).relative().named("details-own-time")))
                    .children(repeats.map(|text| {
                        row()
                            .relative()
                            .gap(px(4.))
                            .text_color(cx.paint().on_surface_variant)
                            .child(symbol("repeat").size(px(14.)).flex_none())
                            .says(text)
                            .named("details-repeats")
                    }))
                    .children(
                        applied
                            .map(|applied| muted(cx.text(&format!("calendar.applied.{applied}")))),
                    ),
            )
    }

    /// Two times for one occurrence, ours and Google's, and which one stays.
    fn draw_clash(&self, cx: &mut Context<Self>) -> Option<Div> {
        let clash = self.clash.as_ref()?;
        let paint = cx.paint();
        let body = if clash.pending == Some(true) {
            column().says(cx.text("calendar.coex.timePending"))
        } else {
            let say = |start: &Option<String>, end: &Option<String>| {
                let (start, end) = (start.as_deref()?, end.as_deref()?);
                appointment_text(start, end, cx.clock())
            };
            let say =
                |start: &Option<String>, end: &Option<String>| say(start, end).unwrap_or_default();
            let line = |name: &'static str, text: String, id: &str| {
                row()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().says(text))
                    .child(
                        small_button(name)
                            .worded(cx.text(id))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let keep = if name == "keep-ours" { "ows" } else { "google" };
                                this.keep_time(keep, window, cx);
                            }))
                            .named(name),
                    )
            };
            column()
                .gap(px(12.))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .says(cx.text("calendar.coex.chooseTime")),
                )
                .child(line(
                    "keep-ours",
                    say(&clash.ows_start, &clash.ows_end),
                    "calendar.coex.keepOws",
                ))
                .child(line(
                    "keep-google",
                    say(&clash.google_start, &clash.google_end),
                    "calendar.coex.keepGoogle",
                ))
                .children(self.clash_note.clone())
        };
        Some(
            body.relative()
                .mx(px(16.))
                .my(px(8.))
                .p(px(16.))
                .rounded(px(16.))
                .bg(paint.surface)
                .named("clash"),
        )
    }

    /// Offers a video meeting where the event has none.
    fn draw_add_meeting(&self, event: &Event, cx: &mut Context<Self>) -> Option<Div> {
        let may = self.shown.it.can_edit && Workspace::of(cx).has("meet");
        let event = (may && self.meeting().is_none()).then(|| event.clone())?;
        let label = row()
            .gap(px(7.))
            .text_size(px(13.))
            .child(symbol("videocam").size(px(18.)))
            .says(cx.text("calendar.meet.add"));
        let add = bare(button("add-meeting"), cx)
            .px(px(12.))
            .child(label)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(Left::Edit(Box::new(event.clone()), true));
            }))
            .named("add-meeting");
        Some(row().pt(px(4.)).pb(px(8.)).child(add))
    }
    /// Gives it a row of its own on the project's timeline, or puts it back among the others.
    fn draw_featured(&self, cx: &mut Context<Self>) -> Option<Div> {
        let label = match self.featured? {
            true => "calendar.project.unpin",
            false => "calendar.project.pin",
        };
        let turn = bare(button("featured"), cx)
            .px(px(12.))
            .child(div().text_size(px(13.)).says(cx.text(label)))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Left::Featured)))
            .named("featured");
        Some(row().py(px(4.)).child(turn))
    }
    fn draw_meeting(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.meeting()?;
        let code = match &self.code {
            None => return Some(fact("videocam", cx.text("calendar.meetingLoading"), cx)),
            Some(Err(())) => {
                return Some(fact("videocam", cx.text("calendar.meetingUnavailable"), cx));
            }
            Some(Ok(code)) => code.clone(),
        };
        let join = tonal(button("join"), cx)
            .icon(glyph("videocam").size(px(18.)))
            .label(cx.text("calendar.openMeeting"))
            .on_click(cx.listener(|this, _, window, cx| this.join(window, cx)))
            .named("join");
        let body = column()
            .gap(px(4.))
            .child(row().child(join))
            .child(div().text_color(cx.paint().on_surface_variant).says(code))
            .children(self.summaries.draw(|this| &mut this.summaries, cx));
        Some(fact("videocam", body, cx))
    }

    fn draw_brief(&self, cx: &mut Context<Self>) -> Option<Div> {
        if let Some(brief) = &self.brief {
            if let Some(file) = &brief.file {
                let route = Route::of(["file", file.as_str()]);
                let link = Button::new("brief")
                    .link()
                    .small()
                    .label(cx.text("calendar.privateMeetingBrief"))
                    .on_click(move |_, window, cx| open(route.clone(), window, cx))
                    .named("brief");
                return Some(control("attach_file", row().child(link), cx));
            }
            let points = brief.points.as_deref().unwrap_or_default();
            if !points.is_empty() {
                let points: Vec<_> = points
                    .iter()
                    .enumerate()
                    .map(|(at, point)| {
                        let link = format!("#{}", point.route);
                        div()
                            .id(("point", at))
                            .aria_label(point.text.clone())
                            .pressed(cx.paint().focus_ring)
                            .text_color(cx.paint().primary)
                            .says(point.text.clone())
                            .on_click(move |_, window, cx| open_link(&link, window, cx))
                    })
                    .collect();
                let head = div()
                    .font_weight(MEDIUM)
                    .says(cx.text("calendar.privateMeetingBrief"));
                let body = column().gap(px(4.)).child(head).children(points);
                return Some(fact("attach_file", body, cx));
            }
        }
        let prep = self
            .prep
            .as_ref()
            .filter(|prep| prep.allowed && self.may_prepare())?;
        if prep.enabled {
            let said = div().relative().says(cx.text("calendar.prep.enabled"));
            return Some(fact("attach_file", said.named("prepared"), cx));
        }
        let prepare = small_button("prepare")
            .worded(cx.text("calendar.prep.enable"))
            .on_click(cx.listener(|this, _, window, cx| this.prepare(window, cx)))
            .named("prepare");
        Some(control("attach_file", row().child(prepare), cx))
    }

    fn draw_body(&self, event: &Event, window: &Window, cx: &mut Context<Self>) -> Div {
        let it = &self.shown.it;
        let kind = event.event_kind.as_ref().filter(|kind| *kind != "default");
        let kind = kind.map(|kind| {
            let mut said = vec![cx.text(&format!("calendar.eventKind.{kind}")).to_string()];
            if event.auto_decline == Some(true) {
                said.push(cx.text("calendar.eventKind.autoDeclineShort").to_string());
            }
            fact("calendar_month", said.join(" · "), cx)
        });
        let mail = event.mail_source.as_ref().map(|source| {
            let given = [("subject", source.subject.as_str().into())];
            let body = column()
                .says(cx.text_with("calendar.mail.provenance", &given))
                .children(Workspace::of(cx).has("mail").then(|| {
                    row().child(
                        Button::new("to-mail")
                            .link()
                            .small()
                            .label(cx.text("calendar.mail.openInMail"))
                            .on_click(|_, window, cx| open(Route::of(["mail"]), window, cx))
                            .named("to-mail"),
                    )
                }));
            fact("mail", body, cx)
        });
        let conference = it.conference_url.clone().map(|address| {
            let link = small_button("conference")
                .worded(cx.text("calendar.coex.joinGoogle"))
                .on_click(move |_, window, cx| open_link(&address, window, cx))
                .named("conference");
            control("videocam", row().child(link), cx)
        });
        let words = event
            .description
            .as_ref()
            .filter(|text| !text.trim().is_empty());
        let words = words.map(|text| {
            let body = match &event.description_lines {
                Some(lines) => {
                    let lines: Vec<_> = lines.iter().map(crate::marks::alike).collect();
                    words::draw("words", &lines, cx)
                }
                None => words::draw("words", &crate::marks::lines(text), cx),
            };
            fact(
                "format_align_left",
                body.relative().named("details-words"),
                cx,
            )
        });
        let files: Vec<_> = self
            .files()
            .into_iter()
            .enumerate()
            .map(|(at, id)| {
                let route = Route::of(["file", id.as_str()]);
                Button::new(("open-file", at))
                    .link()
                    .h(px(20.))
                    .label(cx.text("calendar.openAttachment"))
                    .on_click(move |_, window, cx| open(route.clone(), window, cx))
                    .named(format!("open-file {at}"))
            })
            .collect();
        let files = (!files.is_empty()).then(|| {
            let files = column().items_to_start().pt(px(4.)).children(files);
            fact("attach_file", files, cx)
        });
        let remind = (event.reminder_minutes.is_some() || it.can_edit) && it.hidden != Some(true);
        let remind = remind.then(|| {
            let this = cx.entity();
            let field = reminder(
                false,
                self.reminder,
                self.own_reminder,
                &self.minutes,
                move |lead, window, cx| {
                    this.update(cx, |this, cx| this.choose_reminder(lead, window, cx));
                },
                window,
                cx,
            );
            let save = self.own_reminder.then(|| {
                calm::act("save-reminder", cx.text("calendar.reminder.save"), cx)
                    .on_click(cx.listener(|this, _, window, cx| this.save_own_reminder(window, cx)))
                    .named("save-reminder")
            });
            // As high as its field with the room of a part around it, and the icon beside the field's middle.
            let body = div().my(px(-8.)).child(field.children(save));
            fact("notifications", body, cx).my(px(8.))
        });
        let turn = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.telling = !this.telling;
            cx.notify();
        });
        let history = draw_history(event, self.telling, turn, cx);
        let place = it.location.clone().filter(|place| !place.is_empty());
        let place = place.map(|place| {
            let place = div().relative().says(place).named("details-place");
            fact("corporate_fare", place, cx)
        });
        column()
            .children(self.draw_add_meeting(event, cx))
            .children(self.draw_featured(cx))
            .children(history.map(|history| history.mt(px(12.)).mx(px(16.))))
            .children(remind)
            .children(self.draw_brief(cx))
            .children(self.draw_meeting(cx))
            .children(place)
            .children(kind)
            .children(self.draw_rooms(event, cx))
            .children(mail)
            .children(conference)
            .children(words)
            .children(self.draw_guests(event, cx))
            .children(files)
            .child(self.draw_counts(cx))
    }

    fn draw_counts(&self, cx: &Context<Self>) -> Div {
        let it = &self.shown.it;
        let calendar = if it.invited == Some(true) {
            cx.text("calendar.invited")
        } else {
            self.calendar
                .clone()
                .unwrap_or_else(|| it.calendar.clone().into())
        };
        let busy = cx.text(if it.busy {
            "calendar.busy"
        } else {
            "calendar.free"
        });
        let seen = cx.text(&format!("calendar.visibility.{}", it.visibility));
        let mut said = vec![busy.to_string(), seen.to_string()];
        if let Some(minutes) = self.reminder.filter(|_| !it.can_edit) {
            said.push(lead_text(minutes, cx).to_string());
        }
        column()
            .child(fact("calendar_month", calendar, cx))
            .child(fact("lock", said.join(" · "), cx))
    }
}

impl Render for Details {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let body: AnyElement = match &self.event {
            Loaded::Waiting => column()
                .child(div().px(px(26.)).child(waiting_rows(3)))
                .child(self.draw_counts(cx))
                .into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window, cx| this.retry(window, cx));
                let error = failed(error, again, cx);
                column()
                    .child(div().px(px(26.)).child(error))
                    .child(self.draw_counts(cx))
                    .into_any_element()
            }
            Loaded::Ready(event) => {
                let event = event.clone();
                self.draw_body(&event, window, cx).into_any_element()
            }
        };
        // Longer than the window it moves inside of the card.
        let most = ows_ui::frame::inner(window).size.height - px(2. * MARGIN);
        let label: SharedString = title_of(&self.shown.it, cx);
        column()
            .id("details")
            .role(Role::Dialog)
            .aria_label(label)
            .key_context("Details")
            .track_focus(&self.focus_handle(cx))
            .relative()
            .max_h(most)
            .text_size(px(14.))
            .line_height(px(20.))
            .when(self.marked, |card| {
                card.border_2().rounded(px(28.)).border_color(paint.primary)
            })
            .child(self.draw_actions(cx).flex_none())
            .child(
                column()
                    .relative()
                    .min_h_0()
                    .child(
                        column()
                            .id("details-body")
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px(px(8.))
                            .pb(px(if self.shown.it.invited == Some(true) {
                                8.
                            } else {
                                24.
                            }))
                            .child(self.draw_head(cx))
                            .children(self.draw_clash(cx))
                            .child(body),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .children(self.draw_answer(cx).map(|answer| answer.flex_none()))
            .named("details")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::Offset;

    #[test]
    fn a_change_says_its_day_once() {
        let zone = TimeZone::fixed(Offset::constant(9));
        let say = |span: &str| range(span, &zone);
        assert_eq!(
            say("2026-12-26T15:00:00Z \u{2013} 2026-12-26T16:00:00Z"),
            "2026-12-27 00:00 \u{2013} 01:00"
        );
        assert_eq!(
            say("2026-12-26T14:00:00Z \u{2013} 2026-12-26T16:00:00Z"),
            "2026-12-26 23:00 \u{2013} 2026-12-27 01:00"
        );
        assert_eq!(
            say("2026-12-26 \u{2013} 2026-12-28"),
            "2026-12-26 \u{2013} 2026-12-28"
        );
    }
}
