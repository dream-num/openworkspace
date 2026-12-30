//! What the person's agent does on its own: how it stands, what it works on, what it made, and what keeps it from
//! working (`TaskOverview` in `modules/copilot/client/AgentPage.tsx`). The person stops it here, or lets it go on.

use crate::{
    drawn::capability_title,
    panel::{detail, link, time_in},
    turn::variant,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px, relative,
};
use gpui_component::{Disableable, Sizable, spinner::Spinner};
use ows_api::copilot::{
    AgentGet, AgentGetInput, AgentResume, AgentResumeInput, AgentStatus, AgentStatusInput,
    AgentStatusOutput, AgentStop, AgentStopInput, AgentWake, AgentWakeInput,
    agent_get::Agent,
    agent_wake::{Failure, Resource},
};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, When, Words,
    board::{Board, Body, Reading, Sheet, press, press_first, reading},
    cards::{Tone, note},
    open,
    parts::{Avatar, Worded, bare, button, column, empty, glyph, row, small_button, symbol, tonal},
    people::{Face, agent as face_of},
    tip::Tip,
    workspace::Workspace,
};
use serde_json::{Value, json};
use std::collections::HashMap;

pub struct Tasks;

pub struct Standing {
    pub agent: Agent,
    pub status: AgentStatusOutput,
    /// What the files it made are called, and whether each is a project of Drive.
    files: HashMap<String, Value>,
}

/// Where something the agent made is opened.
pub fn place(resource: &Resource) -> Option<Route> {
    match resource.r#type.as_str() {
        "drive.file" => Some(Route::of(["file", &resource.id])),
        "calendar.event" => Some(Route::of(["calendar"])),
        "automation.flow" => Some(Route::of(["flows", "f", &resource.id])),
        _ => None,
    }
}

/// The agent's face, by what it does.
pub fn face(agent: &Agent, state: &str, size: f32) -> Avatar {
    let face = Face {
        shape: agent.face.shape.clone(),
        color: agent.face.color.clone(),
        eyes: agent.face.eyes.clone(),
    };
    let face = face_of(&agent.id, agent.name.clone(), Some(face), state, size);
    match agent.state.as_str() {
        "suspended" => face.still(),
        _ => face,
    }
}
/// The same by how the agent stands as a whole. One that cannot work keeps its face, where the page has an exclamation
/// mark in its place: who it is has to be seen, and the words beside it say that it cannot.
pub fn standing_face(agent: &Agent, standing: &str, size: f32) -> Avatar {
    match standing {
        "working" => face(agent, "working", size),
        "stopped" | "suspended" => face(agent, "idle", size).still(),
        _ => face(agent, "idle", size),
    }
}

/// How long after an agent was made its page says what it does next.
const NEW: f64 = 86_400_000.;

/// Whether the agent can be told to look around now: it is on, has nothing in hand, and is neither stopped nor held.
fn may_check(status: &AgentStatusOutput) -> bool {
    status.proactive.on
        && !is_running(status)
        && !held(status)
        && matches!(status.state.as_str(), "idle" | "outsideHours")
}
fn is_running(status: &AgentStatusOutput) -> bool {
    !status.current.is_empty() && status.state != "stopped"
}

/// Under which name the client keeps that a person has read what their agent does next.
fn read_of(agent: &Agent) -> String {
    format!("copilot.first-check/{}", agent.id)
}

