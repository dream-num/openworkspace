//! The first section of a project: its briefing, the plan, what comes next, how the tasks and requests stand, the
//! next weeks, the files, the chat, and the records of it.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Pixels, Render,
    SharedString, Subscription, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_component::{Selectable, button::ButtonVariants};
use ows_api::projects::{self as api, project_get::Project, project_report_list::Report};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, When, Words,
    look::over,
    open, open_link,
    parts::{
        Pressed, Worded, card, chip, column, failed, glyph, measured, quiet, row, small_button,
        symbol, waiting_rows,
    },
};

use crate::{
    bits::{event_ties, head, leads, line, place, plain_chip, request_chip, small, told, whose},
    brief::Brief,
    checks::Checks,
    dashboard::change,
    facts::{Seen, facts, open_tasks, requests},
    goal::{Goal, Record, Request, follow, name_of, role_text},
    materials::Materials,
    plan,
    reminders::Reminders,
    report,
    sources::{Item, Kind, dated, ms},
    talk::Talk,
    updates::Updates,
};

const DAY: i64 = 86_400_000;
/// How wide the column at the right is.
const SIDE: f32 = 336.;
/// From how much room on it stands there. In less its cards follow the others.
const TWO: f32 = 760.;

/// The tasks by how they stand, in the order of the band under them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Done,
    Pending,
    Late,
}
const STATES: [(State, &str); 3] = [
    (State::Done, "done"),
    (State::Pending, "pending"),
    (State::Late, "late"),
];
fn state_of(task: &Item, now: i64) -> State {
    if task.done() {
        State::Done
    } else if task.due.is_some_and(|due| due < now) {
        State::Late
    } else {
        State::Pending
    }
}

