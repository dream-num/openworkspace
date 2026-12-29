//! The person's own day of notifications: what interrupted them, what waited in the list, and how to make it quieter.
//! The page's is `modules/notifications/client/StatisticsWidget.tsx`.

mod parts;

use super::{TOLD, drawn, each_minute};
use gpui::{
    App, Context, IntoElement, Render, SharedString, Subscription, Task, Window, div, prelude::*,
};
use jiff::{Timestamp, tz::TimeZone};
use ows_api::notifications::{
    AttentionMutekind, AttentionMutekindInput, AttentionPreferencesUpdate,
    AttentionPreferencesUpdateInput, AttentionSummary, AttentionSummaryInput,
    AttentionSummaryOutput as Day,
    attention_summary::{App as OfApp, Hour, Suggestion},
};
use ows_ui::{
    Calls, Loaded, Route, Sides, When, Words,
    desk::{Frame, Size, Tile, body, problem, u, waits},
    parts::{column, toast_problem, toast_with},
};

pub struct Statistics {
    frame: Frame,
    day: Loaded<Day>,
    /// The hour it was read in: the workspace counts by the hour in the person's zone, so what was read an hour ago is
    /// another day's, or misses this hour.
    turn: i64,
    busy: bool,
    _heard: Option<(Subscription, Task<()>)>,
}

impl Tile for Statistics {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            frame,
            day: Loaded::Waiting,
            turn: 0,
            busy: false,
            _heard: None,
        };
        if frame.sample {
            this.day = Loaded::Ready(sample());
        } else {
            let minute = each_minute(
                |this: &mut Self, cx| {
                    if this.turn != hour_now(cx) {
                        this.read(cx);
                    }
                    cx.notify();
                },
                cx,
            );
            this._heard = Some((cx.follow(TOLD, Self::read), minute));
            this.read(cx);
        }
        this
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, _: &mut Context<Self>) {
        self.frame = frame;
    }
    fn is_empty(&self) -> bool {
        self.day.ready().is_some_and(|day| day.total == 0)
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

/// Hours since 1970, for whether another one began.
fn hour_now(cx: &App) -> i64 {
    cx.clock().now().timestamp().as_second().div_euclid(3600)
}
/// The hour of a day in a zone.
fn hour_in(zone: &str, at: Timestamp) -> i64 {
    let zone = TimeZone::get(zone).unwrap_or(TimeZone::UTC);
    at.to_zoned_datetime(zone).hour().into()
}
/// A day as it often is: quiet at night, busy around ten and three.
fn sample() -> Day {
    let all = [
        0, 0, 0, 0, 0, 0, 0, 1, 3, 6, 7, 4, 2, 3, 6, 7, 5, 3, 0, 0, 0, 0, 0, 0,
    ];
    let hours = all.into_iter().enumerate().map(|(hour, all)| {
        let interrupted = match hour {
            10 => 2,
            9 | 11 | 14 | 15 => 1,
            _ => 0,
        };
        Hour {
            hour: hour as i64,
            interrupted,
            quiet: all - interrupted,
        }
    });
    let apps = [
        ("calendar", 3, 5),
        ("chat", 3, 14),
        ("drive", 0, 11),
        ("mail", 0, 8),
        ("todos", 0, 3),
    ];
    Day {
        total: 47,
        interrupted: 6,
        quiet: 41,
        hours: hours.collect(),
        apps: (apps.into_iter())
            .map(|(app, interrupted, quiet)| OfApp {
                app: app.into(),
                interrupted,
                quiet,
            })
            .collect(),
        suggestion: Some(Suggestion {
            kind: "chat.direct".into(),
            app: "chat".into(),
            interrupted: 3,
            ignored: 3,
        }),
        ..Default::default()
    }
}
/// How high a bar is of the highest, and which part of it interrupted. Few of a day are not drawn as if they were many.
fn bar(of: &Hour, day: &Day) -> (f32, f32) {
    let count = of.interrupted + of.quiet;
    let most = day.hours.iter().map(|of| of.interrupted + of.quiet).max();
    let most = most.unwrap_or(0).max(4);
    (count as f32 / most as f32, share(of.interrupted, count))
}
fn share(part: i64, all: i64) -> f32 {
    if all == 0 {
        0.
    } else {
        part as f32 / all as f32
    }
}
fn list() -> Route {
    Route::of(["notifications"])
}

impl Statistics {
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn = hour_now(cx);
        let input = AttentionSummaryInput::default();
        cx.read::<AttentionSummary>("desk", input, |this, answer, cx| {
            this.day.take(answer);
            cx.notify();
        });
    }
    /// One kind only goes to the list from now on.
    fn silence(
        &mut self,
        kind: String,
        name: SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy || self.frame.sample {
            return;
        }
        self.busy = true;
        let input = AttentionMutekindInput {
            kind: kind.clone(),
            item_id: None,
        };
        cx.call_in::<AttentionMutekind>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            cx.notify();
            let muted = match answer {
                Ok(answer) => answer.muted_kinds,
                Err(error) => return toast_problem(&error, window, cx),
            };
            if let Some(day) = this.day.ready_mut() {
                day.suggestion = None;
            }
            let before: Vec<String> = muted.into_iter().filter(|one| *one != kind).collect();
            let said = cx.text_with(
                "notices.desk.day.silenced",
                &[("kind", name.as_ref().into())],
            );
            let this = cx.weak_entity();
            let undo = move |window: &mut Window, cx: &mut App| {
                let before = before.clone();
                let _ = this.update(cx, |this, cx| this.unsilence(before, window, cx));
            };
            toast_with(said, cx.text("notices.attention.undo"), undo, window, cx);
        });
        cx.notify();
    }
    fn unsilence(&mut self, before: Vec<String>, window: &Window, cx: &mut Context<Self>) {
        let input = AttentionPreferencesUpdateInput {
            muted_kinds: Some(before),
            ..Default::default()
        };
        cx.call_in::<AttentionPreferencesUpdate>(window, input, |this, answer, window, cx| {
            if let Err(error) = answer {
                toast_problem(&error, window, cx);
            }
            this.read(cx);
        });
    }
}

