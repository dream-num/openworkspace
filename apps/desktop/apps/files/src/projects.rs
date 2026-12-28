//! The projects a file belongs to, as the page has them over an editor (`modules/projects/client/EditorGoalBar.tsx`):
//! the way to a project, the version that is kept for it, and what a report was made from.

use crate::editor::small_caret;
use gpui::{
    Anchor, AnyElement, App, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Task, div, prelude::*, px,
};
use gpui_component::{
    Sizable, button::ButtonVariants, popover::Popover, scroll::ScrollableElement, spinner::Spinner,
};
use jiff::Timestamp;
use ows_api::{
    calendar::{EventGet, EventGetInput, EventList, EventListInput, event_list::Occurrence},
    drive::{FileLock, FileLockInput},
    office::{VersionCurrent, VersionCurrentInput},
    projects::{
        IdentityMe, IdentityMeInput, IdentityMeOutput, ProjectBind, ProjectBindInput,
        ProjectReportResource, ProjectReportResourceInput,
        identity_me::{ActiveGoal, BindingTarget},
        project_bind,
        project_report_resource::Report,
    },
};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, When, Words, Workspace,
    cut::cut,
    open,
    parts::{Pressed, Worded, base_button, column, row, symbol, wide},
    tip::Tip,
    workspace::open_link,
};
use std::{collections::BTreeSet, time::Duration};

/// What the project calls these.
const FILE: &str = "drive.file";
const EVENT: &str = "calendar.event";
const CALENDAR: &str = "calendar.calendar";
/// The room of the button without its word, and beside it.
const MARK: f32 = 32.;
const AROUND: f32 = 54.;
/// Up to here the page shows the mark alone.
const NARROW: f32 = 1080.;

/// What the button opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shows {
    Project,
    Choice,
    Sources,
}

pub(crate) struct Linked {
    file: String,
    name: SharedString,
    projects: Vec<ActiveGoal>,
    /// The workspace they are in, which a binding names.
    workspace: Option<String>,
    /// The project that is meant, where the file is in several of them, and whether the person said so.
    chosen: Option<String>,
    by_hand: bool,
    /// The day's schedule was looked at for the one that is meant.
    known: bool,
    report: Option<Report>,
    open: bool,
    shows: Shows,
    /// What is being done.
    busy: Option<&'static str>,
    /// What came of it, and whether it is a problem.
    said: Option<(SharedString, bool)>,
    /// Looks at the schedule again when the meeting ends.
    later: Option<Task<()>>,
    _heard: Subscription,
}

