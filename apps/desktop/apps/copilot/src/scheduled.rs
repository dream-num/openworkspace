//! What the assistant does again and again: the actions the person planned, the brief before a meeting, and the daily
//! report to a colleague.

use crate::{
    plan::{Ends, Plan},
    setting::{WIDE, card, says, settings, tick, title, under},
};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, Role, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::Disableable;
use jiff::civil::Time;
use ows_api::{
    automation::{
        FlowDelete, FlowDeleteInput, FlowTurnoff, FlowTurnoffInput, FlowTurnon, FlowTurnonInput,
        SchedulePreviewOutput,
    },
    copilot::{
        DailyreportConfirm, DailyreportConfirmInput, DailyreportGet, DailyreportGetInput,
        DailyreportGetOutput, DailyreportRevoke, DailyreportRevokeInput, MeetingprepConfigure,
        MeetingprepConfigureInput, MeetingprepFormat, MeetingprepFormatInput, MeetingprepSettings,
        MeetingprepSettingsInput, MeetingprepSettingsOutput, ScheduleList, ScheduleListInput,
        ScheduleListOutput, schedule_list::Action,
    },
};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, When, Words,
    board::{Board, Body, Reading, Sheet, press, press_first, reading},
    cards::{Tone, note, state},
    form::{Choice, Form, Given},
    open,
    parts::{Ask, Waits, column, confirm, glyph, quiet, row, symbol, toast},
    pick::Someone,
};
use std::sync::Arc;

#[derive(Default)]
pub struct Scheduled {
    /// The form of a new action, while it is filled in.
    plan: Option<Entity<Plan>>,
}

pub struct Planned {
    list: ScheduleListOutput,
    /// None where the workspace does not offer them, such as to a guest.
    meetings: Option<MeetingprepSettingsOutput>,
    report: Option<DailyreportGetOutput>,
}

pub const TOOLS: [(&str, &str); 4] = [
    ("drive", "drive.file.list"),
    ("chat", "chat.message.list"),
    ("calendar", "calendar.event.list"),
    ("todos", "todos.item.list"),
];

/// The states of a run that have a name.
const RUNS: [&str; 8] = [
    "queued",
    "running",
    "waiting",
    "retrying",
    "done",
    "failed",
    "cancelled",
    "suppressed",
];

/// The rule of cron a preset stands for.
pub fn cron_of(recurrence: &str, time: &str, weekday: &str, day: &str) -> String {
    let (hour, minute) = time.split_once(':').unwrap_or(("9", "0"));
    let number = |text: &str| text.parse::<u8>().unwrap_or_default();
    let (hour, minute) = (number(hour), number(minute));
    match recurrence {
        "daily" => format!("{minute} {hour} * * *"),
        "weekly" => format!("{minute} {hour} * * {weekday}"),
        "monthly" => format!("{minute} {hour} {day} * *"),
        _ => format!("{minute} {hour} * * 1-5"),
    }
}
/// The same of a form that is filled in, which may hold a rule of its own.
pub fn cron(given: &Given) -> String {
    let [recurrence, time, weekday, day] =
        ["recurrence", "time", "weekday", "day"].map(|name| given.text(name));
    match recurrence.as_str() {
        "custom" => given.text("cron"),
        _ => cron_of(&recurrence, &time, &weekday, &day),
    }
}

/// A rule as a person says it, where it is one of the presets.
fn rhythm(rule: &str, cx: &App) -> String {
    let parts: Vec<_> = rule.split(' ').collect();
    let [minute, hour, day, "*", weekday] = parts[..] else {
        return rule.into();
    };
    let time = format!("{hour}:{minute}");
    let Ok(time) = jiff::fmt::strtime::parse("%H:%M", time).and_then(|time| time.to_time()) else {
        return rule.into();
    };
    let named = |id: &str| cx.text(&format!("copilot.scheduled.{id}")).to_string();
    let number = |text: &str| text.parse::<u8>().is_ok();
    let when = match (day, weekday) {
        ("*", "*") => named("preset.daily"),
        ("*", "1-5") => named("preset.weekdays"),
        ("*", day) if number(day) => named(&format!("day.{day}")),
        (day, "*") if number(day) => format!("{} {day}", named("dayOfMonth")),
        _ => return rule.into(),
    };
    format!("{when} {}", cx.clock().time_as(time))
}