/// What a person with a new agent can expect of it, until they have read it or the first day is over.
fn first_check(read: &Standing, cx: &mut Context<Board<Tasks>>) -> Option<AnyElement> {
    let Standing { agent, status, .. } = read;
    let now = cx.clock().now().timestamp().as_millisecond() as f64;
    let expects = agent.state == "active"
        && status.next_wake.is_some()
        && status.proactive.on
        && (may_check(status) || is_running(status))
        && now - agent.created_at < NEW;
    let name = read_of(agent);
    if !expects || Workspace::of(cx).own::<bool>(&name) == Some(true) {
        return None;
    }
    let paint = cx.paint();
    let settings = small_button("first-check-settings");
    let settings = bare(
        settings.worded(cx.text("copilot.work.firstCheckSettings")),
        cx,
    )
    .ms(px(-12.))
    .on_click(|_, window, cx| open(Route::of(["agent", "background"]), window, cx))
    .named("first-check-settings");
    let words = column()
        .flex_1()
        .min_w(px(280.))
        .items_to_start()
        .child(title("copilot.work.firstCheck", 0, cx))
        .child(
            div()
                .my(px(4.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("copilot.work.firstCheckBody")),
        )
        .child(settings);
    let got_it = tonal(button("got-it").label(cx.text("copilot.work.gotIt")), cx)
        .on_click(cx.listener(move |_, _, _, cx| {
            Workspace::of(cx).keep_own(&name, &true);
            cx.notify();
        }))
        .named("got-it");
    let card = row()
        .relative()
        .w_full()
        .flex_wrap()
        .gap(px(12.))
        .px(px(24.))
        .py(px(16.))
        .rounded(px(16.))
        .border_1()
        .border_color(paint.outline_variant)
        .child(
            symbol("auto_awesome-fill")
                .size(px(24.))
                .flex_none()
                .self_to_start()
                .text_color(paint.primary),
        )
        .child(words)
        .child(div().relative().flex_none().ms_auto().child(got_it));
    Some(card.named("first-check").into_any_element())
}

/// Whether the budget of the month holds the work: the workspace says so by a failure, and calls the agent idle.
fn held(status: &AgentStatusOutput) -> bool {
    let month = |failure: &Failure| failure.budget_period.as_deref() == Some("month");
    status.state == "idle" && status.failures.iter().any(month)
}

fn reason(status: &AgentStatusOutput) -> String {
    let reason = match status.stop_source.as_deref() {
        Some("account") => "accountPaused",
        Some("organization") => "organizationStopped",
        _ if held(status) => "monthlyBudget",
        _ => &status.state,
    };
    format!("copilot.work.reason.{reason}")
}

impl Sheet for Tasks {
    type Read = Standing;
    const FOLLOWS: &'static [&'static str] = &["copilot."];

    fn read(&self, _: &Route, _: &App) -> Reading<Standing> {
        // Asking for the agent makes it, for a person who has none yet.
        reading(|api| {
            let agent = api.call::<AgentGet>(&AgentGetInput::default())?;
            let status = api.call::<AgentStatus>(&AgentStatusInput::default())?;
            let made = status.outputs.iter();
            let made = made.filter_map(|output| output.resource.as_ref());
            let mut files = HashMap::new();
            for file in made.filter(|made| made.r#type == "drive.file") {
                // One that is gone, or that the person may not see, stays by what was done.
                if !files.contains_key(&file.id)
                    && let Ok(found) = api.get(&format!("/workspace-api/files/{}", file.id))
                {
                    files.insert(file.id.clone(), found);
                }
            }
            Ok(Standing {
                agent,
                status,
                files,
            })
        })
    }
    fn title(&self, _: Option<&Standing>, cx: &App) -> SharedString {
        cx.text("copilot.nav.tasks")
    }
    fn width(&self) -> f32 {
        crate::setting::WIDE
    }

    fn draw(
        board: &Board<Self>,
        read: &Standing,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let status = &read.status;
        let mut parts = vec![];
        if !status.failures.is_empty() {
            let failures = status.failures.iter();
            let failures = failures.map(|failure| failed_at(failure, &read.agent.name, cx));
            let failures: Vec<_> = failures.collect();
            parts.push(part("copilot.work.failures", failures, cx));
        }
        let now = status.current.iter().map(|work| {
            line(cx)
                .child(Spinner::new().small())
                .child(said(work.prompt.clone(), None, cx))
                .child(detail(exactly(work.started_at, cx), cx))
                .into_any_element()
        });
        let now: Vec<_> = now.collect();
        parts.push(match now.is_empty() {
            true => row()
                .flex_wrap()
                .gap_x(px(16.))
                .gap_y(px(4.))
                .py(px(16.))
                .child(
                    title("copilot.work.now", 0, cx)
                        .min_w(px(144.))
                        .w(relative(0.3)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.))
                        .text_color(cx.paint().on_surface_variant)
                        .says(cx.text("copilot.work.nothingNow")),
                ),
            false => part("copilot.work.now", now, cx),
        });
        if !status.outputs.is_empty() {
            let made = status.outputs.iter().enumerate().map(|(at, output)| {
                let of = output.resource.as_ref();
                let file = of.and_then(|of| read.files.get(&of.id));
                let of = file.map_or("", |file| variant(&output.capability, &named(file)));
                let action = capability_title(&output.capability, of, &output.title, cx);
                let at_time = exactly(output.at, cx);
                let name = file.and_then(|file| file["name"].as_str());
                let words = match name {
                    Some(name) => said(name.to_owned(), Some(format!("{action} {at_time}")), cx),
                    None => said(action, Some(at_time), cx),
                };
                let place = output.resource.as_ref().and_then(place);
                let open = place.map(|place| {
                    let words = cx.text("copilot.work.open");
                    link(format!("open {at}"), Some("open_in_new"), words, cx)
                        .on_click(move |_, window, cx| open(place.clone(), window, cx))
                        .named(format!("open {at}"))
                });
                line(cx).child(words).children(open).into_any_element()
            });
            let made: Vec<_> = made.collect();
            parts.push(part("copilot.work.outputs", made, cx));
        }
        let paint = cx.paint();
        let parts = parts.into_iter().enumerate().map(|(at, part)| {
            part.when(at > 0, |part| {
                part.border_t_1().border_color(paint.outline_variant)
            })
        });
        let overview = column()
            .w_full()
            .px(px(24.))
            .rounded(px(8.))
            .bg(paint.card)
            .border_1()
            .border_color(paint.card_outline)
            .children(parts.collect::<Vec<_>>());
        let head = head(board, read, cx);
        let parts = [Some(head), first_check(read, cx)];
        let parts = parts.into_iter().flatten();
        Body::Parts(parts.chain([overview.into_any_element()]).collect())
    }
}