impl Linked {
    pub fn new(file: String, name: SharedString, cx: &mut Context<Self>) -> Self {
        let heard = cx.follow(&["projects."], |this: &mut Self, cx| this.read(cx));
        let mut linked = Self {
            file,
            name,
            projects: vec![],
            workspace: None,
            chosen: None,
            by_hand: false,
            known: false,
            report: None,
            open: false,
            shows: Shows::Project,
            busy: None,
            said: None,
            later: None,
            _heard: heard,
        };
        if !Workspace::of(cx).has("projects") {
            return linked;
        }
        linked.read(cx);
        let input = ProjectReportResourceInput {
            resource: project_bind::Resource {
                workspace: None,
                r#type: FILE.into(),
                id: linked.file.clone(),
            },
        };
        cx.call::<ProjectReportResource>(input, |this, answer, cx| {
            this.report = answer.ok().and_then(|answer| answer.report);
            cx.notify();
        });
        linked
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let target = target(FILE, &self.file);
        let input = IdentityMeInput {
            binding_targets: Some(vec![target]),
        };
        cx.call::<IdentityMe>(input, |this, answer, cx| {
            let Ok(me) = answer else { return };
            this.workspace = Some(me.workspace_id);
            let mut projects = me.active_goals;
            projects.retain(|one| holds(one, FILE, &this.file));
            let same = projects
                .iter()
                .map(|one| &one.id)
                .eq(this.projects.iter().map(|one| &one.id));
            this.projects = projects;
            if !same {
                (this.chosen, this.by_hand, this.known) = (None, false, false);
                this.look_at_schedule(me.user_id, cx);
            }
            cx.notify();
        });
    }
    /// Of several projects the one is meant whose meeting the person is in now.
    fn look_at_schedule(&mut self, me: String, cx: &mut Context<Self>) {
        self.later = None;
        if self.projects.len() < 2 {
            self.known = true;
            return;
        }
        let ids: Vec<_> = self.projects.iter().map(|one| one.id.clone()).collect();
        let now = cx.clock().now().timestamp().as_millisecond();
        let who = me.clone();
        let work = move |api: Api| scheduled(&api, &who, &ids, now);
        cx.work(work, move |this, found, cx| {
            this.known = true;
            // A workspace without a calendar leaves the choice to the person.
            if let Ok(Some((project, until))) = found
                && !this.by_hand
            {
                this.chosen = project;
                let rest = Duration::from_millis((until - now).max(0) as u64 + 50);
                this.later = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(rest).await;
                    let _ = this.update(cx, |this, cx| {
                        if !this.by_hand && this.busy.is_none() {
                            this.look_at_schedule(me, cx);
                        }
                    });
                }));
            }
            cx.notify();
        });
    }

    fn project(&self) -> Option<&ActiveGoal> {
        match &self.projects[..] {
            [one] => Some(one),
            all => {
                let chosen = self.chosen.as_ref()?;
                all.iter().find(|one| one.id == *chosen)
            }
        }
    }
    fn has_projects(&self) -> bool {
        self.project().is_some() || (self.projects.len() > 1 && self.known)
    }

    /// How much of the head it takes, where that is `whole` wide.
    pub fn width(&self, whole: f32, is_board: bool, cx: &App) -> f32 {
        if !self.has_projects() && self.report.is_none() {
            0.
        } else if whole <= NARROW || is_board {
            MARK
        } else {
            wide(&self.label(cx), 13., MEDIUM, cx).ceil() + AROUND
        }
    }
    fn label(&self, cx: &App) -> SharedString {
        match &self.report {
            Some(report) if !self.has_projects() => sources(report, cx),
            _ => cx.text("files.project.label"),
        }
    }

    /// Keeps the version of now for the project, and closes the file to changes where that is asked.
    fn pin(&mut self, locks: bool, cx: &mut Context<Self>) {
        let Some(project) = self.project().cloned() else {
            return;
        };
        self.busy = Some(if locks { "lock" } else { "pin" });
        self.said = None;
        cx.notify();
        let (file, name) = (self.file.clone(), self.name.to_string());
        let workspace = self.workspace.clone();
        let work = move |api: Api| -> Answer<Option<i64>> {
            let input = VersionCurrentInput { id: file.clone() };
            let now = api.call::<VersionCurrent>(&input).ok();
            let native = now.as_ref().and_then(|now| now.native_revision);
            let shared = native.map(|native| format!("collab:{native}"));
            let stands = now.as_ref().map(|now| now.content_revision.to_string());
            let input = ProjectBindInput {
                project_id: project.id,
                resource: project_bind::Resource {
                    workspace,
                    r#type: FILE.into(),
                    id: file.clone(),
                },
                binding_role: "primary_artifact".into(),
                title: Some(name),
                pinned_revision: match locks {
                    true => shared.clone(),
                    false => shared.clone().or(stands),
                },
                pinned_native_revision: native,
                ..ProjectBindInput::default()
            };
            api.call::<ProjectBind>(&input)?;
            if locks {
                let reason = match shared {
                    Some(shared) => format!("{shared} \u{b7} {}", project.title),
                    None => project.title,
                };
                let input = FileLockInput {
                    id: file,
                    reason: Some(reason),
                };
                api.call::<FileLock>(&input)?;
            }
            Ok(now.and_then(|now| now.version_number))
        };
        cx.work(work, move |this, answer, cx| {
            this.busy = None;
            this.said = Some(match answer {
                Ok(_) if locks => (cx.text("files.project.locked"), false),
                Ok(Some(version)) => {
                    let given = [("version", version.into())];
                    (cx.text_with("files.project.pinned", &given), false)
                }
                Ok(None) => (cx.text("files.project.pinnedCurrent"), false),
                Err(error) => (cx.problem(&error), true),
            });
            this.read(cx);
            cx.notify();
        });
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.notify();
    }

    /// The button at the end of the head, and what it opens. Nothing where the file is in no project and no report.
    pub fn draw(this: &Entity<Self>, whole: f32, is_board: bool, cx: &App) -> Option<AnyElement> {
        let linked = this.read(cx);
        let taken = linked.width(whole, is_board, cx);
        if taken == 0. {
            return None;
        }
        let paint = cx.paint();
        let label = linked.label(cx);
        let icon = if linked.has_projects() {
            "folder_special"
        } else {
            "menu_book"
        };
        let ink = paint.on_surface_variant;
        let words = (taken > MARK).then(|| {
            let words = div().text_size(px(13.)).line_height(px(20.));
            words.font_weight(MEDIUM).child(label.clone())
        });
        let has_words = words.is_some();
        let button = base_button("projects")
            .ghost()
            .bg(paint.surface_tonal)
            .text_color(ink)
            .h(px(MARK))
            .w(px(taken))
            .p_0()
            .rounded_full()
            .accessibility_label(label.clone())
            .when(!has_words, |button| button.tip(label))
            .child(
                row()
                    .gap(px(5.))
                    .child(symbol(icon).size(px(18.)))
                    .children(words)
                    .when(has_words, |row| row.child(small_caret(16.))),
            );
        let (turned, shown) = (this.clone(), this.clone());
        let offered = Popover::new("projects-menu")
            .anchor(Anchor::TopRight)
            .p(px(14.))
            .rounded(px(12.))
            .open(linked.open)
            .on_open_change(move |open, _, cx| {
                turned.update(cx, |this, cx| {
                    this.open = *open;
                    // The next time it begins where it did.
                    this.shows = match this.has_projects() {
                        true => Shows::Project,
                        false => Shows::Sources,
                    };
                    if *open {
                        this.said = None;
                    }
                    cx.notify();
                });
            })
            .trigger(button)
            .content(move |_, _, cx| content(&shown, cx));
        let button = div().relative().flex_none().child(offered);
        Some(button.named("projects").into_any_element())
    }
}