pub struct Overview {
    goal: Entity<Goal>,
    brief: Entity<Brief>,
    checks: Entity<Checks>,
    materials: Entity<Materials>,
    reminders: Entity<Reminders>,
    talk: Entity<Talk>,
    updates: Entity<Updates>,
    reports: Loaded<Vec<Report>>,
    /// Which tasks are listed under the counts.
    state: Option<State>,
    records: bool,
    /// How wide the page is.
    room: Pixels,
    _heard: [Subscription; 3],
}
impl Overview {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reminders = cx.new(|cx| Reminders::new(goal.clone(), cx));
        let heard = [
            cx.observe(&goal, |this: &mut Self, _, cx| {
                this.warn(cx);
                cx.notify();
            }),
            cx.observe(&reminders, |_, _, cx| cx.notify()),
            follow(&goal, cx, Self::read),
        ];
        let mut overview = Self {
            brief: cx.new(|cx| Brief::new(goal.clone(), cx)),
            checks: cx.new(|cx| Checks::new(goal.clone(), cx)),
            materials: cx.new(|cx| Materials::new(goal.clone(), cx)),
            talk: cx.new(|cx| Talk::new(goal.clone(), window, cx)),
            updates: cx.new(|cx| Updates::new(goal.clone(), window, cx)),
            reminders,
            goal,
            reports: Loaded::Waiting,
            state: None,
            records: false,
            room: px(0.),
            _heard: heard,
        };
        overview.read(cx);
        overview.warn(cx);
        overview
    }
    /// Tells the progress what stands out as a risk, which a manager sees before they share an update.
    fn warn(&mut self, cx: &mut Context<Self>) {
        let goal = self.goal.read(cx);
        let Some(record) = goal.ready() else { return };
        let (now, asked) = (cx.clock().now(), goal.asked.ready().cloned());
        let ready = asked.is_some() && matches!(goal.rows, Loaded::Ready(_));
        let seen = Seen {
            goal: &record,
            tasks: &goal.tasks(cx),
            asked: &asked.unwrap_or_default(),
            files: &[],
            now: now.timestamp().as_millisecond(),
            today: now.date(),
            zone: &cx.clock().zone,
            looked: 0,
        };
        let risk = facts(&seen).into_iter().find(|fact| fact.kind == "risk");
        let risk = risk.map(|fact| {
            let said = [
                ("title", fact.title.as_str().into()),
                ("after", fact.after.as_str().into()),
            ];
            cx.text_with(fact.text, &said)
        });
        self.updates
            .update(cx, |updates, cx| updates.warn(risk, ready, cx));
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::ProjectReportListInput {
            project_id: self.goal.read(cx).id.clone(),
        };
        cx.call::<api::ProjectReportList>(input, |this, answer, _| {
            this.reports.take(answer.map(|answer| answer.reports));
        });
    }

    /// What the project is for, as its people wrote it, and until when.
    fn draw_about(&self, goal: &Project, cx: &App) -> Option<Div> {
        let about = goal.summary.as_deref().map(str::trim);
        let about = about.filter(|words| !words.is_empty());
        let due = goal.deadline().map(|at| {
            let late = goal.active() && at < cx.clock().now().timestamp().as_millisecond();
            let when = [("when", cx.long(at).into())];
            row()
                .gap(px(4.))
                .when(late, |due| due.text_color(cx.paint().error))
                .child(symbol("schedule").size(px(16.)))
                .child(cx.text_with("projects.workspace.deadlineDue", &when))
        });
        (about.is_some() || due.is_some()).then(|| {
            column()
                .gap(px(4.))
                .text_color(cx.paint().on_surface_variant)
                .children(due)
                .children(about.map(|words| div().child(words.to_owned())))
        })
    }

    /// The one thing to do now: a request that came back, the next task, or a request that waits.
    fn draw_next(&self, goal: &Project, tasks: &[Item], asked: &[&Request], cx: &App) -> Div {
        let paint = cx.paint();
        let now = cx.clock().now().timestamp().as_millisecond();
        let back = asked.iter().find(|one| one.status == "returned");
        let open_ones = open_tasks(tasks);
        let waits = asked.iter().find(|one| one.status == "pending");
        let request = back.or(if open_ones.is_empty() { waits } else { None });
        let icon = match request {
            Some(_) => "assignment",
            None => "checklist",
        };
        let next = if let Some(request) = request {
            let status = cx.text(&format!("projects.approval.state.{}", request.status));
            let who = (request.requester_id.clone(), request.requester_name.clone());
            let to = Route::of(["approvals", request.id.as_str()]);
            Some((
                request.title.clone(),
                status,
                back.is_some(),
                Some(who),
                Some(to),
                None,
            ))
        } else {
            open_ones.first().map(|task| {
                let late = task.due.is_some_and(|due| due < now);
                // An hour alone does not say of which day it is.
                let when = |due| {
                    let clock = cx.clock();
                    if clock.at(due).date() == clock.now().date() {
                        return format!("{} {}", cx.text("ui.today"), clock.time(due)).into();
                    }
                    cx.long(due)
                };
                let status = match task.due {
                    None => cx.text("projects.summary.openTask"),
                    Some(due) if late => format!(
                        "{} \u{b7} {}",
                        cx.text("projects.summary.overdue"),
                        when(due)
                    )
                    .into(),
                    Some(due) => when(due),
                };
                let who = task
                    .assignee
                    .as_ref()
                    .map(|one| (one.id.clone(), one.name.clone()));
                (
                    task.title.clone(),
                    status,
                    late,
                    who,
                    task.route.clone(),
                    task.notes.clone(),
                )
            })
        };
        let label = row()
            .gap(px(8.))
            .text_size(px(13.))
            .font_weight(MEDIUM)
            .text_color(paint.primary)
            .child(symbol(icon).size(px(18.)))
            .child(cx.text("projects.summary.next"));
        let body = match next {
            Some((title, status, urgent, who, to, notes)) => {
                let face = who.map(|(id, name)| {
                    // The face begins where the words do.
                    let who = whose("next-who", (&id, &name), None, 20., cx);
                    row().ml(px(-2.)).child(who)
                });
                let notes = notes
                    .filter(|notes| !notes.trim().is_empty())
                    .map(|notes| div().line_clamp(2).text_ellipsis().child(quiet(notes, cx)));
                column()
                    .id("next-up")
                    .relative()
                    .gap(px(6.))
                    .pressed(paint.focus_ring)
                    .on_click(move |_, window, cx| {
                        if let Some(to) = &to {
                            open(to.clone(), window, cx);
                        }
                    })
                    .child(row().justify_between().gap(px(8.)).child(label).child(chip(
                        status,
                        if urgent {
                            paint.error_container
                        } else {
                            paint.surface_container_high
                        },
                        if urgent {
                            paint.on_error_container
                        } else {
                            paint.on_surface_variant
                        },
                    )))
                    .child(
                        div()
                            .text_size(px(20.))
                            .line_height(px(28.))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .children(notes)
                    .children(face)
                    .named("next-up")
                    .into_any_element()
            }
            None => column()
                .gap(px(6.))
                .child(label)
                .child(quiet(cx.text("projects.summary.noAction"), cx))
                .into_any_element(),
        };
        let schedule = if goal.editable() && tasks.is_empty() {
            "projects.summary.start"
        } else {
            "projects.summary.allTasks"
        };
        let way = |section: &'static str, icon: &str, label: &str| {
            let to = place(&goal.id, section);
            small_button(SharedString::from(format!("to {section} {label}")))
                .icon(glyph(icon))
                .worded(cx.text(label))
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("to {section}"))
        };
        // The one card with a color of its own: what is done next is seen first.
        card(cx)
            .relative()
            .p(px(16.))
            .gap(px(16.))
            .justify_between()
            .bg(linear_gradient(
                100.,
                linear_color_stop(over(paint.primary, 0.14, paint.card), 0.),
                linear_color_stop(paint.card, 1.),
            ))
            .child(rings(paint.primary))
            .child(body)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(way("progress", "calendar_month", schedule))
                    .child(way("communication", "chat", "projects.summary.activity")),
            )
    }

    fn draw_tasks(&self, goal: &Project, tasks: &[Item], cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let now = cx.clock().now().timestamp().as_millisecond();
        let color = |state: State| match state {
            State::Done => paint.success,
            State::Pending => paint.warning,
            State::Late => paint.error,
        };
        let of = |state: State| {
            tasks
                .iter()
                .filter(move |task| state_of(task, now) == state)
        };
        let counts = STATES.map(|(state, name)| {
            let count = of(state).count();
            let on = self.state == Some(state);
            column()
                .id(name)
                .relative()
                .flex_1()
                .items_center()
                .px(px(8.))
                .py(px(8.))
                .rounded(px(6.))
                .when(on, |one| one.bg(paint.primary_container))
                .when(count > 0 || on, |one| {
                    one.pressed(paint.focus_ring)
                        .when(!on, |one| one.hover(|one| one.bg(paint.state_hover)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state = Some(state).filter(|state| this.state != Some(*state));
                            cx.notify();
                        }))
                })
                .child(
                    div()
                        .text_size(px(24.))
                        .line_height(px(32.))
                        .font_weight(FontWeight::BOLD)
                        .when(count == 0, |none| none.text_color(paint.on_surface_muted))
                        .child(count.to_string()),
                )
                .child(
                    row()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .child(div().size(px(8.)).rounded_full().bg(color(state)))
                        .child(cx.text(&format!("projects.summary.{name}"))),
                )
                .named(format!("tasks {name}"))
        });
        let band = (!tasks.is_empty()).then(|| {
            let parts = STATES.map(|(state, _)| {
                let share = of(state).count() as f32 / tasks.len() as f32;
                (share > 0.).then(|| {
                    div()
                        .h_full()
                        .rounded_full()
                        .flex_grow(share)
                        .flex_basis(px(0.))
                        .bg(color(state))
                })
            });
            row()
                .h(px(8.))
                .gap(px(2.))
                .children(parts.into_iter().flatten())
        });
        let left = tasks.iter().filter(|task| !task.done()).count();
        let words = (!tasks.is_empty()).then(|| {
            let words = cx.text_with("projects.summary.taskCount", &[("count", left.into())]);
            small(words, false, cx)
        });
        let listed = self.state.map(|state| {
            let lines = of(state).map(|task| {
                let late = state == State::Late;
                let due = task
                    .due
                    .map(|due| small(cx.short(due), late, cx).into_any_element());
                let face = task.assignee.as_ref().map(|one| {
                    let who = whose("who", (&one.id, &one.name), None, 20., cx);
                    row().ml(px(-2.)).child(who).into_any_element()
                });
                line(
                    format!("task {}", task.title),
                    symbol("checklist").size(px(16.)),
                    task.title.clone(),
                    face,
                    due,
                    task.route.clone(),
                    cx,
                )
            });
            column().children(lines.collect::<Vec<_>>())
        });
        card(cx)
            .p(px(16.))
            .gap(px(12.))
            .child(head(
                cx.text("projects.summary.tasks"),
                leads(&goal.id, "progress", "projects.summary.manage", cx),
            ))
            .child(row().gap(px(4.)).children(counts))
            .children(band)
            .children(words)
            .children(listed)
    }

    fn draw_requests(&self, goal: &Project, asked: &[&Request], cx: &App) -> Option<Div> {
        let known = self.goal.read(cx).asked.ready()?;
        if known.is_empty() {
            return None;
        }
        let of = |status: &str| asked.iter().filter(|one| one.status == status).count();
        let words = if asked.is_empty() {
            cx.text("projects.panel.unavailable").to_string()
        } else {
            let approved = cx.text_with(
                "projects.summary.approvalCount",
                &[("count", of("approved").into())],
            );
            let waits = cx.text("projects.summary.approvals");
            format!("{waits} \u{b7} {} \u{b7} {approved}", of("pending"))
        };
        let lines = asked.iter().take(4).map(|one| {
            let who = (one.requester_id.as_str(), one.requester_name.as_str());
            let when = format!("\u{b7} {}", cx.short(one.updated_at));
            let who = row()
                .ml(px(-2.))
                .gap(px(4.))
                .child(whose("who", who, None, 20., cx))
                .child(small(when, false, cx).flex_none());
            line(
                format!("request {}", one.title),
                symbol(Kind::Request.icon()).size(px(16.)),
                one.title.clone(),
                Some(who.into_any_element()),
                Some(request_chip(&one.status, cx).into_any_element()),
                Some(Route::of(["approvals", one.id.as_str()])),
                cx,
            )
        });
        Some(
            card(cx)
                .p(px(16.))
                .gap(px(8.))
                .child(head(
                    cx.text("projects.summary.approvalProgress"),
                    leads(&goal.id, "approvals", "projects.summary.openApprovals", cx),
                ))
                .child(small(words, false, cx))
                .children(lines.collect::<Vec<_>>()),
        )
    }

    fn draw_weeks(&self, goal: &Project, cx: &App) -> Option<Div> {
        let due = self.reminders.read(cx).due();
        let events = self.coming(cx);
        if due.is_empty() && events.is_empty() {
            return None;
        }
        let reminders = due.iter().take(2).map(|watch| {
            line(
                format!("due {}", watch.condition_summary),
                symbol("schedule").size(px(18.)),
                watch.condition_summary.clone(),
                None,
                Some(small(cx.text("projects.summary.reminder"), true, cx).into_any_element()),
                None,
                cx,
            )
        });
        let lines = events.iter().take(3).map(|event| {
            let at = event.start.unwrap_or_default();
            let when = if event.all_day {
                cx.clock().date(at)
            } else {
                cx.long(at).to_string()
            };
            line(
                format!("event {}", event.title),
                symbol(event.kind.icon()).size(px(18.)),
                event.title.clone(),
                Some(small(when, false, cx).into_any_element()),
                event_ties(goal, event, cx),
                event.route.clone(),
                cx,
            )
        });
        let booked = events
            .iter()
            .filter(|event| !event.booked.is_empty())
            .count();
        let words = cx.text_with("projects.summary.booked", &[("count", booked.into())]);
        Some(
            card(cx)
                .p(px(16.))
                .gap(px(8.))
                .child(head(
                    cx.text("projects.summary.schedule"),
                    leads(&goal.id, "progress", "projects.summary.manageSchedule", cx),
                ))
                .children((!events.is_empty()).then(|| small(words, false, cx)))
                .children(reminders.collect::<Vec<_>>())
                .children(lines.collect::<Vec<_>>()),
        )
    }
    /// What the calendars hold in the next thirty days.
    fn coming(&self, cx: &App) -> Vec<Item> {
        let now = cx.clock().now().timestamp().as_millisecond();
        let mut all = dated(&self.goal.read(cx).all());
        all.retain(|item| {
            let start = item.start.unwrap_or_default();
            item.kind != Kind::Task && item.end.unwrap_or(start) >= now && start < now + 30 * DAY
        });
        all.sort_by_key(|item| item.start);
        all
    }

    fn draw_reports(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let add = goal.editable().then(|| {
            small_button("new-report")
                .icon(glyph("add").size(px(16.)))
                .worded(cx.text("projects.workspace.generateReportShort"))
                .on_click(cx.listener(|this, _, window, cx| report::open(&this.goal, window, cx)))
                .named("new-report")
        });
        let count = self.reports.ready().map_or(0, Vec::len);
        let title = cx.text_with(
            "projects.workspace.briefingsRailHeading",
            &[("count", count.into())],
        );
        let body = match &self.reports {
            Loaded::Waiting => waiting_rows(1),
            Loaded::Failed(error) => failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx),
            Loaded::Ready(all) => column().children(
                all.iter()
                    .map(|one| draw_report(one, cx))
                    .collect::<Vec<_>>(),
            ),
        };
        card(cx)
            .p(px(16.))
            .gap(px(8.))
            .child(head(title, row().children(add)))
            .child(body)
    }

    fn draw_records(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let toggle = small_button("records")
            .ghost()
            .ml(px(-10.))
            .icon(
                glyph(if self.records {
                    "keyboard_arrow_down"
                } else {
                    "chevron_right"
                })
                .size(px(18.)),
            )
            .worded(cx.text("projects.summary.records"))
            .selected(self.records)
            .on_click(cx.listener(|this, _, _, cx| {
                this.records = !this.records;
                cx.notify();
            }))
            .named("records");
        let whole = column().gap(px(12.)).child(row().child(toggle));
        if !self.records {
            return whole;
        }
        let checks = (goal.open_findings_count == 0).then(|| self.checks.clone());
        let owner = goal
            .participants
            .iter()
            .filter(|one| one.user_id == goal.owner_id);
        let others = goal
            .participants
            .iter()
            .filter(|one| one.user_id != goal.owner_id);
        let people = owner.chain(others).take(4).map(|one| {
            let name = name_of(one);
            let mut words = role_text(&one.role, cx).to_string();
            if let Some(duty) = one.responsibility.as_ref().filter(|duty| !duty.is_empty()) {
                words.push_str(&format!(" \u{b7} {duty}"));
            }
            row()
                .id(SharedString::from(format!("member {name}")))
                .relative()
                .min_h(px(44.))
                .gap(px(12.))
                .ml(px(-2.))
                .justify_between()
                .child(whose("who", (&one.user_id, &name), None, 32., cx))
                .child(small(words, false, cx).min_w_0())
                .named(format!("member {name}"))
        });
        let title = format!(
            "{} \u{b7} {}",
            cx.text("projects.summary.people"),
            goal.participants.len()
        );
        let people = card(cx)
            .p(px(16.))
            .gap(px(4.))
            .child(head(
                title,
                leads(&goal.id, "people", "projects.summary.roles", cx),
            ))
            .children(people.collect::<Vec<_>>());
        let rows = self.goal.read(cx).all();
        let past = rows.iter().filter(|row| row.kind == Kind::Reference);
        let past = past.filter_map(|row| row.item.as_ref()).map(|item| {
            line(
                format!("past {}", item.title),
                symbol("folder_special").size(px(18.)),
                item.title.clone(),
                None,
                None,
                item.route.clone(),
                cx,
            )
        });
        let past = past.collect::<Vec<_>>();
        let past = (!past.is_empty()).then(|| {
            card(cx)
                .p(px(16.))
                .gap(px(4.))
                .child(head(cx.text("projects.nav.reference"), div()))
                .children(past)
        });
        whole
            .children(checks)
            .children(self.draw_changes(goal, cx))
            .child(people)
            .children(past)
    }
    /// What was linked last, and by whom.
    fn draw_changes(&self, goal: &Project, cx: &App) -> Option<Div> {
        let shown = self.goal.read(cx);
        let (rows, files) = (
            shown.all(),
            shown.files.ready().cloned().unwrap_or_default(),
        );
        let mut all = goal.bindings.iter().filter_map(|binding| {
            let item = rows.iter().find(|row| row.binding.id == binding.id);
            let title = item
                .and_then(|row| row.item.as_ref().map(|item| item.title.clone()))
                .or_else(|| {
                    files
                        .get(&binding.resource.id)
                        .map(|file| file.name.clone())
                })?;
            Some((title, binding, ms(&binding.added_at)?))
        });
        let mut all = all.by_ref().collect::<Vec<_>>();
        all.sort_by_key(|one| std::cmp::Reverse(one.2));
        let lines = all.iter().take(3).map(|(title, binding, at)| {
            let who = goal.person(&binding.added_by).map(name_of);
            let who = who.unwrap_or_else(|| cx.text("projects.summary.member").to_string());
            let who = whose("who", (&binding.added_by, &who), None, 20., cx);
            let words = told(who, "projects.summary.linked", &[("title", title)], cx);
            row()
                .id(SharedString::from(binding.id.clone()))
                .relative()
                .min_h(px(44.))
                .gap(px(12.))
                .ml(px(-2.))
                .child(words.flex_1())
                .child(small(cx.short(*at), false, cx).flex_none())
                .named(format!("change {title}"))
        });
        let lines = lines.collect::<Vec<_>>();
        (!lines.is_empty()).then(|| {
            card(cx)
                .p(px(16.))
                .gap(px(4.))
                .child(head(cx.text("projects.summary.recent"), div()))
                .children(lines)
        })
    }
}

