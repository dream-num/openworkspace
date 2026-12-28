//! The project's requests for approval: how each stands, who has to decide, and links to those that are elsewhere.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use ows_api::Value;
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Route, When, Words, Workspace,
    cut::{cut, cut_in},
    open,
    parts::{
        Ask, Pressed, Worded, column, confirm, glyph, measured, quiet, row, small_button,
        waiting_rows,
    },
};

use crate::{
    bits::{again, exactly, pill, pills, request_chip, small, tool, whose},
    goal::{Asked, Assigned, Goal, Record, Request, Step},
    link,
    sources::Kind,
};

const FILTERS: [&str; 4] = ["all", "mine", "others", "closed"];
/// What a preview shows of a request: more is read in the request itself.
const ANSWERS: usize = 3;

/// The width under which a request stands in two lines instead of five columns.
const NARROW: f32 = 740.;

pub struct Requests {
    goal: Entity<Goal>,
    filter: &'static str,
    /// How wide the section is.
    room: f32,
    _heard: Subscription,
}
impl Requests {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        let heard = cx.observe(&goal, |_, _, cx| cx.notify());
        Self {
            goal,
            filter: "all",
            room: 0.,
            _heard: heard,
        }
    }
    fn is_narrow(&self) -> bool {
        self.room > 0. && self.room <= NARROW
    }
    /// The five columns: what is asked, by whom, where it is, when it changed and how it stands.
    fn columns(cells: [AnyElement; 5]) -> Div {
        let [request, requester, stage, updated, status] = cells;
        let part = |parts: f32, cell: AnyElement| {
            let mut one = div().flex_basis(px(0.)).min_w_0().child(cell);
            one.style().flex_grow = Some(parts);
            one
        };
        row()
            .gap(px(16.))
            .p(px(12.))
            .child(part(2., request))
            .child(part(1., requester))
            .child(part(1.5, stage))
            .child(div().flex_none().w(px(112.)).child(updated))
            .child(div().flex_none().w(px(104.)).child(status))
    }

    fn draw_line(&self, one: &Asked, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let Some(request) = &one.request else {
            return row()
                .py(px(10.))
                .border_b_1()
                .border_color(paint.outline_variant)
                .child(cx.text("projects.panel.unavailable"))
                .into_any_element();
        };
        let (goal, shown) = (self.goal.clone(), one.clone());
        let name = div()
            .id(SharedString::from(one.binding.id.clone()))
            .aria_label(request.title.clone())
            .relative()
            .max_w_full()
            .ml(px(-8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(8.))
            .font_weight(MEDIUM)
            .pressed(paint.focus_ring)
            .hover(|name| name.text_color(paint.primary).bg(paint.state_hover))
            .on_click(move |_, window, cx| preview(&goal, &shown, window, cx))
            .child(request.title.clone())
            .named(format!("request {}", request.title));
        let template = request.template_name.clone();
        let template = template.filter(|name| !name.is_empty());
        let name = column()
            .items_start()
            .min_w_0()
            .child(name)
            .children(template.map(|name| small(name, false, cx)));
        let who = (
            request.requester_id.as_str(),
            request.requester_name.as_str(),
        );
        let who = whose("requester", who, None, 24., cx);
        let quietly = |line: Div| line.text_size(px(13.)).text_color(paint.on_surface_variant);
        let active = request.steps.iter().find(|step| step.status == "active");
        let active = active.filter(|_| request.status == "pending");
        let stage = match active {
            Some(step) => {
                let people = step.assigned_users.iter().enumerate();
                let people = people.map(|(at, user)| {
                    let who = (user.user_id.as_str(), user.name.as_str());
                    whose(("asked", at), who, None, 20., cx)
                });
                let line = row().flex_wrap().gap(px(6.));
                Some(line.child(step.label.clone()).children(people))
            }
            None if request.status == "returned" => {
                Some(row().child(cx.text("projects.approval.edit")))
            }
            None => None,
        };
        let updated = quietly(div()).child(cx.short(request.updated_at));
        let status = row().child(request_chip(&request.status, cx));
        let line = if self.is_narrow() {
            let who = quietly(row().flex_1().min_w_0().gap(px(6.)))
                .child(cx.text("projects.approval.requester"))
                .child(who);
            column()
                .gap(px(8.))
                .px(px(2.))
                .py(px(12.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(name.flex_1())
                        .child(status.flex_none()),
                )
                .child(row().gap(px(8.)).child(who).child(updated.flex_none()))
                .children(stage.map(quietly))
        } else {
            let stage = stage.unwrap_or_else(|| row().child("\u{2014}"));
            Self::columns([
                name.into_any_element(),
                quietly(row().min_w_0()).child(who).into_any_element(),
                quietly(stage).into_any_element(),
                updated.into_any_element(),
                status.into_any_element(),
            ])
        };
        line.border_b_1()
            .border_color(paint.outline_variant)
            .into_any_element()
    }
}
impl Render for Requests {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let is_narrow = self.is_narrow();
        let asked = self.goal.read(cx).asked.clone();
        let goal = self.goal.read(cx).ready();
        let edits = goal.is_some_and(|goal| goal.editable());
        let all = asked.ready().cloned().unwrap_or_default();
        let of = |filter: &str, one: &Asked| {
            let request = one.request.as_ref();
            filter == "all" || request.is_some_and(|request| request.bucket() == filter)
        };
        let filters = FILTERS.map(|which| {
            let count = all.iter().filter(|one| of(which, one)).count();
            let count = asked.ready().map(|_| count.to_string());
            let words = cx.text(&format!("projects.approval.filter.{which}"));
            pill(which, self.filter == which, cx)
                .aria_label(words.clone())
                .when(is_narrow, |pill| {
                    pill.flex_1().px(px(6.)).text_size(px(13.)).gap(px(4.))
                })
                .child(words)
                .children(count.map(|count| div().text_size(px(12.)).child(count)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.filter = which;
                    cx.notify();
                }))
                .named(format!("requests {which}"))
        });
        let filters = pills(cx)
            .when(is_narrow, |pills| pills.w_full())
            .children(filters);
        let center = tool(
            "approval-center",
            "",
            cx.text("projects.approval.center"),
            cx,
        )
        .child(glyph("open_in_new").size(px(16.)))
        .on_click(|_, window, cx| open(Route::of(["approvals"]), window, cx))
        .named("approval-center");
        let (linked, begun) = (self.goal.clone(), self.goal.read(cx).id.clone());
        let link = edits.then(|| {
            tool(
                "link-request",
                "link",
                cx.text("projects.approval.link"),
                cx,
            )
            .on_click(move |_, window, cx| link::open(&linked, Kind::Request, window, cx))
            .named("link-request")
        });
        let start = edits.then(|| {
            small_button("start-request")
                .primary()
                .h(px(32.))
                .px(px(if is_narrow { 10. } else { 14. }))
                .icon(glyph("add").size(px(16.)))
                .worded(cx.text("projects.approval.start"))
                .disabled(!Workspace::of(cx).has("approvals"))
                .on_click(move |_, window, cx| {
                    let to = Route::of(["approvals", "new"]).with("project", &begun);
                    open(to, window, cx);
                })
                .named("start-request")
        });
        let tools = row()
            .flex_wrap()
            .gap(px(if is_narrow { 2. } else { 6. }))
            .when(is_narrow, |tools| tools.w_full().justify_between())
            .child(center)
            .child(again(&self.goal, cx))
            .children(link)
            .children(start);
        let shown = all.iter().filter(|one| of(self.filter, one));
        let shown = shown.collect::<Vec<_>>();
        let body = match &asked {
            Loaded::Ready(_) if shown.is_empty() => {
                let words = if all.is_empty() {
                    "projects.approval.empty"
                } else {
                    "projects.approval.none"
                };
                quiet(cx.text(words), cx)
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .into_any_element()
            }
            Loaded::Ready(_) => {
                let title = |label: &str| {
                    let label = cx.text(&format!("projects.approval.{label}"));
                    div().truncate().child(cut(label)).into_any_element()
                };
                let names = ["request", "requester", "stage", "updated", "status"];
                let head = (!is_narrow).then(|| {
                    Self::columns(names.map(title))
                        .text_size(px(13.))
                        .text_color(paint.on_surface_variant)
                        .border_b_1()
                        .border_color(paint.outline_variant)
                });
                column()
                    .relative()
                    .children(head)
                    .children(shown.iter().map(|one| self.draw_line(one, cx)))
                    .named("requests")
                    .into_any_element()
            }
            _ => waiting_rows(4).into_any_element(),
        };
        let measure = measured(
            |this: &mut Self, room, cx| {
                let now = f32::from(room.width);
                if std::mem::replace(&mut this.room, now) != now {
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .gap(px(14.))
            .child(measure)
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(8.))
                    .child(filters)
                    .child(tools),
            )
            .child(body)
    }
}