fn target(kind: &str, id: &str) -> BindingTarget {
    BindingTarget {
        r#type: kind.into(),
        id: id.into(),
    }
}
fn holds(project: &ActiveGoal, kind: &str, id: &str) -> bool {
    let mut all = project.bound_resources.iter();
    all.any(|one| one.r#type == kind && one.id == id)
}
fn sources(report: &Report, cx: &App) -> SharedString {
    let count = [("count", (report.evidence_refs.len() as i64).into())];
    cx.text_with("files.project.sources", &count)
}

/// Whether the meeting belongs to the project: the project holds it or its calendar, or the calendar is the project's.
fn is_of(project: &ActiveGoal, item: &Occurrence) -> bool {
    project.state == "active"
        && (item.calendar.strip_prefix("project:") == Some(&project.id)
            || holds(project, EVENT, &item.event)
            || holds(project, CALENDAR, &item.calendar))
}
/// The project all of these meetings lead to, where it is one alone.
fn only<'a>(projects: &'a [ActiveGoal], items: &[Occurrence]) -> Option<&'a ActiveGoal> {
    let mut found = projects
        .iter()
        .filter(|project| items.iter().any(|item| is_of(project, item)));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Whether the person is in the meeting. That they see a team's calendar does not say so by itself.
fn takes_part(api: &Api, item: &Occurrence, me: &str) -> Answer<bool> {
    if item.invited == Some(true)
        || item.response.as_deref() == Some("accepted")
        || item.calendar == format!("primary:{me}")
    {
        return Ok(true);
    }
    let input = EventGetInput {
        event: item.event.clone(),
    };
    let event = api.call::<EventGet>(&input)?;
    let mut others = event.occurrences.iter().flatten();
    Ok(event.created_by == me
        || event.attendees.iter().any(|person| person.id == me)
        || others.any(|one| {
            let mut there = one.attendees.iter();
            one.recurrence_id == item.recurrence_id && there.any(|person| person.id == me)
        }))
}

