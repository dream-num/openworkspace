//! How the agent works on its own: whether it does, in which hours, how often it looks, and what that costs.

use crate::{
    rules::{BACKGROUND, Groups, groups, name, rule, rules},
    setting::{WIDE, says, setting, settings, under},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::copilot::{
    AgentStatus, AgentStatusInput, AgentStatusOutput, WakeGet, WakeGetInput, WakeGetOutput,
    WakePreview, WakePreviewInput, WakeSet, WakeSetInput, policy_get::Policy,
};
use ows_ui::{
    Calls, Named, Route, Words,
    board::{Board, Body, Reading, Sheet, press, reading},
    cards::{Tone, block, meter},
    fields::problem,
    open,
    parts::{Off, field, input, row},
};

/// The longest time between two looks: a day.
const LONGEST: i64 = 1440;

pub struct Background {
    /// How many minutes lie between two looks, as it is written now, and as it was read.
    minutes: Entity<InputState>,
    kept: Option<i64>,
    /// What the written minutes come to in a month.
    cost: Option<(i64, SharedString)>,
}

impl Background {
    pub fn new(window: &mut Window, cx: &mut Context<Board<Self>>) -> Self {
        let minutes = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &minutes,
            window,
            |board, _, event, window, cx| match event {
                InputEvent::Change => estimate(board, cx),
                InputEvent::PressEnter { .. } => save(board, window, cx),
                _ => {}
            },
        )
        .detach();
        Self {
            minutes,
            kept: None,
            cost: None,
        }
    }
    fn written(&self, cx: &App) -> Option<i64> {
        self.minutes.read(cx).value().trim().parse().ok()
    }
}

/// The minutes that are written, where they can be kept.
fn allowed(board: &Board<Background>, cx: &App) -> Option<i64> {
    let wake = board.read.ready()?.wake.as_ref()?;
    let least = shortest(wake).unwrap_or(1);
    let written = board.sheet.written(cx)?;
    (least..=LONGEST).contains(&written).then_some(written)
}

/// Says beforehand what the written minutes cost.
fn estimate(board: &mut Board<Background>, cx: &mut Context<Board<Background>>) {
    cx.notify();
    let Some(minutes) = allowed(board, cx) else {
        return board.sheet.cost = None;
    };
    let input = WakePreviewInput {
        scope: Some("person".into()),
        wake_minutes: minutes,
        ..Default::default()
    };
    cx.call::<WakePreview>(input, move |board, preview, cx| {
        if board.sheet.written(cx) != Some(minutes) {
            return;
        }
        board.sheet.cost = preview.ok().map(|preview| {
            let spend = format!("${:.2}", preview.estimated_monthly_spend_usd);
            let given = [
                ("wakes", preview.total_wakes_per_month.into()),
                ("spend", spend.into()),
            ];
            (minutes, cx.text_with("copilot.work.cadencePreview", &given))
        });
        cx.notify();
    });
}

fn save(board: &mut Board<Background>, window: &mut Window, cx: &mut Context<Board<Background>>) {
    let wake = board.read.ready().and_then(|read| read.wake.as_ref());
    let Some(wake) = wake.filter(|wake| wake.locked.is_none() && !board.busy) else {
        return;
    };
    let version = wake.own_version;
    let minutes = allowed(board, cx).filter(|minutes| board.sheet.kept != Some(*minutes));
    if minutes.is_some() {
        set(board, minutes, version, window, cx);
    }
}

pub struct Working {
    rules: Vec<Policy>,
    groups: Groups,
    status: AgentStatusOutput,
    wake: Option<WakeGetOutput>,
}

/// The shortest time the person may choose. Their own choice hides the schedule above it: then the server says no.
fn shortest(wake: &WakeGetOutput) -> Option<i64> {
    match (wake.min_source.as_str(), wake.source.as_str()) {
        ("default", "user") => None,
        ("default", _) => Some(wake.effective_minutes),
        _ => Some(wake.min_minutes),
    }
}

fn source(wake: &WakeGetOutput, cx: &App) -> SharedString {
    cx.text(match wake.source.as_str() {
        "default" => "copilot.profile.source.default",
        "user" => "copilot.profile.source.person",
        "organization" => "copilot.profile.source.organization",
        "department" => "copilot.adminControls.cadence.scopeDepartment",
        "group" => "copilot.adminControls.scope.group",
        _ => "copilot.profile.source.deployment",
    })
}