/// How far the times lie apart that something can be planned for, in minutes.
pub const HALF: usize = 30;

/// The times of a day that lie `step` minutes apart, and the time that is set where it is another.
pub fn times(set: &str, step: usize, cx: &App) -> Vec<Choice> {
    let clock = cx.clock();
    let mut times: Vec<_> = (0..24 * 60)
        .step_by(step)
        .map(|at: i32| Time::constant((at / 60) as i8, (at % 60) as i8, 0, 0))
        .collect();
    if let Ok(set) = set.parse::<Time>()
        && !times.contains(&set)
    {
        times.push(set);
        times.sort();
    }
    let choice = |time: Time| (time.strftime("%H:%M").to_string(), clock.time_as(time));
    times.into_iter().map(|time| choice(time).into()).collect()
}
/// The time zones there are, the one that is set first.
pub fn zones(set: &str) -> Vec<Choice> {
    let zones = jiff::tz::db().available().map(|zone| zone.to_string());
    let others = zones.filter(|zone| zone != set);
    let zones = std::iter::once(set.to_owned()).chain(others);
    zones.map(|zone| (zone.clone(), zone).into()).collect()
}
pub fn zone_here(cx: &App) -> String {
    let now = cx.clock().now();
    now.time_zone().iana_name().unwrap_or("UTC").to_owned()
}

/// A time as the calendar says it, in the time zone it is meant in: `2027-01-04T09:00`.
fn local(text: &str, cx: &App) -> String {
    let time = text.parse::<jiff::civil::DateTime>();
    time.map_or(text.to_owned(), |time| {
        let clock = cx.clock();
        format!(
            "{} {}",
            clock.day_of(time.date()),
            clock.time_as(time.time())
        )
    })
}

/// The next times of a rule, and those that a change of the clock leaves out.
pub fn runs(preview: &SchedulePreviewOutput, cx: &App) -> Vec<String> {
    let runs = preview.occurrences.iter().take(3).map(|run| {
        let shown = run.shown_as.as_ref().unwrap_or(&run.occurrence);
        if run.at.is_some() {
            return local(shown, cx);
        }
        let given = [("time", local(&run.occurrence, cx).into())];
        cx.text_with("copilot.scheduled.skipped", &given).into()
    });
    runs.collect()
}

impl Sheet for Scheduled {
    type Read = Planned;
    const FOLLOWS: &'static [&'static str] = &["automation.flow.", "automation.run.", "copilot."];

    fn read(&self, _: &Route, _: &App) -> Reading<Planned> {
        reading(|api| {
            Ok(Planned {
                list: api.call::<ScheduleList>(&ScheduleListInput::default())?,
                meetings: api
                    .call::<MeetingprepSettings>(&MeetingprepSettingsInput::default())
                    .ok(),
                report: api
                    .call::<DailyreportGet>(&DailyreportGetInput::default())
                    .ok(),
            })
        })
    }
    fn title(&self, _: Option<&Planned>, cx: &App) -> SharedString {
        cx.text("copilot.scheduled.title")
    }
    fn width(&self) -> f32 {
        WIDE
    }

    fn draw(
        board: &Board<Self>,
        read: &Planned,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let mut parts = vec![actions(board, &read.list, cx)];
        let mut others = vec![];
        others.extend(read.meetings.as_ref().map(|one| meetings(board, one, cx)));
        others.extend(read.report.as_ref().map(|one| report(board, one, cx)));
        // What the assistant does by itself stands in one card, a line between the two.
        // What the assistant does by itself stands in one card, a line between the two.
        parts.extend((!others.is_empty()).then(|| settings(others, cx)));
        Body::Parts(parts)
    }
}

