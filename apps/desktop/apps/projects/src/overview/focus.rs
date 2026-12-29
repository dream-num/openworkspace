//! The one thing to do now: a request that waits for the person or came back to be mended, the next task, or, where no
//! task is left, a request that waits for others.

use gpui::{App, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_api::projects::project_get::Project;
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, When, Words,
    look::over,
    open,
    parts::{Pressed, Worded, column, glyph, quiet, row, small_button, symbol},
};

use super::{Overview, day_of, go};
use crate::{
    bits::{place, way, whose},
    facts::{is_of, open_tasks},
    goal::{Record, Request, me},
    sources::{Item, Kind},
};

/// What stands in the card.
struct Next<'a> {
    label: &'static str,
    icon: &'static str,
    title: String,
    status: SharedString,
    is_urgent: bool,
    notes: Option<String>,
    to: Option<Route>,
    /// The step a request is at, and the people it waits for.
    step: Option<String>,
    people: Vec<(&'a str, &'a str)>,
}
/// The request that comes before the tasks, and whether the person is the one to answer it.
fn request<'a>(asked: &[&'a Request], has_tasks: bool) -> Option<(&'a Request, bool)> {
    let find = |fits: fn(&Request) -> bool| asked.iter().copied().find(|one| fits(one));
    let mine = find(|one| one.can_decide || one.can_return || one.can_resubmit);
    if let Some(mine) = mine {
        return Some((mine, true));
    }
    let back = find(|one| one.status == "returned");
    let waits = || find(|one| one.status == "pending").filter(|_| !has_tasks);
    Some((back.or_else(waits)?, false))
}
fn of_request<'a>(one: &'a Request, is_mine: bool, cx: &App) -> Next<'a> {
    let steps = one.steps.iter().filter(|_| one.status == "pending");
    let step = steps.clone().find(|step| step.status == "active");
    let people = match step {
        Some(step) => {
            let users = step.assigned_users.iter();
            users
                .map(|user| (user.user_id.as_str(), user.name.as_str()))
                .collect()
        }
        None => vec![(one.requester_id.as_str(), one.requester_name.as_str())],
    };
    Next {
        label: if is_mine {
            "projects.approval.filter.mine"
        } else {
            "projects.summary.next"
        },
        icon: Kind::Request.icon(),
        title: one.title.clone(),
        status: cx.text(&format!("projects.approval.state.{}", one.status)),
        is_urgent: one.status == "returned",
        notes: None,
        to: Some(Route::of(["approvals", one.id.as_str()])),
        step: step.map(|step| step.label.clone()),
        people,
    }
}
fn of_task<'a>(task: &'a Item, me: &str, cx: &App) -> Next<'a> {
    let is_mine = is_of(task, me);
    let now = cx.clock().now().timestamp().as_millisecond();
    let is_late = task.status == "open" && task.due.is_some_and(|due| due < now);
    let status = match task.due {
        _ if is_mine && task.status == "pending" => cx.text("projects.panel.status.pending"),
        None => cx.text("projects.summary.openTask"),
        Some(due) => {
            let day = day_of(due, task.due_at.is_none(), cx);
            if is_late {
                format!("{} \u{b7} {day}", cx.text("projects.summary.overdue")).into()
            } else {
                day
            }
        }
    };
    let who = task.assignee.iter();
    Next {
        label: if is_mine {
            "projects.summary.myNext"
        } else {
            "projects.summary.next"
        },
        icon: Kind::Task.icon(),
        title: task.title.clone(),
        status,
        is_urgent: is_late,
        notes: task.notes.clone().filter(|notes| !notes.trim().is_empty()),
        to: task.route.clone(),
        step: None,
        people: who
            .map(|who| (who.id.as_str(), who.name.as_str()))
            .collect(),
    }
}