/// The first answers that are plain words or numbers, with the question of each.
fn answers(request: &Request) -> Vec<(String, String)> {
    let schema = &request.form_schema;
    let list = |name: &str| {
        schema[name]
            .as_array()
            .filter(|all| !all.is_empty())
            .cloned()
    };
    let fields = list("fields").or(list("questions")).unwrap_or_default();
    let written = |field: &Value| {
        let value = &request.form_values[field["id"].as_str()?];
        let words = match field["type"].as_str()? {
            "number" => value.as_f64()?.to_string(),
            "paragraph" | "short_text" | "short_answer" => value.as_str()?.trim().to_owned(),
            _ => return None,
        };
        let label = field["label"].as_str().or(field["title"].as_str())?;
        // A link within the workspace says nothing here.
        (!words.is_empty() && !words.starts_with("#/")).then(|| (label.to_owned(), words))
    };
    fields.iter().filter_map(written).take(ANSWERS).collect()
}

fn draw_step(step: &Step, is_last: bool, cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let color = match step.status.as_str() {
        "returned" => paint.warning,
        "declined" => paint.error,
        "approved" => paint.success,
        "active" => paint.primary,
        _ => paint.outline_variant,
    };
    let asked = &step.assigned_users;
    let decided = step.decisions.iter().enumerate().map(|(at, one)| {
        let known = asked.iter().find(|user| user.user_id == one.user_id);
        let known = known.map(|user| user.name.clone());
        let name = one.user_name.clone().or(known).unwrap_or_default();
        // Who alone was asked and decided is named above already.
        let is_named = asked.len() == 1 && known_is(asked, &one.user_id);
        let who = (!is_named).then(|| whose(("decided", at), (&one.user_id, &name), None, 20., cx));
        let how = (asked.len() > 1).then(|| {
            let how = cx.text(&format!("projects.approval.step.{}", one.decision));
            small(how, false, cx)
        });
        let words = one.comment.clone().filter(|words| !words.is_empty());
        column()
            .gap(px(4.))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(who)
                    .children(how)
                    .child(small(exactly(one.decided_at, cx), false, cx)),
            )
            .children(words)
    });
    let decided = decided.collect::<Vec<_>>();
    let people = asked.iter().enumerate().map(|(at, user)| {
        let who = (user.user_id.as_str(), user.name.as_str());
        whose(("asked", at), who, None, 20., cx)
    });
    let people = people.collect::<Vec<_>>();
    let state = cx.text(&format!("projects.approval.step.{}", step.status));
    let dot = div()
        .absolute()
        .top(px(5.))
        .left(px(-5.))
        .size(px(10.))
        .rounded_full()
        .bg(color);
    column()
        .relative()
        .ml(px(6.))
        .pl(px(20.))
        .gap(px(6.))
        .when(!is_last, |step| step.pb(px(20.)))
        .border_l_1()
        .border_color(if is_last {
            gpui::transparent_black()
        } else {
            paint.outline_variant
        })
        .child(dot)
        .child(
            row()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(step.label.clone()),
                )
                .child(quiet(state, cx).text_size(px(13.))),
        )
        .children((!people.is_empty()).then(|| row().flex_wrap().gap(px(8.)).children(people)))
        .children(decided)
}
fn known_is(asked: &[Assigned], id: &str) -> bool {
    asked.first().is_some_and(|user| user.user_id == id)
}

