//! What belongs to a task besides itself: what can be done with it, the files and the approvals of its project that
//! matter to it, and the meetings it is talked about in.

use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::{Disableable, WindowExt};
use ows_api::projects::project_get::{Binding, Project};
use ows_ui::{
    Named, Paints, Route, Sides, When, Words, Workspace,
    cut::cut,
    parts::{Pressed, Worded, column, glyph, quiet, row, small_button, symbol},
};
use serde_json::json;

use crate::{
    bits::{place as section, short_time, whose},
    days,
    fold::{act, fold, leave, part, way},
    gantt::show,
    goal::{Goal, Record, Request},
    rooms,
    sources::{self, EVENT, FILE, Item, Kind, ROOM, TASK, ms},
    work::Work,
};

pub struct Related {
    work: Entity<Work>,
    goal: Entity<Goal>,
    id: String,
    /// What is unfolded: what can be done, the files, the approvals, the other meetings.
    open: [bool; 4],
    copied: bool,
    _heard: Subscription,
}
/// The address of a task among the others of its project.
pub fn address(project: &str, task: &str) -> Route {
    section(project, "progress").with("task", task)
}
/// The files a task has in the fields of its project, and those that are linked at one version.
fn files<'a>(goal: &'a Project, attached: &[String]) -> Vec<&'a Binding> {
    let fits = |one: &&Binding| {
        one.resource.r#type == FILE
            && one.title.is_some()
            && (one.pinned_revision.is_some() || attached.contains(&one.resource.id))
    };
    goal.bindings.iter().filter(fits).collect()
}
/// The events and rooms a task is talked about in: what goes on, then what comes, then what was.
fn meetings(goal: &Project, task: &Item, dated: &[Item], now: i64) -> Vec<Item> {
    let plan = goal.plan();
    let links = plan.discussions.iter().flatten();
    let links = links
        .filter(|link| link.task_id == task.id)
        .collect::<Vec<_>>();
    let has = |kind: &str, id: &str| {
        links
            .iter()
            .any(|link| link.r#type == kind && link.id == id)
    };
    let mut all = dated
        .iter()
        .filter(|item| item.kind == Kind::Event && has(EVENT, &item.id))
        .cloned()
        .collect::<Vec<_>>();
    all.extend(
        goal.bindings
            .iter()
            .filter(|one| one.resource.r#type == ROOM && has(ROOM, &one.resource.id))
            .map(|one| Item {
                kind: Kind::Meeting,
                id: one.resource.id.clone(),
                title: one.title.clone().unwrap_or_else(|| task.title.clone()),
                start: ms(&one.added_at),
                ..Item::default()
            }),
    );
    let group = |item: &Item| match (item.start, item.end) {
        _ if item.kind == Kind::Meeting => 2,
        (Some(start), Some(end)) if start <= now && end > now => 0,
        (Some(start), _) if start > now => 1,
        _ => 2,
    };
    all.sort_by_key(|item| {
        let at = item.start.unwrap_or_default();
        (group(item), if group(item) == 1 { at } else { -at })
    });
    all
}

impl Related {
    pub fn new(work: Entity<Work>, id: &str, cx: &mut Context<Self>) -> Self {
        Self {
            goal: work.read(cx).goal.clone(),
            _heard: cx.observe(&work, |_, _, cx| cx.notify()),
            work,
            id: id.into(),
            open: [false; 4],
            copied: false,
        }
    }
    fn turn(&self, at: usize, cx: &Context<Self>) -> impl Fn(&mut Window, &mut App) + 'static {
        let this = cx.entity().downgrade();
        move |_, cx| {
            let _ = this.update(cx, |this, cx| {
                this.open[at] = !this.open[at];
                cx.notify();
            });
        }
    }

    pub fn draw_acts(&self, task: &Item, cx: &mut Context<Self>) -> Div {
        let head = fold(
            "task-actions",
            cx.text("projects.plan.taskActions"),
            self.open[0],
            self.turn(0, cx),
            cx,
        );
        let body = self.open[0].then(|| self.draw_buttons(task, cx));
        part(cx).child(head.named("task-actions")).children(body)
    }
    fn draw_buttons(&self, task: &Item, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_busy = self.work.read(cx).is_busy(cx);
        let one = |name: &'static str, icon: &str, words: SharedString| {
            small_button(name)
                .w_full()
                .h(px(34.))
                .justify_start()
                .icon(glyph(icon).size(px(16.)))
                .worded(words)
        };
        let may = self.work.read(cx).can_edit() && rooms::may(cx);
        let plans = may && days::there(&self.goal, cx);
        let (now, later) = (self.goal.clone(), self.goal.clone());
        let (talked, planned) = (task.clone(), task.clone());
        let mut all: Vec<AnyElement> = vec![];
        if may {
            let words = cx.text("projects.plan.instant");
            let meet = one("task-meet", "videocam", words).disabled(is_busy);
            let meet = meet.on_click(move |_, window, cx| {
                window.close_dialog(cx);
                rooms::begin(&now, Some(&talked), window, cx);
            });
            all.push(meet.named("task-meet").into_any_element());
        }
        if plans {
            let words = cx.text("projects.plan.scheduleMeeting");
            let plan = one("task-schedule-meeting", "calendar_month", words).disabled(is_busy);
            let plan = plan.on_click(move |_, window, cx| {
                window.close_dialog(cx);
                days::plan(&later, Some(&planned), None, window, cx);
            });
            all.push(plan.named("task-schedule-meeting").into_any_element());
        }
        let project = self.goal.read(cx).id.clone();
        let ties = section(&project, "graph").with("focus", json!([TASK, self.id]).to_string());
        let itself = Route::of(["tasks", "item", self.id.as_str()]);
        let words = cx.text("projects.plan.relations");
        all.push(
            one("task-connections", "link", words)
                .on_click(move |_, window, cx| leave(&ties, window, cx))
                .named("task-connections")
                .into_any_element(),
        );
        let words = cx.text("projects.plan.taskOpen");
        all.push(
            one("task-open", "open_in_new", words)
                .on_click(move |_, window, cx| leave(&itself, window, cx))
                .named("task-open")
                .into_any_element(),
        );
        let (icon, words) = if self.copied {
            ("check", "projects.pulse.copied")
        } else {
            ("content_copy", "projects.work.link")
        };
        let to = address(&project, &self.id);
        let copy = one("task-link", icon, cx.text(words));
        let copy = copy.on_click(cx.listener(move |this, _, _, cx| {
            let link = format!("{}/{to}", Workspace::of(cx).api.address());
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
            this.copied = true;
            cx.notify();
        }));
        all.push(copy.named("task-link").into_any_element());
        div().grid().grid_cols(2).gap(px(8.)).children(all)
    }

    fn draw_files(&self, goal: &Project, task: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let model = &self.work.read(cx).model;
        let fields = model.fields.iter().filter(|field| field.kind == "file");
        let attached = fields.flat_map(|field| model.values(task, &field.id));
        let files = files(goal, &attached.collect::<Vec<_>>());
        if files.is_empty() {
            return None;
        }
        let words = format!("{} \u{b7} {}", cx.text("projects.files"), files.len());
        let head = fold("task-files", words, self.open[1], self.turn(1, cx), cx);
        let lines = self.open[1].then(|| {
            files.iter().map(|one| {
                let title = one.title.clone().unwrap_or_default();
                let own = one.pinned_native_revision.map(|at| at.to_string());
                let version = match own.or(one.pinned_revision.clone()) {
                    Some(at) => format!("{} {at}", cx.text("projects.version")),
                    None => cx.text("projects.latest").to_string(),
                };
                let to = Route::of(["projects", "p", &goal.id]).with("material", &one.id);
                way(
                    format!("task file {title}"),
                    format!("{title} \u{b7} {version}"),
                    to,
                    cx,
                )
            })
        });
        let lines = lines.into_iter().flatten().collect::<Vec<_>>();
        Some(
            part(cx)
                .child(head.named("task-files"))
                .children((!lines.is_empty()).then(|| under().children(lines))),
        )
    }
    fn draw_approvals(&self, cx: &mut Context<Self>) -> Option<Div> {
        let asked = self.goal.read(cx).asked.ready()?.clone();
        let open = |one: &&Request| ["pending", "returned"].contains(&one.status.as_str());
        let asked = asked.iter().filter_map(|one| one.request.as_ref());
        let asked = asked.filter(open).collect::<Vec<_>>();
        if asked.is_empty() {
            return None;
        }
        let words = cx.text("projects.summary.approvals");
        let words = format!("{words} \u{b7} {}", asked.len());
        let head = fold("task-approvals", words, self.open[2], self.turn(2, cx), cx);
        let lines = asked
            .iter()
            .filter(|_| self.open[2])
            .enumerate()
            .map(|(at, one)| {
                let state = cx.text(&format!("projects.approval.state.{}", one.status));
                let to = Route::of(["approvals", one.id.as_str()]);
                let mut steps = one.steps.iter();
                let step = steps.find(|step| one.status == "pending" && step.status == "active");
                let people = match step {
                    Some(step) => step
                        .assigned_users
                        .iter()
                        .map(|user| (user.user_id.as_str(), user.name.as_str()))
                        .collect::<Vec<_>>(),
                    None => vec![(one.requester_id.as_str(), one.requester_name.as_str())],
                };
                let people = people.into_iter().enumerate().map(|(who, person)| {
                    let id = SharedString::from(format!("asked {at} {who}"));
                    whose(id, person, None, 20., cx)
                });
                column()
                    .gap(px(4.))
                    .child(way(
                        format!("task approval {}", one.title),
                        format!("{} \u{b7} {state}", one.title),
                        to,
                        cx,
                    ))
                    .child(row().flex_wrap().gap(px(6.)).children(people))
            })
            .collect::<Vec<_>>();
        Some(
            part(cx)
                .child(head.named("task-approvals"))
                .children((!lines.is_empty()).then(|| under().children(lines))),
        )
    }
    pub fn draw_context(&self, task: &Item, cx: &mut Context<Self>) -> Vec<Div> {
        let goal = self.work.read(cx).current.clone();
        let files = self.draw_files(&goal, task, cx);
        files.into_iter().chain(self.draw_approvals(cx)).collect()
    }

    pub fn draw_meetings(&self, task: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let rows = self.goal.read(cx).all();
        let now = cx.clock().now().timestamp().as_millisecond();
        let goal = &self.work.read(cx).current;
        let all = meetings(goal, task, &sources::dated(&rows), now);
        let rest = all.len().checked_sub(1)?;
        let paint = cx.paint();
        let shown = all.iter().take(if self.open[3] { all.len() } else { 1 });
        let lines = shown.map(|item| {
            let known = rows.iter().find(|row| row.binding.resource.id == item.id);
            let known = known.and_then(|row| row.item.as_ref()?.route.clone());
            let shown = Item {
                route: item.route.clone().or(known),
                ..item.clone()
            };
            let project = self.goal.clone();
            let when = match (item.kind, item.start) {
                (Kind::Meeting, _) | (_, None) => cx.text("projects.plan.roomReady"),
                (_, Some(at)) => short_time(at, cx),
            };
            row()
                .id(SharedString::from(format!("about {}", item.key())))
                .aria_label(item.title.clone())
                .relative()
                .min_h(px(40.))
                .gap(px(8.))
                .px(px(12.))
                .rounded(px(10.))
                .bg(paint.surface_container_low)
                .text_size(px(13.))
                .pressed(paint.focus_ring)
                .hover(|line| line.bg(paint.surface_hover))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    show(&project, &shown, window, cx);
                })
                .child(
                    symbol("videocam")
                        .size(px(16.))
                        .flex_none()
                        .text_color(paint.success),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(cut(item.title.clone())),
                )
                .child(quiet(when, cx).flex_none())
                .named(format!("about {}", item.title))
                .into_any_element()
        });
        let lines: Vec<AnyElement> = lines.collect();
        let more = (rest > 0).then(|| {
            let words = if self.open[3] {
                cx.text("projects.plan.fewerMeetings")
            } else {
                cx.text_with("projects.plan.moreMeetings", &[("count", rest.into())])
            };
            let turn = self.turn(3, cx);
            row().child(
                act("more-meetings", words, cx)
                    .on_click(move |_, window, cx| turn(window, cx))
                    .named("more-meetings"),
            )
        });
        Some(part(cx).gap(px(6.)).children(lines).children(more))
    }
}
/// What was unfolded begins where the words over it do.
fn under() -> Div {
    column().ps(px(22.)).gap(px(8.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::projects::project_get::{Discussion, Plan};

    #[test]
    fn what_goes_on_comes_first_and_what_was_last() {
        let event = |id: &str, start: i64, end: i64| Item {
            kind: Kind::Event,
            id: id.into(),
            start: Some(start),
            end: Some(end),
            ..Item::default()
        };
        let link = |kind: &str, id: &str| Discussion {
            task_id: "t".into(),
            r#type: kind.into(),
            id: id.into(),
        };
        let mut goal = Project::default();
        let ids = ["past", "older", "now", "next", "later"];
        let mut all = ids.map(|id| link(EVENT, id)).to_vec();
        all.push(link(ROOM, "room"));
        goal.plan = Some(Plan {
            discussions: Some(all),
            ..Plan::default()
        });
        let mut room = Binding::default();
        room.resource.r#type = ROOM.into();
        room.resource.id = "room".into();
        room.added_at = "1970-01-01T00:00:00Z".into();
        goal.bindings.push(room);
        let dated = [
            event("older", 10, 20),
            event("past", 50, 60),
            event("now", 90, 120),
            event("next", 200, 210),
            event("later", 300, 310),
            event("elsewhere", 95, 130),
        ];
        let task = Item {
            id: "t".into(),
            ..Item::default()
        };
        let order = meetings(&goal, &task, &dated, 100);
        let order = order
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(order, ["now", "next", "later", "past", "older", "room"]);
    }

    #[test]
    fn a_task_shows_its_files_and_those_that_are_held_at_a_version() {
        let file = |id: &str, title: Option<&str>, at: Option<&str>| {
            let mut one = Binding::default();
            one.resource.r#type = FILE.into();
            one.resource.id = id.into();
            one.title = title.map(str::to_owned);
            one.pinned_revision = at.map(str::to_owned);
            one
        };
        let goal = Project {
            bindings: vec![
                file("held", Some("Held"), Some("3")),
                file("own", Some("Own"), None),
                file("other", Some("Other"), None),
                file("closed", None, Some("1")),
            ],
            ..Project::default()
        };
        let shown = files(&goal, &["own".to_owned()]);
        let shown = shown.iter().map(|one| one.resource.id.as_str());
        assert_eq!(shown.collect::<Vec<_>>(), ["held", "own"]);
    }

    #[test]
    fn a_link_leads_to_the_task_in_its_project() {
        let to = address("p1", "t1").to_string();
        assert_eq!(to, "#/projects/p/p1?section=progress&task=t1");
    }
}