/// What a file says about how it was made: a folder has one name, and a project another.
fn named(file: &Value) -> Value {
    json!({ "name": file["name"], "project": file["kind"] == "drive" || file["project"] == true })
}
/// A time of the agent's work, with its year.
fn exactly(at: f64, cx: &App) -> String {
    crate::review::exactly(at as i64, cx)
}

/// What a part of the page is about, and how many there are.
fn title(words: &str, count: usize, cx: &App) -> Div {
    let paint = cx.paint();
    let count = (count > 0).then(|| {
        row()
            .flex_none()
            .justify_center()
            .min_w(px(20.))
            .h(px(20.))
            .px(px(6.))
            .rounded(px(10.))
            .bg(paint.primary)
            .text_color(paint.on_primary)
            .text_size(px(12.))
            .says(count.to_string())
    });
    row()
        .gap(px(8.))
        .text_size(px(16.))
        .line_height(px(24.))
        .font_weight(MEDIUM)
        .says(cx.text(words))
        .children(count)
}
fn part(words: &str, lines: Vec<AnyElement>, cx: &App) -> Div {
    column()
        .py(px(16.))
        .gap(px(8.))
        .child(title(words, lines.len(), cx))
        .children(lines)
}
/// One thing of a part.
fn line(cx: &App) -> Div {
    row()
        .w_full()
        .flex_wrap()
        .gap_x(px(12.))
        .gap_y(px(8.))
        .min_h(px(48.))
        .p(px(14.))
        .rounded(px(12.))
        .bg(cx.paint().surface_container_low)
}
fn said(words: impl Into<SharedString>, under: Option<String>, cx: &App) -> Div {
    column()
        .flex_1()
        .min_w(px(200.))
        .gap(px(4.))
        .line_height(px(20.))
        .says(words.into())
        .children(under.map(|under| detail(under, cx).line_height(px(20.))))
}