impl Sheet for Background {
    type Read = Working;
    const FOLLOWS: &'static [&'static str] = &["copilot."];

    fn read(&self, _: &Route, _: &App) -> Reading<Working> {
        reading(|api| {
            Ok(Working {
                rules: rules(api)?,
                groups: groups(api),
                status: api.call::<AgentStatus>(&AgentStatusInput::default())?,
                wake: api.call::<WakeGet>(&WakeGetInput::default()).ok(),
            })
        })
    }
    fn title(&self, _: Option<&Working>, cx: &App) -> SharedString {
        cx.text("copilot.work.title")
    }
    fn width(&self) -> f32 {
        WIDE
    }

    fn draw(
        board: &Board<Self>,
        read: &Working,
        window: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        // The field follows what is kept, and what the person is writing stays while nothing else was kept.
        let kept = read.wake.as_ref();
        let kept = kept.map(|wake| wake.own_minutes.unwrap_or(wake.effective_minutes));
        if kept.is_some() && kept != board.sheet.kept {
            let minutes = kept.unwrap_or_default().to_string();
            cx.defer_in(window, move |board, window, cx| {
                board.sheet.kept = kept;
                let field = board.sheet.minutes.clone();
                field.update(cx, |field, cx| field.set_value(minutes, window, cx));
                estimate(board, cx);
            });
        }
        let status = &read.status;
        let given = [("name", (&status.agent.name).into())];
        let lead = cx.text_with("copilot.work.preferencesLead", &given);
        let on = read.rules.iter().find(|one| name(one) == BACKGROUND);
        let on = on.map(|one| rule(one, &read.groups, cx));
        let title = cx.text("copilot.work.title");
        let mut parts = vec![
            block(title, Some(lead), vec![], cx)
                .children(on)
                .into_any_element(),
        ];
        let mut own = vec![hours(status, cx)];
        own.extend(read.wake.as_ref().map(|wake| cadence(board, wake, cx)));
        let budget = &status.budget;
        if status.state != "notConfigured" || budget.used > 0 {
            let used = [("used", budget.used.into()), ("limit", budget.limit.into())];
            let used = says(cx.text_with("copilot.work.budgetUsed", &used), cx);
            let share = budget.used as f64 / budget.limit.max(1) as f64;
            let tone = if share < 0.8 { Tone::Good } else { Tone::Look };
            let title = cx.text("copilot.work.budget");
            let budget = setting(
                "insert_chart",
                title,
                None,
                vec![used.into_any_element()],
                cx,
            );
            let meter = under(meter(share, tone, cx)).pt(px(8.));
            own.push(budget.child(meter).into_any_element());
        }
        parts.push(settings(own, cx));
        Body::Parts(parts)
    }
}

fn hours(status: &AgentStatusOutput, cx: &App) -> AnyElement {
    let hours = &status.hours;
    let spans = hours.hours.iter().filter_map(|span| {
        Some(format!(
            "{}\u{2013}{}",
            span.start.as_ref()?,
            span.end.as_ref()?
        ))
    });
    let given = [
        ("hours", spans.collect::<Vec<_>>().join(", ").into()),
        ("zone", (&hours.time_zone).into()),
    ];
    let own = hours.source == "calendar";
    let which = if own { "hoursCalendar" } else { "hoursDefault" };
    let text = cx.text_with(&format!("copilot.work.{which}"), &given);
    let calendar = press("set-hours", "copilot.work.hoursOpen", cx)
        .on_click(|_, window, cx| open(Route::of(["calendar"]), window, cx));
    let title = cx.text("copilot.work.settingsTitle");
    setting(
        "tune",
        title,
        Some(text),
        vec![calendar.into_any_element()],
        cx,
    )
    .into_any_element()
}

fn set(
    board: &mut Board<Background>,
    wake_minutes: Option<i64>,
    expected_version: i64,
    window: &mut Window,
    cx: &mut Context<Board<Background>>,
) {
    let input = WakeSetInput {
        wake_minutes,
        expected_version,
    };
    board.act("copilot.work.cadenceSaved", window, cx, move |api| {
        api.call::<WakeSet>(&input)
    });
}

fn cadence(
    board: &Board<Background>,
    wake: &WakeGetOutput,
    cx: &mut Context<Board<Background>>,
) -> AnyElement {
    let source = source(wake, cx);
    let lead = match shortest(wake) {
        Some(least) => {
            let given = [("min", least.into()), ("source", source.to_string().into())];
            cx.text_with("copilot.work.cadenceFloor", &given)
        }
        None => source,
    };
    let version = wake.own_version;
    let least = shortest(wake).unwrap_or(1);
    let written = board.sheet.written(cx);
    let fits = allowed(board, cx).is_some();
    let is_changed = written != board.sheet.kept && board.sheet.kept.is_some();
    let is_locked = wake.locked.is_some();
    let label = cx.text("copilot.work.cadenceInterval");
    let minutes = input(&board.sheet.minutes, cx)
        .aria_label(label.clone())
        .off(board.busy || is_locked || least > LONGEST, cx);
    let minutes = div().relative().w(px(140.)).child(minutes).named("minutes");
    let mut beside = vec![field(label, minutes, cx).into_any_element()];
    if wake.own_minutes.is_some() && !is_locked {
        let reset = press("reset-cadence", "copilot.work.cadenceReset", cx)
            .ghost()
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                set(board, None, version, window, cx);
            }));
        beside.push(reset.into_any_element());
    }
    let save = press("save-cadence", "copilot.profile.save", cx)
        .disabled(board.busy || is_locked || !fits || !is_changed)
        .on_click(cx.listener(|board, _, window, cx| save(board, window, cx)));
    beside.push(save.into_any_element());
    let beside = row().items_end().flex_wrap().gap(px(8.)).children(beside);
    let locked = wake.locked.as_ref().map(|locked| {
        let given = [("reason", (&locked.reason).into())];
        under(says(cx.text_with("copilot.profile.locked", &given), cx))
    });
    let range = (is_changed && !fits).then(|| {
        let range = [("min", least.into()), ("max", LONGEST.into())];
        let range = cx.text_with("copilot.work.cadenceRange", &range);
        under(problem(range, cx))
    });
    let cost = board.sheet.cost.as_ref();
    let cost = cost.filter(|(minutes, _)| Some(*minutes) == written);
    let cost = cost.map(|(_, words)| under(says(words.clone(), cx)));
    let title = cx.text("copilot.work.cadenceTitle");
    setting(
        "schedule",
        title,
        Some(lead),
        vec![beside.into_any_element()],
        cx,
    )
    .children(locked)
    .children(range)
    .children(cost)
    .into_any_element()
}