/// Which of the projects the person's meeting of now is about, and until when that holds.
fn scheduled(
    api: &Api,
    me: &str,
    ids: &[String],
    now: i64,
) -> Answer<Option<(Option<String>, i64)>> {
    let at = |ms: i64| Timestamp::from_millisecond(ms).map(|at| at.to_string());
    let moment = |at: &str| at.parse::<Timestamp>().map(|at| at.as_millisecond()).ok();
    let input = EventListInput {
        from: at(now).ok(),
        to: at(now + 1).ok(),
        ..EventListInput::default()
    };
    let mut items = api
        .call::<EventList>(&input)?
        .occurrences
        .unwrap_or_default();
    items.retain(|item| {
        let response = item.response.as_deref();
        item.hidden != Some(true)
            && item.time.kind != "allDay"
            && !matches!(response, Some("declined" | "agent"))
            && moment(&item.start).is_some_and(|start| start <= now)
            && moment(&item.end).is_some_and(|end| now < end)
    });
    let events: BTreeSet<_> = items.iter().map(|item| (EVENT, &item.event)).collect();
    let calendars: BTreeSet<_> = items
        .iter()
        .map(|item| (CALENDAR, &item.calendar))
        .collect();
    let targets = events.into_iter().chain(calendars);
    let targets: Vec<_> = targets.map(|(kind, id)| target(kind, id)).collect();
    // A part of them could name one project where there are several.
    if targets.is_empty() || targets.len() > 100 {
        return Ok(None);
    }
    let input = IdentityMeInput {
        binding_targets: Some(targets),
    };
    let IdentityMeOutput {
        mut active_goals, ..
    } = api.call::<IdentityMe>(&input)?;
    active_goals.retain(|project| ids.contains(&project.id));
    let mut mine = vec![];
    for item in items {
        if active_goals.iter().any(|project| is_of(project, &item)) && takes_part(api, &item, me)? {
            mine.push(item);
        }
    }
    let ends = mine.iter().filter_map(|item| moment(&item.end));
    let Some(until) = ends.min() else {
        return Ok(None);
    };
    let project = only(&active_goals, &mine).map(|project| project.id.clone());
    Ok(Some((project, until)))
}

/// One of the lines, 40 high at least.
fn line(id: SharedString, off: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    let paint = cx.paint();
    row()
        .id(id)
        // Its name: who calls this gives it.
        .role(gpui::Role::Button)
        .relative()
        .w_full()
        .min_h(px(40.))
        .p(px(8.))
        .gap(px(10.))
        .rounded(px(8.))
        .when(off, |line| line.opacity(0.5))
        .when(!off, |line| {
            // Its name: who calls this gives it.
            line.cursor_pointer()
                .pressed(paint.focus_ring)
                .hover(|line| line.bg(paint.state_hover))
        })
}
fn project_line(
    project: &ActiveGoal,
    open: bool,
    off: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let paint = cx.paint();
    let mark = row()
        .size(px(32.))
        .flex_none()
        .justify_center()
        .rounded(px(8.))
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .child(symbol("folder_special").size(px(18.)));
    let role = cx.text(&format!("files.project.role.{}", project.my_role));
    let name = column()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .line_height(px(20.))
                .font_weight(MEDIUM)
                .child(SharedString::from(project.title.clone())),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .child(role),
        );
    let id = SharedString::from(format!("project {}", project.id));
    line(id, off, cx)
        .aria_label(project.title.clone())
        .pr(px(12.))
        .when(open, |line| line.bg(paint.state_hover))
        .child(mark)
        .child(name)
        .child(symbol("chevron_right").size(px(18.)))
}
fn heading(words: SharedString) -> gpui::Div {
    let heading = div().px(px(8.)).pt(px(4.)).pb(px(8.));
    heading.font_weight(MEDIUM).child(words)
}

