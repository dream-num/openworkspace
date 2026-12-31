//! Regular working hours belong to Calendar. Only the weekly pattern changes here.

use super::Background;
use crate::setting::{setting, under};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, px,
};
use gpui_component::{
    Disableable,
    time_field::{HourCycle, TimeField, TimeFieldEvent, TimeFieldState},
};
use jiff::civil::{Time, Weekday};
use ows_api::{
    calendar::{
        BusinesscalendarList, BusinesscalendarListInput, WorkinghoursSave, WorkinghoursSaveInput,
        workinghours_save::{Hour, Rules},
    },
    copilot::AgentStatusOutput,
};
use ows_client::CallError;
use ows_ui::{
    Calls, Named, When, Words, Workspace,
    board::{Board, press},
    checkbox::Checkbox,
    fields::problem,
    parts::{Worded, column, field, row, small_button, toast, toast_problem},
};

type Page = Board<Background>;
type Slot = [Entity<TimeFieldState>; 2];

pub(super) struct Editor {
    version: i64,
    rules: Rules,
    slots: Vec<Slot>,
}

fn weekday(day: i64, cx: &App) -> String {
    Weekday::from_monday_one_offset(day as i8)
        .map_or(String::new(), |day| cx.clock().weekday(day, false))
}

fn summary(status: &AgentStatusOutput, cx: &App) -> SharedString {
    let hours = &status.hours;
    let periods = hours
        .hours
        .iter()
        .filter_map(|span| {
            let start = span.start.as_ref()?.parse().ok()?;
            let end = span.end.as_ref()?.parse().ok()?;
            Some(cx.clock().times(start, end))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let (key, text) = if hours.source == "calendar" {
        let days = hours
            .working_days
            .iter()
            .map(|day| weekday(*day, cx))
            .collect::<Vec<_>>()
            .join(", ");
        let text = if days.is_empty() || periods.is_empty() {
            cx.text("copilot.work.hoursEmpty").to_string()
        } else {
            format!("{days} · {periods}")
        };
        ("copilot.work.hoursCalendar", text)
    } else {
        ("copilot.work.hoursDefault", periods)
    };
    cx.text_with(
        key,
        &[("hours", text.into()), ("zone", (&hours.time_zone).into())],
    )
}

fn slot(start: Time, end: Time, window: &mut Window, cx: &mut Context<Page>) -> Slot {
    let cycle = if cx.clock().twelve_hours {
        HourCycle::H12
    } else {
        HourCycle::H23
    };
    [start, end].map(|time| {
        let state = cx.new(|cx| {
            let mut state = TimeFieldState::new(window, cx).hour_cycle(cycle);
            state.set_time(time, window, cx);
            state
        });
        cx.subscribe(&state, |_, _, _: &TimeFieldEvent, cx| cx.notify())
            .detach();
        state
    })
}

fn edit(board: &mut Page, window: &mut Window, cx: &mut Context<Page>) {
    let Some(read) = board.read.ready() else {
        return;
    };
    if board.busy {
        return;
    }
    let hours = &read.status.hours;
    let defaults = Rules {
        time_zone: hours.time_zone.clone(),
        working_days: hours.working_days.clone(),
        hours: hours
            .hours
            .iter()
            .filter_map(|span| {
                Some(Hour {
                    start: span.start.clone()?,
                    end: span.end.clone()?,
                })
            })
            .collect(),
        ..Default::default()
    };
    board.busy = true;
    cx.notify();
    cx.work_in(
        window,
        move |api| {
            let calendars = api
                .fresh()
                .call::<BusinesscalendarList>(&BusinesscalendarListInput {})?;
            // Only the caller's own personal calendar is visible. Keep the full rules, including exceptions.
            let own = calendars
                .into_iter()
                .find(|calendar| calendar.owner.kind == "person");
            let Some(own) = own else {
                return Ok((0, defaults));
            };
            let rules = serde_json::from_value(serde_json::json!(own.rules))
                .map_err(|error| CallError::Unreadable(error.to_string()))?;
            Ok((own.version, rules))
        },
        |board, answer, window, cx| {
            board.busy = false;
            match answer {
                Ok((version, rules)) => {
                    let slots = rules
                        .hours
                        .iter()
                        .map(|span| {
                            slot(
                                span.start.parse().unwrap_or_default(),
                                span.end.parse().unwrap_or_default(),
                                window,
                                cx,
                            )
                        })
                        .collect();
                    board.sheet.hours = Some(Editor {
                        version,
                        rules,
                        slots,
                    });
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        },
    );
}

impl Editor {
    fn periods(&self, cx: &App) -> Option<Vec<Hour>> {
        let mut periods: Vec<_> = self
            .slots
            .iter()
            .map(|[start, end]| (start.read(cx).time(), end.read(cx).time()))
            .collect();
        periods.sort_unstable();
        if self.rules.working_days.is_empty()
            || periods.is_empty()
            || periods.iter().any(|(start, end)| start >= end)
            || periods.windows(2).any(|pair| pair[0].1 > pair[1].0)
        {
            return None;
        }
        Some(
            periods
                .into_iter()
                .map(|(start, end)| Hour {
                    start: start.to_string(),
                    end: end.to_string(),
                })
                .collect(),
        )
    }

    fn draw(&self, busy: bool, cx: &mut Context<Page>) -> AnyElement {
        let days = (1..=7).map(|day| {
            let name = format!("working-day-{day}");
            let tick = Checkbox::new(SharedString::from(name.clone()))
                .label(weekday(day, cx))
                .checked(self.rules.working_days.contains(&day))
                .disabled(busy)
                .on_click(cx.listener(move |board, checked: &bool, _, cx| {
                    let Some(edit) = &mut board.sheet.hours else {
                        return;
                    };
                    let days = &mut edit.rules.working_days;
                    days.retain(|value| *value != day);
                    if *checked {
                        days.push(day);
                    }
                    cx.notify();
                }));
            div().relative().child(tick).named(name)
        });
        let week = row().flex_wrap().gap(px(12.)).children(days);
        let slots = self.slots.iter().enumerate().map(|(index, [start, end])| {
            let time = |label: &str, state: &Entity<TimeFieldState>| {
                field(cx.text(label), TimeField::new(state).disabled(busy), cx)
            };
            let remove = (self.slots.len() > 1).then(|| {
                let name = format!("remove-slot-{index}");
                small_button(SharedString::from(name.clone()))
                    .worded(cx.text("copilot.work.hoursRemove"))
                    .disabled(busy)
                    .on_click(cx.listener(move |board, _, _, cx| {
                        if let Some(edit) = &mut board.sheet.hours {
                            edit.slots.remove(index);
                            cx.notify();
                        }
                    }))
                    .named(name)
            });
            row()
                .flex_wrap()
                .items_end()
                .gap(px(12.))
                .child(time("copilot.work.hoursStart", start))
                .child(time("copilot.work.hoursEnd", end))
                .children(remove)
        });
        let add = (self.slots.len() < 12).then(|| {
            press("add-slot", "copilot.work.hoursAdd", cx)
                .disabled(busy)
                .on_click(cx.listener(|board, _, window, cx| {
                    if let Some(edit) = &mut board.sheet.hours {
                        edit.slots
                            .push(slot(Time::midnight(), Time::midnight(), window, cx));
                        cx.notify();
                    }
                }))
        });
        let cancel = press("cancel-hours", "ui.cancel", cx)
            .disabled(busy)
            .on_click(cx.listener(|board, _, _, cx| {
                board.sheet.hours = None;
                cx.notify();
            }));
        let valid = self.periods(cx).is_some();
        let save = press("save-hours", "copilot.profile.save", cx)
            .disabled(busy || !valid)
            .on_click(cx.listener(|board, _, window, cx| save(board, window, cx)));
        let invalid = (!valid).then(|| problem(cx.text("copilot.work.hoursInvalid"), cx));
        column()
            .gap(px(12.))
            .child(field(cx.text("copilot.work.hoursDays"), week, cx))
            .children(slots)
            .children(invalid)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(add)
                    .child(cancel)
                    .child(save),
            )
            .into_any_element()
    }
}

fn save(board: &mut Page, window: &mut Window, cx: &mut Context<Page>) {
    if board.busy {
        return;
    }
    let Some(edit) = &board.sheet.hours else {
        return;
    };
    let Some(hours) = edit.periods(cx) else {
        return;
    };
    let input = WorkinghoursSaveInput {
        expected_version: edit.version,
        rules: Rules {
            hours,
            ..edit.rules.clone()
        },
    };
    board.act_then(
        window,
        cx,
        move |api| api.call::<WorkinghoursSave>(&input),
        |board, _, window, cx| {
            board.sheet.hours = None;
            toast(cx.text("ui.saved"), window, cx);
        },
    );
}

pub(super) fn draw(board: &Page, status: &AgentStatusOutput, cx: &mut Context<Page>) -> AnyElement {
    let title = cx.text("copilot.work.settingsTitle");
    if let Some(editor) = &board.sheet.hours {
        let hint = cx.text_with(
            "copilot.work.hoursHelp",
            &[("zone", (&editor.rules.time_zone).into())],
        );
        return setting("tune", title, Some(hint), vec![], cx)
            .child(under(editor.draw(board.busy, cx)))
            .into_any_element();
    }
    let mut actions = vec![];
    if Workspace::of(cx).has("calendar") {
        let change = press("set-hours", "copilot.work.hoursEdit", cx)
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| edit(board, window, cx)));
        actions.push(change.into_any_element());
    }
    setting("tune", title, Some(summary(status, cx)), actions, cx).into_any_element()
}