fn actions(
    board: &Board<Scheduled>,
    list: &ScheduleListOutput,
    cx: &mut Context<Board<Scheduled>>,
) -> AnyElement {
    let ready = list.availability.state == "ready";
    let full = list.active_count >= list.limit;
    let plan = board.sheet.plan.clone().filter(|_| ready);
    let new = press_first("new-schedule", "copilot.scheduled.new", cx)
        .icon(glyph("add"))
        .waits(!ready || full || board.busy, cx)
        .on_click(cx.listener(|board, _, window, cx| begin(board, window, cx)));
    let quota = [
        ("active", list.active_count.into()),
        ("limit", list.limit.into()),
    ];
    let quota = cx.text_with("copilot.scheduled.quota", &quota);
    let quota = state(quota, Tone::Plain, cx);
    let blocked = (!ready).then(|| {
        let why = list.availability.reason.clone().map(SharedString::from);
        let why = why.unwrap_or_else(|| cx.text("copilot.scheduled.unavailable"));
        note("info", why, Tone::Look, cx)
    });
    let limit = (ready && full).then(|| {
        let given = [("limit", list.limit.into())];
        quiet(cx.text_with("copilot.scheduled.limitReached", &given), cx)
    });
    let rows = list
        .actions
        .iter()
        .map(|action| planned(board, action, ready && !full, cx));
    let rows: Vec<_> = rows.collect();
    let none = (ready && rows.is_empty() && plan.is_none()).then(|| {
        div()
            .px(px(12.))
            .py(px(8.))
            .text_color(cx.paint().on_surface_variant)
            .says(cx.text("copilot.scheduled.empty"))
    });
    let name = cx.text("copilot.scheduled.title");
    let lead = cx.text("copilot.scheduled.lead");
    card(cx)
        .px(px(24.))
        .py(px(20.))
        .gap(px(16.))
        .child(
            row()
                .flex_wrap()
                .justify_between()
                .gap(px(12.))
                .child(
                    column()
                        .flex_1()
                        .min_w(px(280.))
                        .gap(px(4.))
                        .child(title("schedule", name, cx).gap(px(8.)).child(quota))
                        .child(says(lead, cx).ps(px(28.))),
                )
                .children(plan.is_none().then_some(new)),
        )
        .children(blocked)
        .children(limit)
        .children(plan)
        .children(none)
        .children((!rows.is_empty()).then(|| column().gap(px(8.)).children(rows)))
        .into_any_element()
}

/// Opens the form of a new action in the card.
fn begin(board: &mut Board<Scheduled>, window: &mut Window, cx: &mut Context<Board<Scheduled>>) {
    let plan = Plan::new(window, cx);
    cx.subscribe(&plan, |board, _, ends: &Ends, cx| {
        board.sheet.plan = None;
        match ends {
            Ends::Made => board.touched(cx),
            Ends::Left => cx.notify(),
        }
    })
    .detach();
    board.sheet.plan = Some(plan);
    cx.notify();
}

