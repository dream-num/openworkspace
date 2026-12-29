//! The first section of a project: its briefing, what comes next, how the project stands, its files, its chat and the
//! records of it. The page's side is `ProjectOverview.tsx`, whose order and two columns these are.

mod focus;
mod metrics;
mod records;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Pixels, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use ows_api::projects::{self as api, project_get::Project, project_report_list::Report};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, When, Words, open, open_link,
    parts::{Pressed, Worded, column, glyph, measured, quiet, row, small_button, symbol},
};

use crate::{
    bits::{
        badge, event_ties, leads, line, on_day, place, short_day, short_time, small, soft_card,
        when, whose,
    },
    brief::Brief,
    checks::Checks,
    facts::requests,
    goal::{Goal, Record, Request, follow},
    materials::Materials,
    pulse::Pulse,
    reminders::Reminders,
    report,
    sources::{Item, Kind, dated, ms, start_of},
    suggest::Suggest,
    talk::Talk,
};
use metrics::State;

/// How far ahead the calendars are looked at.
const AHEAD: i32 = 30;
/// How narrow the column at the right may be, and from how much room on there is one. In less its cards follow the
/// others.
const SIDE: f32 = 322.;
const TWO: f32 = 740.;
/// What parts the columns and the cards.
const APART: f32 = 18.;

