//! A report that is written each week: its day and hour, kept as a flow that somebody has to publish.

use gpui::{App, Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use gpui_component::Disableable;
use jiff::civil::{Time, Weekday};
use ows_api::{Capability, Value, projects::ProjectReportGenerate};
use ows_client::Api;
use ows_ui::{
    Calls, Named, Paints, When, Words,
    fields::tick,
    parts::{column, quiet, row},
    pick::choice_line,
};
use serde_json::json;

use crate::{
    fold::{act, fold, way, wrong},
    goal::{Goal, zone_name},
    intake::{draft_flow, first_of, studio},
    work::label,
};

/// The days of a week as a schedule counts them, from Monday on.
const DAYS: [(i8, Weekday); 7] = [
    (1, Weekday::Monday),
    (2, Weekday::Tuesday),
    (3, Weekday::Wednesday),
    (4, Weekday::Thursday),
    (5, Weekday::Friday),
    (6, Weekday::Saturday),
    (0, Weekday::Sunday),
];
/// Friday at three in the afternoon.
const FIRST: (i8, i8) = (5, 15);

pub struct Weekly {
    goal: Entity<Goal>,
    assists: bool,
    shown: bool,
    day: i8,
    hour: i8,
    /// Whether the model writes it.
    models: bool,
    flow: Option<String>,
    busy: bool,
    error: Option<SharedString>,
}
/// What the flow is: when it runs, and the report it asks for.
fn flow_of(project: &str, title: &str, zone: &str, (day, hour): (i8, i8), models: bool) -> Value {
    let call = format!("{}:1@default", ProjectReportGenerate::ID);
    let work = json!({ "progress": { "call": call, "with": {
        "projectId": project, "format": "doc", "purpose": "progress", "weekly": true,
        "useModel": models,
    } } });
    let more = json!({ "schedule": { "timeZone": zone } });
    let schedule = json!({ "cron": format!("0 {hour} * * {day}") });
    draft_flow("weekly", title, more, schedule, work)
}
impl Weekly {
    pub fn new(goal: Entity<Goal>, assists: bool) -> Self {
        Self {
            goal,
            assists,
            shown: false,
            day: FIRST.0,
            hour: FIRST.1,
            models: false,
            flow: None,
            busy: false,
            error: None,
        }
    }
    pub fn assist(&mut self, assists: bool, cx: &mut Context<Self>) {
        self.assists = assists;
        cx.notify();
    }
    fn draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.goal.read(cx).ready().filter(|_| !self.busy) else {
            return;
        };
        let weekly = cx.text("projects.updates.weekly");
        let title = format!("{} \u{b7} {weekly}", first_of(&record.title, 80));
        let zone = zone_name(cx).unwrap_or_else(|| "Etc/UTC".into());
        let models = self.assists && self.models;
        let flow = flow_of(&record.id, &title, &zone, (self.day, self.hour), models);
        (self.busy, self.error) = (true, None);
        cx.notify();
        let make = move |api: Api| api.call_value("automation.flow.create", &flow);
        cx.work_in(window, make, |this, answer, _, cx| {
            this.busy = false;
            match answer {
                Ok(made) => this.flow = made["id"].as_str().map(str::to_owned),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
}
impl Render for Weekly {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dates = cx.text("projects.plan.dates");
        let words = format!("{dates} \u{b7} {}", cx.text("projects.updates.weekly"));
        let this = cx.entity();
        let turn = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.shown = !this.shown;
                cx.notify();
            });
        };
        let line = fold("weekly-dates", words, self.shown, turn, cx)
            .text_color(cx.paint().primary)
            .named("weekly-dates");
        if !self.shown {
            return column().child(line);
        }
        let holds = self.busy || self.flow.is_some();
        let days = DAYS.map(|(day, name)| (day, cx.clock().weekday_name(name).into(), false));
        let hours = (0..24i8).map(|hour| {
            let time = Time::constant(hour, 0, 0, 0);
            (hour, SharedString::from(cx.clock().time_as(time)), false)
        });
        let of = cx.entity();
        let set_day = move |day: i8, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                this.day = day;
                cx.notify();
            });
        };
        let of = cx.entity();
        let set_hour = move |hour: i8, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                this.hour = hour;
                cx.notify();
            });
        };
        let day = choice_line(
            "weekly-day",
            label("due", cx),
            &self.day,
            days.into(),
            holds,
            set_day,
        );
        let timing = cx.text("projects.plan.timing");
        let hours = hours.collect();
        let hour = choice_line("weekly-hour", timing, &self.hour, hours, holds, set_hour);
        let of = cx.entity();
        let models = self.assists.then(|| {
            let words = cx.text("projects.head.manual");
            tick(
                "weekly-model",
                words,
                self.models,
                holds,
                move |on, _, cx| {
                    of.update(cx, |this, cx| {
                        this.models = on;
                        cx.notify();
                    });
                },
            )
        });
        let end = match &self.flow {
            Some(id) => {
                let words = cx.text("projects.panel.studio");
                row().child(way("weekly-studio", words, studio(id), cx))
            }
            None => {
                let make = act("weekly-flow", cx.text("projects.updates.flow"), cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.draft(window, cx)));
                row().child(make.named("weekly-flow"))
            }
        };
        column()
            .gap(px(10.))
            .child(line)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(div().w(px(120.)).child(day))
                    .child(div().w(px(120.)).child(hour))
                    .child(quiet(zone_name(cx).unwrap_or_default(), cx)),
            )
            .children(models)
            .child(end)
            .children(self.error.clone().map(|words| wrong(words, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flow_runs_at_the_chosen_hour_of_the_week() {
        let flow = flow_of("p", "Launch \u{b7} Weekly", "Asia/Shanghai", FIRST, false);
        let of = |part: &str| {
            flow["definition"]
                .pointer(part)
                .cloned()
                .unwrap_or_default()
        };
        assert_eq!(of("/schedule/cron"), "0 15 * * 5");
        assert_eq!(of("/document/metadata/schedule/timeZone"), "Asia/Shanghai");
        assert_eq!(of("/do/0/progress/with/projectId"), "p");
        assert_eq!(of("/do/0/progress/with/useModel"), false);
    }
}