impl Overview {
    pub(super) fn draw_focus(
        &self,
        goal: &Project,
        tasks: &[Item],
        asked: &[&Request],
        cx: &App,
    ) -> Div {
        let paint = cx.paint();
        let me = me(cx);
        let left = open_tasks(tasks, &me);
        let request = request(asked, !left.is_empty());
        let task = left.first().copied().filter(|_| request.is_none());
        let next = request.map(|(one, is_mine)| of_request(one, is_mine, cx));
        let next = next.or_else(|| Some(of_task(task?, &me, cx)));
        let marked = |icon: &str, words: &str| {
            row()
                .gap(px(8.))
                .text_size(px(13.))
                .child(symbol(icon).size(px(18.)))
                .says(cx.text(words))
        };
        let title = |words: SharedString| {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(20.))
                .line_height(px(28.))
                .font_weight(FontWeight::BOLD)
                .child(words)
        };
        let body = match next {
            None => {
                let rows = self.goal.read(cx).all();
                let known = self.goal.read(cx).asked.ready().cloned();
                let is_hidden = rows
                    .iter()
                    .any(|row| row.kind == Kind::Task && row.item.is_none())
                    || known
                        .iter()
                        .flat_map(|all| all.iter())
                        .any(|one| one.request.is_none());
                let words = if is_hidden {
                    "projects.panel.unavailable"
                } else {
                    "projects.summary.noAction"
                };
                column()
                    .gap(px(10.))
                    .child(marked("checklist", "projects.summary.action"))
                    .child(title(cx.text(words)))
            }
            Some(next) => {
                let status = div()
                    .flex_none()
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(8.))
                    .bg(paint.surface)
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(if next.is_urgent {
                        paint.error
                    } else {
                        paint.on_surface_variant
                    })
                    .says(next.status);
                let head = row()
                    .justify_between()
                    .gap(px(8.))
                    .child(marked(next.icon, next.label))
                    .child(status);
                let notes = next.notes.map(|notes| {
                    div()
                        .mt(px(8.))
                        .line_height(px(22.))
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(notes)
                });
                let to = next.to;
                let link = column()
                    .id("next-up")
                    .role(gpui::Role::Link)
                    .aria_label(next.title.clone())
                    .relative()
                    .rounded(px(8.))
                    .hover(|link| link.text_color(paint.primary))
                    .pressed(paint.focus_ring)
                    .on_click(move |_, window, cx| {
                        if let Some(to) = &to {
                            open(to.clone(), window, cx);
                        }
                    })
                    .child(head)
                    .child(
                        row()
                            .mt(px(10.))
                            .gap(px(8.))
                            .child(title(next.title.into()))
                            .child(symbol("chevron_right").size(px(20.))),
                    )
                    .children(notes)
                    .named("next-up");
                let people = next
                    .people
                    .iter()
                    .filter(|one| !one.1.is_empty())
                    .enumerate();
                let people = people.map(|(at, one)| whose(("next-who", at), *one, None, 20., cx));
                let who = row()
                    .flex_wrap()
                    // The face begins where the words do.
                    .ms(px(-2.))
                    .mt(px(6.))
                    .gap(px(8.))
                    .children(next.step.map(|step| div().ms(px(2.)).child(step)))
                    .children(people.collect::<Vec<_>>());
                column()
                    .child(link)
                    .child(who)
                    .children(task.and_then(|task| draw_wait(goal, task, &left, cx)))
            }
        };
        let schedule = if goal.editable() && tasks.is_empty() {
            "projects.summary.start"
        } else {
            "projects.summary.allTasks"
        };
        let way = |section: &'static str, icon: &str, words: &str| {
            small_button(SharedString::from(format!("shortcut {section}")))
                .ghost()
                .h(px(34.))
                .rounded(px(9.))
                .bg(paint.surface)
                .shadow_xs()
                .text_color(paint.primary)
                .icon(glyph(icon).size(px(16.)))
                .worded(cx.text(words))
                .on_click(go(goal, section))
                .named(format!("to {section}"))
        };
        column()
            .relative()
            .px(px(20.))
            .py(px(16.))
            .gap(px(12.))
            .rounded(px(18.))
            .bg(over(paint.primary_container, 0.28, paint.surface))
            .child(body)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(way("progress", "calendar_month", schedule))
                    .child(way("communication", "chat", "projects.summary.activity")),
            )
            .named("focus")
    }
}
/// The task the first one waits for, and whose it is.
fn draw_wait(
    goal: &Project,
    task: &Item,
    left: &[&Item],
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let plan = goal.plan();
    let edges = plan
        .dependencies
        .iter()
        .filter(|edge| edge.after == task.id);
    let before = edges.map(|edge| edge.before.as_str()).collect::<Vec<_>>();
    let first = left.iter().find(|one| before.contains(&one.id.as_str()))?;
    let to = place(&goal.id, "progress").with("task", first.id.as_str());
    let who = first.assignee.as_ref().filter(|who| !who.id.is_empty());
    let who = who.map(|who| whose("waits-for", (&who.id, &who.name), None, 20., cx));
    Some(
        row()
            .flex_wrap()
            .mt(px(10.))
            .gap_x(px(10.))
            .gap_y(px(6.))
            .child(quiet(cx.text("projects.plan.blocked"), cx).font_weight(MEDIUM))
            .child(way("waits", first.title.clone(), to, cx).named("waits"))
            .children(who),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_for_the_person_comes_before_the_tasks() {
        let of = |id: &str, status: &str, decides: bool| Request {
            id: id.into(),
            status: status.into(),
            can_decide: decides,
            ..Request::default()
        };
        let (waits, back, mine) = (
            of("waits", "pending", false),
            of("back", "returned", false),
            of("mine", "pending", true),
        );
        let found = |asked: &[&Request], has_tasks: bool| {
            let found = request(asked, has_tasks);
            found.map(|(one, is_mine)| (one.id.clone(), is_mine))
        };
        assert_eq!(
            found(&[&waits, &back, &mine], true),
            Some(("mine".into(), true))
        );
        assert_eq!(found(&[&waits, &back], true), Some(("back".into(), false)));
        assert_eq!(found(&[&waits], true), None);
        assert_eq!(found(&[&waits], false), Some(("waits".into(), false)));
    }
}