/// A report as a line that opens it.
pub fn draw_report(report: &Report, cx: &App) -> AnyElement {
    let sources = cx.text_with(
        "projects.workspace.evidenceRefsCount",
        &[("count", report.evidence_refs.len().into())],
    );
    let when = ms(&report.created_at)
        .map(|at| cx.short(at))
        .unwrap_or_default();
    let format = cx.text(&format!(
        "projects.workspace.reportFormat.{}",
        report.format
    ));
    let link = report.href.clone();
    div()
        .id(SharedString::from(format!("open report {}", report.id)))
        .pressed(cx.paint().focus_ring)
        .on_click(move |_, window, cx| open_link(&link, window, cx))
        .child(line(
            format!("report {}", report.title),
            symbol(report::format_icon(&report.format)).size(px(18.)),
            report.title.clone(),
            Some(small(format!("{sources} \u{b7} {when}"), false, cx).into_any_element()),
            Some(plain_chip(format, cx).into_any_element()),
            None,
            cx,
        ))
        .into_any_element()
}

/// Quiet rings in the corner of the card, as the page draws them: they fill what its few words leave free, and grow
/// fainter the farther they are out.
fn rings(color: gpui::Hsla) -> Div {
    const RINGS: usize = 24;
    let rings = (1..RINGS).map(|at| {
        let radius = at as f32 * 8.;
        div()
            .absolute()
            .right(px(32. - radius))
            .top(px(32. - radius))
            .size(px(radius * 2.))
            .rounded_full()
            .border_1()
            .border_color(color.opacity(0.18 * (1. - at as f32 / RINGS as f32)))
    });
    div().absolute().inset_0().overflow_hidden().children(rings)
}