/// What stands under the button.
fn content(this: &Entity<Linked>, cx: &App) -> AnyElement {
    let linked = this.read(cx);
    let paint = cx.paint();
    let busy = linked.busy.is_some();
    let act = |name: &'static str, icon: &str, words: SharedString, off: bool| {
        line(name.into(), off, cx)
            .aria_label(words.clone())
            .child(symbol(icon).size(px(18.)))
            .child(div().flex_1().min_w_0().child(words))
    };
    let several = linked.projects.len() > 1;
    let shows = match linked.shows {
        Shows::Project if linked.project().is_none() && several => Shows::Choice,
        shows => shows,
    };
    let list = column().w(px(288.)).gap(px(2.)).text_size(px(14.));
    let list = match (shows, linked.project(), &linked.report) {
        (Shows::Sources, _, Some(report)) => {
            list.w(px(308.)).child(drawn_sources(this, report, cx))
        }
        (Shows::Choice, chosen, _) => {
            let chosen = chosen.map(|one| &one.id);
            let lines = linked.projects.iter().map(|project| {
                let (this, id) = (this.clone(), project.id.clone());
                project_line(project, chosen == Some(&project.id), busy, cx)
                    .when(!busy, |line| {
                        line.on_click(move |_, _, cx| {
                            this.update(cx, |this, cx| {
                                (this.chosen, this.by_hand) = (Some(id.clone()), true);
                                (this.shows, this.said) = (Shows::Project, None);
                                cx.notify();
                            });
                        })
                    })
                    .named(format!("project {}", project.title))
            });
            list.child(heading(cx.text("files.project.choose")))
                .children(lines.collect::<Vec<_>>())
        }
        (_, Some(project), _) => {
            let (to, closes) = (Route::of(["projects", "p", &project.id]), this.clone());
            let opens = project_line(project, false, false, cx)
                .on_click(move |_, window, cx| {
                    closes.update(cx, Linked::close);
                    open(to.clone(), window, cx);
                })
                .named("open-project");
            let other = this.clone();
            let change = several.then(|| {
                let words = cx.text("files.project.change");
                row().relative().pl(px(40.)).child(
                    base_button("change-project")
                        .link()
                        .worded(words)
                        .on_click(move |_, _, cx| {
                            other.update(cx, |this, cx| {
                                this.shows = Shows::Choice;
                                cx.notify();
                            });
                        })
                        .named("change-project"),
                )
            });
            let does = |name: &'static str, icon: &str, words: &str, locks: bool| {
                let this = this.clone();
                let doing = linked.busy == Some(name);
                act(name, icon, cx.text(words), busy)
                    .when(doing, |line| line.child(Spinner::new().small()))
                    .when(!busy, |line| {
                        line.on_click(move |_, _, cx| {
                            this.update(cx, |this, cx| this.pin(locks, cx))
                        })
                    })
                    .named(name)
            };
            let pin = project.can_collect_evidence;
            let pin = pin.then(|| does("pin", "keep", "files.project.pin", false));
            let lock = project.can_decide;
            let lock = lock.then(|| does("lock", "lock", "files.project.lock", true));
            let acts = (pin.is_some() || lock.is_some()).then(|| {
                column()
                    .mt(px(6.))
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(paint.outline_variant)
                    .children(pin)
                    .children(lock)
            });
            let said = linked.said.as_ref().map(|(words, is_problem)| {
                let said = div().relative().px(px(8.)).py(px(6.)).text_size(px(13.));
                said.when(*is_problem, |said| said.text_color(paint.error))
                    .child(words.clone())
                    .named("project-said")
            });
            list.child(opens)
                .children(change)
                .children(acts)
                .children(said)
        }
        _ => list,
    };
    // The sources stand under what the file has of a project.
    let more = linked.report.as_ref().filter(|_| shows != Shows::Sources);
    let more = more.map(|report| {
        let this = this.clone();
        act("sources", "menu_book", sources(report, cx), false)
            .on_click(move |_, _, cx| {
                this.update(cx, |this, cx| {
                    this.shows = Shows::Sources;
                    cx.notify();
                });
            })
            .named("sources")
    });
    div()
        .relative()
        .max_h(px(420.))
        .overflow_y_scrollbar()
        .child(list.children(more))
        .into_any_element()
}

/// What a report was made from, with the way to each.
fn drawn_sources(this: &Entity<Linked>, report: &Report, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let small = || div().text_size(px(12.)).line_height(px(18.));
    let to = Route::of(["projects", "p", &report.project_id]);
    let closes = this.clone();
    let project = base_button("report-project")
        .link()
        .worded(cx.text("files.project.open"))
        .on_click(move |_, window, cx| {
            closes.update(cx, Linked::close);
            open(to.clone(), window, cx);
        })
        .named("report-project");
    let lines = report.evidence_refs.iter().map(|one| {
        let href = one.href.clone();
        let closes = this.clone();
        let id = SharedString::from(format!("source {} {}", one.tag, one.href));
        let words = format!("[{}] {}", one.tag, one.label);
        line(id, false, cx)
            .aria_label(words.clone())
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .child(div().flex_1().min_w_0().child(cut(words)))
            .child(symbol("open_in_new").size(px(16.)))
            .on_click(move |_, window, cx| {
                closes.update(cx, Linked::close);
                open_link(&href, window, cx);
            })
            .named(format!("source {}", one.tag))
    });
    let lines: Vec<_> = lines.collect();
    let none = lines.is_empty().then(|| {
        let none = small().px(px(8.)).text_color(paint.on_surface_variant);
        none.child(cx.text("files.project.noSources"))
    });
    column()
        .relative()
        .gap(px(8.))
        .child(heading(cx.text("files.project.sourcesHeading")).pb_0())
        .child(
            small()
                .px(px(8.))
                .text_color(paint.on_surface_variant)
                .child(cx.text("files.project.sourcesLead")),
        )
        .child(row().child(project))
        .children(none)
        .children(lines)
        .into_any_element()
}