pub struct Overview {
    goal: Entity<Goal>,
    brief: Entity<Brief>,
    pulse: Entity<Pulse>,
    suggest: Entity<Suggest>,
    checks: Entity<Checks>,
    materials: Entity<Materials>,
    reminders: Entity<Reminders>,
    talk: Entity<Talk>,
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
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.observe(&reminders, |_, _, cx| cx.notify()),
            follow(&goal, cx, Self::read),
        ];
        let brief = cx.new(|cx| Brief::new(goal.clone(), cx));
        let mut overview = Self {
            pulse: cx.new(|cx| Pulse::new(goal.clone(), brief.clone(), window, cx)),
            suggest: cx.new(|cx| Suggest::new(goal.clone(), window, cx)),
            brief,
            checks: cx.new(|cx| Checks::new(goal.clone(), cx)),
            materials: cx.new(|cx| Materials::new(goal.clone(), cx)),
            talk: cx.new(|cx| Talk::new(goal.clone(), window, cx)),
            reminders,
            goal,
            reports: Loaded::Waiting,
            state: None,
            records: false,
            room: px(0.),
            _heard: heard,
        };
        overview.read(cx);
        overview
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::ProjectReportListInput {
            project_id: self.goal.read(cx).id.clone(),
        };
        cx.call::<api::ProjectReportList>(input, |this, answer, _| {
            this.reports.take(answer.map(|answer| answer.reports));
        });
    }

    /// How the requests of the project stand, and the last of them.
    fn draw_requests(&self, goal: &Project, asked: &[&Request], cx: &App) -> Option<Div> {
        let known = self.goal.read(cx).asked.ready()?;
        if known.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let of = |status: &str| asked.iter().filter(|one| one.status == status).count();
        let words = if asked.is_empty() {
            quiet(cx.text("projects.panel.unavailable"), cx)
        } else {
            let approved = cx.text_with(
                "projects.summary.approvalCount",
                &[("count", of("approved").into())],
            );
            let waits = cx.text("projects.summary.approvals");
            quiet(
                format!("{waits} \u{b7} {} \u{b7} {approved}", of("pending")),
                cx,
            )
        };
        let lines = asked.iter().take(4).enumerate().map(|(at, one)| {
            let who = (one.requester_id.as_str(), one.requester_name.as_str());
            let who = row()
                .ms(px(-2.))
                .gap(px(4.))
                .child(whose(("who", at), who, None, 20., cx))
                .child(small("\u{b7}", false, cx))
                .child(small(when(one.updated_at, cx), false, cx).flex_none());
            let (ground, ink) = match one.status.as_str() {
                "approved" => (paint.success_container, paint.on_success_container),
                "returned" => (paint.surface_tonal, paint.error),
                _ => (paint.surface_tonal, paint.on_surface_variant),
            };
            let state = cx.text(&format!("projects.approval.state.{}", one.status));
            let line = line(
                format!("request {}", one.title),
                sign(Kind::Request.icon(), at, cx),
                one.title.clone(),
                Some(who.into_any_element()),
                Some(badge(state, ground, ink).into_any_element()),
                Some(Route::of(["approvals", one.id.as_str()])),
                cx,
            );
            div()
                .when(at > 0, |line| line.border_t_1())
                .border_color(paint.outline_variant)
                .child(line)
        });
        Some(
            column()
                .relative()
                .child(heading(
                    cx.text("projects.summary.approvalProgress"),
                    leads(&goal.id, "approvals", "projects.summary.openApprovals", cx),
                ))
                .child(words)
                .children(lines.collect::<Vec<_>>())
                .named("approval-progress"),
        )
    }

    /// The reminders that came true, and what the calendars hold in the next thirty days.
    fn draw_weeks(&self, goal: &Project, events: &[Item], cx: &App) -> Option<Div> {
        let due = self.reminders.read(cx).due();
        if due.is_empty() && events.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let reminders = due.iter().take(2).enumerate().map(|(at, watch)| {
            line(
                format!("due {}", watch.condition_summary),
                sign("schedule", at, cx),
                watch.condition_summary.clone(),
                None,
                Some(small(cx.text("projects.summary.reminder"), false, cx).into_any_element()),
                None,
                cx,
            )
        });
        let lines = events.iter().take(3).map(|event| {
            let when = small(
                day_of(event.start.unwrap_or_default(), event.all_day, cx),
                false,
                cx,
            );
            let end = row()
                .gap(px(4.))
                .child(when)
                .children(event_ties(goal, event, cx));
            line(
                format!("event {}", event.title),
                sign(event.kind.icon(), 0, cx),
                event.title.clone(),
                None,
                Some(end.into_any_element()),
                way_of(goal, event, cx),
                cx,
            )
        });
        let lines = lines.collect::<Vec<_>>();
        let booked = events.iter().filter(|event| !event.booked.is_empty());
        let words = cx.text_with(
            "projects.summary.booked",
            &[("count", booked.count().into())],
        );
        let coming = (!lines.is_empty()).then(|| {
            column()
                .when(!due.is_empty(), |part| {
                    part.mt(px(12.)).pt(px(14.)).border_t_1()
                })
                .border_color(paint.outline_variant)
                .child(heading(
                    cx.text("projects.summary.schedule"),
                    quiet(words, cx),
                ))
                .children(lines)
        });
        Some(
            ruled(cx)
                .children(reminders.collect::<Vec<_>>())
                .children(coming)
                .named("coming"),
        )
    }
    /// What the calendars hold in the next thirty days.
    fn coming(&self, cx: &App) -> Vec<Item> {
        let now = cx.clock().now();
        let until = now.date().saturating_add(jiff::Span::new().days(AHEAD));
        let (now, until) = (
            now.timestamp().as_millisecond(),
            start_of(until, &cx.clock().zone),
        );
        let mut all = dated(&self.goal.read(cx).all());
        all.retain(|item| {
            let start = item.start.unwrap_or_default();
            item.kind != Kind::Task && item.end.unwrap_or(start) >= now && start < until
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
        let all = self.reports.ready().map_or(&[][..], Vec::as_slice);
        let title = cx.text_with(
            "projects.workspace.briefingsRailHeading",
            &[("count", all.len().into())],
        );
        let lines = all.iter().map(|one| draw_report(one, cx));
        let lines = lines.collect::<Vec<_>>();
        soft_card(cx)
            .py(px(12.))
            .child(side_head(title, row().children(add), cx))
            .children((!lines.is_empty()).then(|| column().gap(px(12.)).children(lines)))
            .named("reports")
    }
}

/// The name of a part of the page, and what leads on from it.
fn heading(title: impl Into<SharedString>, end: impl IntoElement) -> Div {
    row()
        .flex_wrap()
        .justify_between()
        .gap(px(8.))
        .mb(px(6.))
        .min_h(px(28.))
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .says(title.into()),
        )
        .child(end)
}
/// The name of a card at the right, which is quieter.
pub fn side_head(title: impl Into<SharedString>, end: impl IntoElement, cx: &App) -> Div {
    row()
        .flex_wrap()
        .justify_between()
        .gap(px(8.))
        .min_h(px(28.))
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .says(title.into()),
        )
        .text_color(cx.paint().on_surface_variant)
        .child(end)
}
/// A part under a hairline. The left column has no cards beside its first ones.
fn ruled(cx: &App) -> Div {
    column()
        .relative()
        .min_w_0()
        .pt(px(18.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
}
/// The sign at the start of a line, on a ground that changes from line to line.
fn sign(icon: &str, at: usize, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink) = if at.is_multiple_of(2) {
        (paint.primary_container, paint.on_primary_container)
    } else {
        (paint.success_container, paint.on_success_container)
    };
    row()
        .flex_none()
        .size(px(30.))
        .justify_center()
        .rounded(px(8.))
        .bg(ground)
        .child(symbol(icon).size(px(16.)).text_color(ink))
}
/// When something is: with its time, or as the day it takes whole.
fn day_of(at: i64, is_whole: bool, cx: &App) -> SharedString {
    if is_whole {
        short_day(at, cx).into()
    } else {
        short_time(at, cx)
    }
}
/// An event of the project opens in the project's own schedule, on its day.
fn way_of(goal: &Project, event: &Item, cx: &App) -> Option<Route> {
    let start = event.start.filter(|_| event.kind == Kind::Event);
    let Some(start) = start.filter(|_| goal.schedule_id.is_some()) else {
        return event.route.clone();
    };
    let day = cx.clock().at(start).date();
    let to = place(&goal.id, "progress").with("on", day.to_string());
    let linked = goal.of(Kind::Event);
    if !linked.iter().any(|one| one.resource.id == event.id) {
        return Some(to);
    }
    let to = to.with("event", &event.id);
    let occurrence = event.route.as_ref().and_then(|to| to.get("occurrence"));
    Some(match occurrence {
        Some(at) => to.with("occurrence", at),
        None => to,
    })
}

/// A report as a card that opens it.
pub fn draw_report(report: &Report, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let sources = cx.text_with(
        "projects.workspace.evidenceRefsCount",
        &[("count", report.evidence_refs.len().into())],
    );
    let when = ms(&report.created_at).map(|at| on_day(at, cx));
    let when = when.unwrap_or_default();
    let format = cx.text(&format!(
        "projects.workspace.reportFormat.{}",
        report.format
    ));
    let link = report.href.clone();
    let title = row()
        .items_start()
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .child(
            symbol(report::format_icon(&report.format))
                .size(px(16.))
                .mt(px(2.)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(ows_ui::MEDIUM)
                .says(report.title.clone()),
        );
    let format = badge(format, paint.primary_container, paint.on_primary_container);
    item(cx)
        .id(SharedString::from(format!("open report {}", report.id)))
        .role(gpui::Role::Link)
        .aria_label(report.title.clone())
        .hover(|item| item.bg(paint.surface_tonal))
        .pressed(paint.focus_ring)
        .on_click(move |_, window, cx| open_link(&link, window, cx))
        .child(
            row()
                .items_start()
                .justify_between()
                .gap(px(12.))
                .child(title)
                .child(format),
        )
        .child(quiet(format!("{sources} \u{b7} {when}"), cx))
        .named(format!("report {}", report.title))
        .into_any_element()
}
/// One thing in a card at the right.
pub fn item(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .relative()
        .gap(px(8.))
        .px(px(16.))
        .py(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
}

impl Render for Overview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.goal.read(cx);
        let Some(goal) = shown.ready() else {
            return column();
        };
        let tasks = shown.tasks(cx);
        let known = shown.asked.ready().cloned();
        let is_ready = shown.rows.ready().is_some() && known.is_some();
        let known = known.unwrap_or_default();
        let asked = requests(&known);
        let hidden = shown.all().iter().any(|row| row.item.is_none())
            || known.iter().any(|one| one.request.is_none());
        let hidden = (is_ready && hidden)
            .then(|| quiet(cx.text("projects.summary.unavailable"), cx).text_size(px(13.)));
        let events = self.coming(cx);
        let focus = is_ready.then(|| self.draw_focus(&goal, &tasks, &asked, cx));
        let metrics = column()
            .gap(px(APART))
            .min_w_0()
            .child(self.draw_tasks(&goal, &tasks, cx))
            .children(metrics::draw_plan(&goal, &tasks, cx));
        let checks = goal.open_findings_count > 0;
        let checks = checks.then(|| self.checks.clone().into_any_element());
        let context = heading(
            cx.text("projects.summary.context"),
            leads(&goal.id, "graph", "projects.plan.relations", cx),
        );
        let first = [checks, focus.map(IntoElement::into_any_element)];
        let first = first.into_iter().flatten();
        let told = [
            self.pulse.clone().into_any_element(),
            self.suggest.clone().into_any_element(),
        ];
        let work = [
            self.draw_requests(&goal, &asked, cx),
            self.draw_weeks(&goal, &events, cx),
            Some(context.mb_0()),
        ];
        let work = work
            .into_iter()
            .flatten()
            .map(IntoElement::into_any_element);
        let work = work.chain([
            self.materials.clone().into_any_element(),
            self.draw_records(&goal, &events, cx).into_any_element(),
        ]);
        let side = [
            self.talk.clone().into_any_element(),
            self.draw_reports(&goal, cx).into_any_element(),
            self.reminders.clone().into_any_element(),
        ];
        let layout = if self.room >= px(TWO) {
            let wide = ((self.room - px(APART)) / 3.).max(px(SIDE));
            let left = column()
                .flex_1()
                .min_w_0()
                .gap(px(APART))
                .children(first)
                .children(told)
                .children(work);
            let right = column().flex_none().w(wide).gap(px(APART));
            row()
                .items_start()
                .gap(px(APART))
                .child(left)
                .child(right.child(metrics).children(side))
        } else {
            // What is next and how the tasks stand come first, then everything else in its order.
            column()
                .gap(px(APART))
                .children(first)
                .child(metrics)
                .children(told)
                .children(work)
                .children(side)
        };
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, room.width) != room.width {
                cx.notify();
            }
        };
        column()
            .relative()
            .gap(px(16.))
            .child(measured(room, cx))
            .child(self.brief.clone())
            .children(hidden)
            .child(layout)
    }
}

/// A line that leads to a section, with what is in it.
fn to_section(
    goal: &Project,
    (section, icon): (&'static str, &str),
    title: SharedString,
    under: SharedString,
    at: usize,
    cx: &App,
) -> AnyElement {
    let name = format!("see {section}");
    line(
        name,
        sign(icon, at, cx),
        title,
        Some(small(under, false, cx).into_any_element()),
        Some(symbol("chevron_right").size(px(16.)).into_any_element()),
        Some(place(&goal.id, section)),
        cx,
    )
}
/// Opens a section of the project.
fn go(
    goal: &Project,
    section: &'static str,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + use<> {
    let to = place(&goal.id, section);
    move |_, window, cx| open(to.clone(), window, cx)
}