fn head(board: &Board<Tasks>, read: &Standing, cx: &mut Context<Board<Tasks>>) -> AnyElement {
    let Standing { agent, status, .. } = read;
    let paint = cx.paint();
    let name = [("name", (&agent.name).into())];
    let stopped_here = match status.stop_source.as_deref() {
        Some(source) => source == "work",
        None => status.stopped_at.is_some(),
    };
    let may_go_on = status.state == "stopped" && stopped_here;
    let paused = status.stop_source.as_deref() == Some("account");
    let standing = if paused { "paused" } else { &status.state };
    let clear = gpui::transparent_black();
    let (ground, edge, ink) = match status.state.as_str() {
        "working" => (
            paint.secondary_container,
            clear,
            paint.on_secondary_container,
        ),
        "stopped" | "outOfBudget" | "notConfigured" => {
            (paint.error_container, clear, paint.on_error_container)
        }
        _ => (clear, paint.outline_variant, paint.on_surface_variant),
    };
    let next = status.next_wake.map(|next| {
        let zone = &status.hours.time_zone;
        let given = [
            ("time", time_in(next as i64, zone, cx.clock()).into()),
            ("zone", zone.into()),
        ];
        detail(cx.text_with("copilot.work.nextCheck", &given), cx).mt(px(6.))
    });
    let mut actions: Vec<AnyElement> = vec![];
    if is_running(status) {
        let stop = press("stop-work", "copilot.work.stop", cx)
            .icon(glyph("stop_circle"))
            .tip(cx.text("copilot.work.stopEffect"))
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| {
                board.act("", window, cx, |api| {
                    api.call::<AgentStop>(&AgentStopInput::default())
                });
            }));
        actions.push(stop.into_any_element());
    }
    if may_check(status) {
        let check = press("check-now", "copilot.work.checkNow", cx)
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| {
                board.act("", window, cx, |api| {
                    api.call::<AgentWake>(&AgentWakeInput::default())
                });
            }));
        actions.push(check.into_any_element());
    }
    if may_go_on {
        let go_on = press("resume-work", "copilot.work.resume", cx)
            .icon(glyph("play_arrow"))
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| {
                board.act("", window, cx, |api| {
                    api.call::<AgentResume>(&AgentResumeInput::default())
                });
            }));
        actions.push(go_on.into_any_element());
    }
    if paused {
        let agents = press("my-agents", "copilot.work.myAgents", cx)
            .on_click(|_, window, cx| open(Route::of(["agents"]), window, cx));
        actions.push(agents.into_any_element());
    }
    let chip = row()
        .relative()
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(edge)
        .bg(ground)
        .text_color(ink)
        .text_size(px(12.))
        .font_weight(MEDIUM)
        .says(cx.text(&format!("copilot.work.state.{standing}")))
        .named(format!("standing {standing}"));
    let state = row()
        .flex_wrap()
        .gap(px(8.))
        .mt(px(4.))
        .line_height(px(20.))
        .text_color(paint.on_surface_variant)
        .child(chip)
        .child(
            div()
                .max_w_full()
                .says(cx.text_with(&reason(status), &name)),
        );
    row()
        .w_full()
        .flex_wrap()
        .gap(px(16.))
        .px(px(24.))
        .py(px(20.))
        .rounded(px(16.))
        .bg(paint.surface_container_low)
        .child(standing_face(agent, &status.state, 56.))
        .child(
            column()
                .flex_1()
                .min_w(px(220.))
                .child(
                    div()
                        .text_size(px(22.))
                        .line_height(px(28.))
                        .says(agent.name.clone()),
                )
                .child(state)
                .children(next),
        )
        .child(row().flex_none().flex_wrap().gap(px(8.)).children(actions))
        .into_any_element()
}

fn failed_at(failure: &Failure, name: &str, cx: &mut Context<Board<Tasks>>) -> AnyElement {
    let month = failure.budget_period.as_deref() == Some("month");
    let kind = if month {
        "monthlyBudget"
    } else {
        &failure.kind
    };
    let subject = failure.subject.clone().unwrap_or_default();
    let given = [("name", name.into()), ("subject", subject.into())];
    let title = cx.text_with(&format!("copilot.work.failure.{kind}"), &given);
    let count = [("count", failure.count.into())];
    let mut under = cx
        .text_with("copilot.work.failureCount", &count)
        .to_string();
    if failure.paused {
        under = format!("{under} \u{b7} {}", cx.text("copilot.work.paused"));
    }
    let action = failure.action.as_ref();
    let told = action.is_some_and(|action| action.kind == "tellAdministrator");
    let told = told.then(|| detail(cx.text("copilot.work.tellAdministrator"), cx));
    let ask = action
        .filter(|action| action.kind == "requestAccess")
        .and_then(|action| action.resource.as_ref())
        .and_then(place);
    let ask = ask.map(|place| {
        press_first("ask-access", "copilot.work.askAccess", cx)
            .on_click(move |_, window, cx| open(place.clone(), window, cx))
    });
    let sign = symbol("error").size(px(18.)).flex_none();
    line(cx)
        .child(sign.text_color(cx.paint().error))
        .child(said(title, Some(under), cx).font_weight(MEDIUM))
        .children(ask)
        .children(told)
        .into_any_element()
}

/// For a person who has no agent: guests, and members of a workspace without one.
pub fn nobody(cx: &App) -> AnyElement {
    empty("app-agent", cx.text("copilot.work.proactiveOff"), None, cx).into_any_element()
}

/// A line above the conversations while the agent works on its own.
pub fn summary(status: &AgentStatusOutput, cx: &App) -> Option<AnyElement> {
    let work = status.current.first()?;
    let given = [
        ("name", (&status.agent.name).into()),
        ("work", (&work.prompt).into()),
    ];
    let text = cx.text_with("copilot.work.background", &given);
    let strip = note("progress_activity", text, Tone::Plain, cx)
        .font_weight(MEDIUM)
        .id("work-summary");
    Some(
        div()
            .relative()
            .child(strip.cursor_pointer().on_click(|_, window, cx| {
                open(Route::of(["copilot", "tasks"]), window, cx);
            }))
            .named("work-summary")
            .into_any_element(),
    )
}