fn planned(
    board: &Board<Scheduled>,
    action: &Action,
    may_begin: bool,
    cx: &mut Context<Board<Scheduled>>,
) -> AnyElement {
    let rule = [&action.cron, &action.every, &action.after];
    let rule = rule
        .into_iter()
        .flatten()
        .next()
        .cloned()
        .unwrap_or_default();
    let zone = action.time_zone.clone().unwrap_or("UTC".into());
    let given = [("rule", rhythm(&rule, cx).into()), ("zone", zone.into())];
    let mut when = cx.text_with("copilot.scheduled.rule", &given).to_string();
    if let Some(next) = action.next.as_ref().filter(|_| action.enabled) {
        let given = [("local", local(&next.occurrence, cx).into())];
        let next = cx.text_with("copilot.scheduled.nextRun", &given);
        when = format!("{when} \u{b7} {next}");
    }
    let paused = action.paused.as_ref().map(|paused| {
        cx.text_with(
            "copilot.scheduled.paused",
            &[("reason", (&paused.reason).into())],
        )
    });
    let (id, on) = (action.id.clone(), action.enabled);
    let revision = action.active_revision.unwrap_or(action.draft_revision);
    let label = if on { "pause" } else { "resume" };
    let toggle = press("toggle-schedule", &format!("copilot.scheduled.{label}"), cx)
        .icon(glyph(if on { "stop_circle" } else { "play_arrow" }))
        .disabled(board.busy || !on && !may_begin)
        .on_click(cx.listener(move |board, _, window, cx| {
            let id = id.clone();
            board.act("", window, cx, move |api| {
                if on {
                    let input = FlowTurnoffInput { id };
                    return api.call::<FlowTurnoff>(&input).map(drop);
                }
                let input = FlowTurnonInput {
                    id,
                    revision,
                    ..Default::default()
                };
                api.call::<FlowTurnon>(&input).map(drop)
            });
        }))
        .named(format!("toggle {}", action.name));
    let (id, name) = (action.id.clone(), action.name.clone());
    let delete = press("delete-schedule", "copilot.scheduled.delete", cx)
        .icon(glyph("delete"))
        .disabled(board.busy)
        .on_click(cx.listener(move |board, _, window, cx| {
            let id = id.clone();
            let words = (
                cx.text_with("copilot.scheduled.deleteNamed", &[("name", (&name).into())]),
                cx.text("copilot.scheduled.deleteLead"),
                cx.text("copilot.scheduled.delete"),
            );
            board.sure(words, true, "", window, cx, move |api| {
                api.call::<FlowDelete>(&FlowDeleteInput { id: id.clone() })
            });
        }))
        .named(format!("delete {}", action.name));
    let flow = cx.text("copilot.scheduled.openFlow");
    let flow = link("open-flow", flow, Route::of(["flows", "f", &action.id]), cx);
    let last = action.last_run.as_ref().map(|run| {
        let known = RUNS.contains(&run.state.as_str());
        let state = known.then(|| cx.text(&format!("copilot.scheduled.state.{}", run.state)));
        let state = state.map_or_else(|| run.state.clone(), |state| state.to_string());
        let given = [
            ("state", state.into()),
            ("when", cx.clock().short(run.at as i64).into()),
        ];
        let words = cx.text_with("copilot.scheduled.lastRun", &given);
        link("last-run", words, Route::of(["flows", "r", &run.id]), cx)
    });
    let stands = if on {
        ("on", Tone::Good)
    } else {
        ("off", Tone::Plain)
    };
    let stands = state(
        cx.text(&format!("copilot.scheduled.{}", stands.0)),
        stands.1,
        cx,
    );
    let paint = cx.paint();
    let small = |words: String| {
        div()
            .text_size(px(12.))
            .line_height(px(20.))
            .text_color(paint.on_surface_variant)
            .says(words)
    };
    let said = column()
        .flex_1()
        .min_w(px(200.))
        .gap(px(4.))
        .child(
            row()
                .flex_wrap()
                .gap(px(8.))
                .child(div().font_weight(MEDIUM).says(action.name.clone()))
                .child(stands),
        )
        .child(small(action.prompt.clone()))
        .child(small(when))
        .children(paused.map(|paused| small(paused.into())))
        .child(
            row()
                .flex_wrap()
                .pt(px(4.))
                .gap(px(12.))
                .child(flow)
                .children(last),
        );
    row()
        .id(SharedString::from(action.id.clone()))
        .relative()
        .flex_wrap()
        .gap(px(12.))
        .p(px(14.))
        .rounded(px(12.))
        .bg(paint.surface_container_low)
        .child(said)
        .child(row().flex_none().gap(px(8.)).child(toggle).child(delete))
        .named(format!("schedule {}", action.name))
        .into_any_element()
}

/// Leads to the flow of an action, or to one run of it.
fn link(name: &'static str, words: SharedString, to: Route, cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    row()
        .id(name)
        .role(Role::Link)
        .aria_label(words.clone())
        .tab_index(0)
        .relative()
        .gap(px(4.))
        .text_color(paint.primary)
        .font_weight(MEDIUM)
        .cursor_pointer()
        .hover(|link| link.underline())
        .focus_visible(|link| link.underline())
        .child(symbol("open_in_new").size(px(16.)))
        .says(words)
        .on_click(move |_, window, cx| open(to.clone(), window, cx))
        .named(name)
}