impl Render for Statistics {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame;
        let tints = frame.tints(cx);
        let widget = body(&frame, &tints, false);
        let day = match &self.day {
            Loaded::Ready(day) => day.clone(),
            Loaded::Waiting => return widget.child(waits(cx)),
            Loaded::Failed(_) => {
                return widget.child(problem(
                    &frame,
                    cx.listener(|this, _, _, cx| {
                        this.day = Loaded::Waiting;
                        this.read(cx);
                        cx.notify();
                    }),
                    cx,
                ));
            }
        };
        let now = if frame.sample {
            17
        } else {
            hour_in(&day.time_zone, cx.clock().now().timestamp())
        };
        let compact = frame.compact;
        let content = match frame.size {
            Size::Icon => self.icon(&day, &tints, cx),
            Size::Small => column()
                .flex_1()
                .min_h_0()
                .gap(u(14.))
                .child(self.said(&day, &tints, cx))
                .child(self.hours(&day, now, &tints, cx))
                .into_any_element(),
            Size::Medium => {
                let side = column()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap(u(if compact { 8. } else { 14. }))
                    .child(self.said(&day, &tints, cx))
                    .child(self.hours(&day, now, &tints, cx));
                let most = if compact { 5 } else { 4 };
                let apps = self.apps(&day, most, compact, &tints, window, cx);
                if compact {
                    let whole = column().flex_1().min_h_0().gap(u(6.));
                    whole.child(side).child(apps.justify_between())
                } else {
                    div()
                        .along()
                        .flex_1()
                        .min_h_0()
                        .gap(u(36.))
                        .child(side)
                        .child(apps.w(u(240.)).my(u(-2.)).justify_between())
                }
                .into_any_element()
            }
            Size::Large | Size::Xlarge => {
                let most = match (compact, day.suggestion.is_some()) {
                    (true, true) => 3,
                    (true, false) => 4,
                    (false, true) => 5,
                    (false, false) => 6,
                };
                let side = column()
                    .min_w_0()
                    .min_h_0()
                    .gap(u(14.))
                    .child(self.said(&day, &tints, cx))
                    .child(self.hours(&day, now, &tints, cx))
                    .when(!compact, |side| side.child(self.key(&tints, cx)));
                let apps = self.apps(&day, most, false, &tints, window, cx).gap(u(6.));
                let tip = (day.suggestion.as_ref()).map(|of| self.tip(of, &tints, cx));
                let whole = column().flex_1().min_h_0();
                if compact {
                    whole
                        .gap(u(12.))
                        .child(side.flex_1())
                        .child(apps)
                        .children(tip)
                } else {
                    // The two columns of the page: 1.15 parts and 1.
                    let room = frame.room().0 - 40.;
                    whole
                        .gap(u(18.))
                        .child(
                            div()
                                .along()
                                .flex_1()
                                .min_h_0()
                                .gap(u(40.))
                                .child(side.flex_none().w(u(room * 1.15 / 2.15)))
                                .child(apps.w(u(room / 2.15))),
                        )
                        .children(tip)
                }
                .into_any_element()
            }
        };
        widget.child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_a_part_of_the_fullest_hour() {
        let hour = |interrupted, quiet| Hour {
            hour: 0,
            interrupted,
            quiet,
        };
        let day = |hours| Day {
            hours,
            ..Default::default()
        };
        let busy = day(vec![hour(2, 6), hour(1, 1), hour(0, 0)]);
        assert_eq!(bar(&busy.hours[0], &busy), (1., 0.25));
        assert_eq!(bar(&busy.hours[1], &busy), (0.25, 0.5));
        assert_eq!(bar(&busy.hours[2], &busy), (0., 0.));
        // One in an hour is no full bar on a quiet day.
        let quiet = day(vec![hour(1, 0)]);
        assert_eq!(bar(&quiet.hours[0], &quiet), (0.25, 1.));
    }
    #[test]
    fn the_sample_adds_up() {
        let day = sample();
        let loud: i64 = day.hours.iter().map(|of| of.interrupted).sum();
        let quiet: i64 = day.hours.iter().map(|of| of.quiet).sum();
        assert_eq!((loud, quiet), (day.interrupted, day.quiet));
        let of_apps =
            (day.apps.iter()).fold((0, 0), |sum, of| (sum.0 + of.interrupted, sum.1 + of.quiet));
        assert_eq!(of_apps, (day.interrupted, day.quiet));
        assert_eq!(day.total, loud + quiet);
    }
    #[test]
    fn the_hour_is_the_one_of_the_persons_zone() {
        let at: Timestamp = "2026-12-25T23:30:00Z".parse().unwrap();
        assert_eq!(hour_in("Asia/Shanghai", at), 7);
        assert_eq!(hour_in("UTC", at), 23);
        assert_eq!(hour_in("Nowhere/Known", at), 23);
    }
}