impl Render for Overview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.goal.read(cx);
        let Some(goal) = shown.ready() else {
            return column();
        };
        let tasks = shown.tasks(cx);
        let asked = shown.asked.ready().cloned().unwrap_or_default();
        let asked = requests(&asked);
        let hidden = shown.all().iter().any(|row| row.item.is_none())
            || shown
                .asked
                .ready()
                .is_some_and(|all| all.iter().any(|one| one.request.is_none()));
        let hidden = hidden.then(|| quiet(cx.text("projects.summary.unavailable"), cx));
        let edit = goal.manages() && goal.active() && goal.plan().objective.is_none();
        let edit = edit.then(|| {
            let entity = self.goal.clone();
            small_button("write-objective")
                .worded(cx.text("projects.edit"))
                .on_click(move |_, window, cx| change(&entity, window, cx))
        });
        let checks = (goal.open_findings_count > 0).then(|| self.checks.clone());
        let two = self.room >= px(TWO);
        let side = |card: Div| {
            if two {
                card.flex_none().w(px(SIDE))
            } else {
                card.w_full()
            }
        };
        let line = || if two { row().items_start() } else { column() }.gap(px(16.));
        // What is done next stands beside how the tasks stand. While these are listed the first keeps its height.
        let next = self.draw_next(&goal, &tasks, &asked, cx);
        let first = line()
            .when(two && self.state.is_none(), |first| first.items_stretch())
            .child(next.when(two, |next| next.flex_1().min_w_0()))
            .child(side(self.draw_tasks(&goal, &tasks, cx)));
        let left = column()
            .when(two, |left| left.flex_1())
            .min_w_0()
            .gap(px(16.))
            .children(checks)
            .children(self.draw_requests(&goal, &asked, cx))
            .children(self.draw_weeks(&goal, cx))
            .child(self.materials.clone())
            .child(self.draw_records(&goal, cx));
        let right = side(column())
            .gap(px(16.))
            .child(self.talk.clone())
            .child(self.draw_reports(&goal, cx))
            .child(self.reminders.clone());
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, room.width) != room.width {
                cx.notify();
            }
        };
        column()
            .relative()
            .gap(px(16.))
            .child(measured(room, cx))
            .children(self.draw_about(&goal, cx))
            .child(self.brief.clone())
            .children(hidden)
            .children(plan::summary(&goal, &tasks, edit, cx))
            .child(first)
            .child(self.updates.clone())
            .child(line().child(left).child(right))
    }
}