/// A request at a glance. It is decided and changed in Approvals, where all of it is.
pub fn preview(goal: &Entity<Goal>, one: &Asked, window: &mut Window, cx: &mut App) {
    let Some(request) = one.request.clone().map(Arc::new) else {
        return;
    };
    let record = goal.read(cx).ready();
    let editable = record.as_ref().is_some_and(|goal| goal.editable());
    let held = record.is_some_and(|goal| goal.keeps() == Some(true));
    let act = match request.bucket() {
        "mine" => "projects.approval.process",
        _ => "projects.approval.view",
    };
    let (goal, binding) = (goal.clone(), one.binding.clone());
    let to = Route::of(["approvals", request.id.as_str()]);
    let shown = request.clone();
    Ask::new(request.title.clone(), cx.text(act))
        .icon("open_in_new")
        .closes()
        .width(560.)
        .open(
            move |_, cx| {
                let request = &shown;
                // What was taken back or returned keeps its route, where nobody is asked any more.
                let pending = request.status == "pending";
                let steps = request
                    .steps
                    .iter()
                    .filter(|step| pending || step.status != "active" && step.status != "waiting");
                let steps = steps.collect::<Vec<_>>();
                let last = steps.len().saturating_sub(1);
                let steps = steps.iter().enumerate();
                let steps = steps.map(|(at, step)| draw_step(step, at == last, cx));
                let steps = steps.collect::<Vec<_>>();
                let said = answers(request).into_iter().map(|(label, words)| {
                    let words = div().flex_1().min_w_0().child(cut_in(words, 3));
                    let label = quiet(label, cx).text_size(px(14.));
                    row()
                        .items_start()
                        .gap(px(10.))
                        .line_height(px(22.))
                        .child(label.w(relative(0.28)).flex_none())
                        .child(words)
                });
                let said = said.collect::<Vec<_>>();
                let said = (!said.is_empty()).then(|| {
                    column()
                        .gap(px(6.))
                        .px(px(16.))
                        .py(px(12.))
                        .rounded(px(12.))
                        .bg(cx.paint().surface_container_low)
                        .children(said)
                });
                let unlink = (editable && !held).then(|| {
                    let (goal, binding, title) =
                        (goal.clone(), binding.clone(), request.title.clone());
                    small_button("unlink-request")
                        .worded(cx.text("projects.panel.unlink"))
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let (goal, binding) = (goal.clone(), binding.clone());
                            confirm(
                                cx.text_with(
                                    "projects.approval.unlinkConfirm",
                                    &[("title", title.clone().into())],
                                ),
                                cx.text("projects.approval.unlinkNote"),
                                cx.text("projects.approval.unlinkNow"),
                                true,
                                move |window, cx| {
                                    goal.update(cx, |goal, cx| goal.unlink(&binding, window, cx));
                                },
                                window,
                                cx,
                            );
                        })
                        .named("unlink-request")
                });
                column()
                    .gap(px(16.))
                    .child(
                        row()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(request_chip(&request.status, cx))
                            .child(quiet(cx.text("projects.approval.requester"), cx))
                            .child(whose(
                                "requester",
                                (&request.requester_id, &request.requester_name),
                                None,
                                24.,
                                cx,
                            ))
                            .child(quiet(exactly(request.created_at, cx), cx)),
                    )
                    .children(said)
                    .children((!steps.is_empty()).then(|| {
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(cx.text("projects.approval.steps"))
                    }))
                    .child(
                        column()
                            .max_h(px(320.))
                            .overflow_y_scrollbar()
                            .children(steps),
                    )
                    .children(
                        (editable && held).then(|| quiet(cx.text("projects.head.protected"), cx)),
                    )
                    .children(unlink.map(|unlink| row().child(unlink)))
                    .into_any_element()
            },
            move |window, cx| {
                window.close_dialog(cx);
                open(to.clone(), window, cx);
                false
            },
            window,
            cx,
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_preview_shows_plain_answers() {
        let request = Request {
            form_schema: json!({ "fields": [
                { "id": "a", "label": "Reason", "type": "paragraph" },
                { "id": "b", "label": "Nights", "type": "number" },
                { "id": "c", "label": "Files", "type": "attachment" },
                { "id": "d", "label": "Earlier", "type": "short_text" },
                { "id": "e", "label": "Empty", "type": "short_text" },
            ] }),
            form_values: json!({ "a": " A visit ", "b": 2, "c": "x", "d": "#/approvals/1", "e": " " }),
            ..Request::default()
        };
        let shown = answers(&request);
        let expected = [("Reason", "A visit"), ("Nights", "2")];
        assert_eq!(shown, expected.map(|(a, b)| (a.to_owned(), b.to_owned())));
    }
}