fn meetings(
    board: &Board<Scheduled>,
    setting: &MeetingprepSettingsOutput,
    cx: &mut Context<Board<Scheduled>>,
) -> AnyElement {
    let version = setting.version;
    let prepare = cx.listener(move |board: &mut Board<Scheduled>, on: &bool, window, cx| {
        let input = MeetingprepConfigureInput {
            enabled: *on,
            expected_version: version,
        };
        board.act("", window, cx, move |api| {
            api.call::<MeetingprepConfigure>(&input)
        });
    });
    let off = board.busy || !setting.allowed && !setting.enabled;
    let words = "copilot.work.prepareMeetings";
    let prepare = tick("prepare", words, setting.enabled, off, prepare, cx);
    let version = setting.format_version;
    let light = cx.listener(move |board: &mut Board<Scheduled>, on: &bool, window, cx| {
        let input = MeetingprepFormatInput {
            lightweight: *on,
            expected_version: version,
        };
        board.act("", window, cx, move |api| {
            api.call::<MeetingprepFormat>(&input)
        });
    });
    let off = board.busy || !setting.allowed;
    let words = "copilot.work.lightPreparation";
    let light =
        (setting.enabled).then(|| tick("light", words, setting.lightweight, off, light, cx));
    let denied = (!setting.allowed).then(|| {
        let words = cx.text("copilot.work.preparationDisabled");
        says(words, cx).into_any_element()
    });
    let title = cx.text("copilot.work.meetingTitle");
    let ticks = std::iter::once(prepare).chain(light).chain(denied);
    crate::setting::setting("videocam", title, None, vec![], cx)
        .children(ticks.map(under))
        .into_any_element()
}

fn report(
    board: &Board<Scheduled>,
    report: &DailyreportGetOutput,
    cx: &mut Context<Board<Scheduled>>,
) -> AnyElement {
    let lead = report.rule.as_ref().map_or_else(
        || cx.text("copilot.daily.lead"),
        |rule| {
            let given = [
                ("person", (&rule.recipient_name).into()),
                ("source", source(&rule.source, cx).to_string().into()),
                (
                    "frequency",
                    frequency(rule.frequency.as_deref(), cx).to_string().into(),
                ),
                ("time", (&rule.time).into()),
                ("zone", (&rule.time_zone).into()),
                ("date", (&rule.through).into()),
            ];
            let summary = cx.text_with("copilot.daily.summary", &given);
            if report.expired == Some(true) {
                let expired = cx.text("copilot.daily.expired");
                return format!("{expired} {summary}").into();
            }
            summary
        },
    );
    let version = report.version;
    let mut buttons = vec![];
    if report.rule.is_some() {
        let stop = press("stop-report", "copilot.daily.stop", cx)
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                let input = DailyreportRevokeInput {
                    expected_version: version,
                };
                board.act("", window, cx, move |api| {
                    api.call::<DailyreportRevoke>(&input)
                });
            }));
        buttons.push(stop.into_any_element());
    }
    let label = if report.rule.is_some() { "edit" } else { "set" };
    let current = report.clone();
    let set = press("set-report", &format!("copilot.daily.{label}"), cx)
        .disabled(board.busy)
        .on_click(cx.listener(move |_, _, window, cx| edit_report(&current, window, cx)));
    buttons.push(set.into_any_element());
    let title = cx.text("copilot.daily.title");
    crate::setting::setting("chat", title, Some(lead), buttons, cx).into_any_element()
}

fn source(source: &str, cx: &App) -> SharedString {
    cx.text(if source == "calendar" {
        "copilot.daily.calendar"
    } else {
        "copilot.daily.completedTasks"
    })
}
fn frequency(frequency: Option<&str>, cx: &App) -> SharedString {
    cx.text(if frequency == Some("workingDays") {
        "copilot.daily.workingDays"
    } else {
        "copilot.daily.everyDay"
    })
}

/// Asks what is reported to whom, says it whole, and sends nothing before the person agreed to that.
fn edit_report(
    current: &DailyreportGetOutput,
    window: &mut Window,
    cx: &mut Context<Board<Scheduled>>,
) {
    let (rule, version) = (current.rule.clone(), current.version);
    let form = Form::new(window, cx, |form| {
        let app = form.app();
        let time = rule.as_ref().map_or("18:00", |rule| &rule.time).to_owned();
        let zone = rule.as_ref().map(|rule| rule.time_zone.clone());
        let zone = zone.unwrap_or_else(|| zone_here(app));
        let (times, sources) = (times(&time, HALF, app), ["completedTasks", "calendar"]);
        let sources = sources.map(|one| Choice::from((one, source(one, app))));
        let often = ["daily", "workingDays"];
        let often = often.map(|one| Choice::from((one, frequency(Some(one), app))));
        let of = rule
            .as_ref()
            .map_or("completedTasks", |rule| &rule.source)
            .to_owned();
        let rhythm = rule.as_ref().and_then(|rule| rule.frequency.clone());
        let through = rule.as_ref().map(|rule| rule.through.clone());
        let to = rule.as_ref().map(|rule| Someone {
            kind: "person".into(),
            id: rule.recipient.clone(),
            name: rule.recipient_name.clone(),
            ..Default::default()
        });
        form.note("copilot.daily.disclosure");
        form.people("to", "copilot.daily.recipient", |people| {
            people
                .finds(&["person"], &["directory"])
                .one()
                .having(to.into_iter().collect())
        })
        .needed();
        form.one("source", "copilot.daily.source", &of, sources.into());
        let rhythm = rhythm.unwrap_or("daily".into());
        form.one(
            "frequency",
            "copilot.daily.frequency",
            &rhythm,
            often.into(),
        );
        form.one("time", "copilot.daily.time", &time, times);
        form.day("through", "copilot.daily.through", through.as_deref())
            .needed();
        form.pick("zone", "copilot.daily.zone", &zone, zones(&zone));
    });
    let ask = Ask::new(
        cx.text("copilot.daily.title"),
        cx.text("copilot.daily.review"),
    );
    let board = cx.entity();
    let then = move |given: Given, window: &mut Window, cx: &mut App| {
        let to = given.people("to").into_iter().next();
        let name = to.map(|to| to.name).unwrap_or_default();
        let said = [
            ("person", (&name).into()),
            (
                "source",
                source(&given.text("source"), cx).to_string().into(),
            ),
            (
                "frequency",
                frequency(given.some("frequency").as_deref(), cx)
                    .to_string()
                    .into(),
            ),
            ("time", given.text("time").into()),
            ("zone", given.text("zone").into()),
            ("date", given.text("through").into()),
        ];
        let input = Arc::new(DailyreportConfirmInput {
            recipient: given.person("to").unwrap_or_default(),
            source: given.text("source"),
            time: given.text("time"),
            time_zone: given.text("zone"),
            through: given.text("through"),
            frequency: given.some("frequency"),
            expected_version: version,
        });
        let board = board.clone();
        confirm(
            cx.text("copilot.daily.review"),
            cx.text_with("copilot.daily.summary", &said),
            cx.text("copilot.daily.confirm"),
            false,
            move |window, cx| {
                let input = input.clone();
                board.update(cx, |board, cx| {
                    let sent = move |api: &ows_client::Api| api.call::<DailyreportConfirm>(&input);
                    board.act_then(window, cx, sent, |_, _, window, cx| {
                        toast(cx.text("copilot.daily.saved"), window, cx);
                    });
                });
            },
            window,
            cx,
        );
    };
    ows_ui::form::ask(ask, form, |_, given| Ok(given.clone()), then, window, cx);
}

#[cfg(test)]
mod tests {
    use super::cron_of;

    #[test]
    fn a_rhythm_is_a_rule_of_cron() {
        for (recurrence, rule) in [
            ("daily", "5 8 * * *"),
            ("weekdays", "5 8 * * 1-5"),
            ("weekly", "5 8 * * 3"),
            ("monthly", "5 8 21 * *"),
        ] {
            assert_eq!(cron_of(recurrence, "08:05", "3", "21"), rule);
        }
    }
}
