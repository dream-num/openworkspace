//! The dialog that links something of the workspace to the project: a chat, a task, an event, a flow, another project.

use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    WindowExt,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::projects::project_get::Project;
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, When, Words,
    cut::cut,
    parts::{Ask, Pressed, column, failed, framed, input, quiet, row, symbol, waiting_rows},
    written::seeks,
};

use crate::{
    bits::{exactly, state_badge, tool, whose},
    goal::{Goal, zone},
    sources::{self, Item, Kind},
};

pub struct Offers {
    goal: Entity<Goal>,
    of: Arc<Project>,
    kind: Kind,
    /// Which four months of events are offered.
    offset: i64,
    items: Loaded<Vec<Item>>,
    chosen: Option<String>,
    find: Entity<InputState>,
    turn: usize,
    _heard: Subscription,
}

pub fn open(goal: &Entity<Goal>, kind: Kind, window: &mut Window, cx: &mut App) {
    let Some(of) = goal.read(cx).ready() else {
        return;
    };
    let offers = cx.new(|cx| Offers::new(goal.clone(), of, kind, window, cx));
    let shown = offers.clone();
    let title = match kind {
        Kind::Request => cx.text("projects.approval.link"),
        _ => cx.text(&format!("projects.panel.add.{}", kind.id())),
    };
    if !asks_first(kind) {
        window.open_dialog(cx, move |dialog, _, _| {
            framed(dialog, title.clone(), 520.).child(shown.clone())
        });
        return;
    }
    let asked = offers.clone();
    let agree = match kind {
        Kind::Request => cx.text("projects.approval.linkConfirm"),
        _ => cx.text("projects.links.confirm"),
    };
    Ask::new(title, agree)
        .width(620.)
        .ready(move |cx| asked.read(cx).chosen.is_some())
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| offers.update(cx, |offers, cx| offers.link(window, cx)),
            window,
            cx,
        );
}

/// Whether one is chosen first and linked with a button, as others see it then. Anything else is linked as it is
/// chosen.
fn asks_first(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Dependency | Kind::Reference | Kind::Flow | Kind::Request
    )
}

/// What kind of thing it is, how it stands and when it is, in one line.
pub fn details(item: &Item, cx: &App) -> String {
    if item.kind == Kind::Request {
        let state = cx.text(&format!("projects.approval.state.{}", item.status));
        let at = item.start.map(|at| format!(" \u{b7} {}", exactly(at, cx)));
        return format!("{state}{}", at.unwrap_or_default());
    }
    let mut parts = vec![
        cx.text(&format!("projects.panel.kind.{}", item.kind.id()))
            .to_string(),
    ];
    if !item.status.is_empty() {
        parts.push(
            cx.text(&format!("projects.panel.status.{}", item.status))
                .to_string(),
        );
    }
    match (item.start, item.end) {
        (Some(start), _) if item.all_day => parts.push(cx.clock().date(start)),
        (Some(start), Some(end)) => parts.push(cx.clock().span(start, end)),
        (Some(start), None) => parts.push(cx.long(start).to_string()),
        _ => {}
    }
    parts.join(" \u{b7} ")
}

impl Offers {
    fn new(
        goal: Entity<Goal>,
        of: Arc<Project>,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = cx.text("projects.panel.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        find.update(cx, |find, cx| find.focus(window, cx));
        let heard = cx.subscribe(&find, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.chosen = None;
                cx.notify();
            }
        });
        let mut offers = Self {
            goal,
            of,
            kind,
            offset: 0,
            items: Loaded::Waiting,
            chosen: None,
            find,
            turn: 0,
            _heard: heard,
        };
        offers.read(cx);
        offers
    }
    fn during(&self, cx: &App) -> (i64, i64) {
        sources::window(cx.clock().now().date(), &zone(cx), self.offset)
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        self.items = Loaded::Waiting;
        let (turn, kind, of) = (self.turn, self.kind, self.of.clone());
        let (zone, during) = (zone(cx), self.during(cx));
        cx.work(
            move |api| sources::offered(&api, kind, &of, &zone, during),
            move |this, answer, _| {
                if this.turn == turn {
                    this.items.take(answer);
                }
            },
        );
        cx.notify();
    }
    fn turn_to(&mut self, by: i64, cx: &mut Context<Self>) {
        self.offset += by;
        self.read(cx);
    }
    fn link(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.chosen.clone() else {
            return false;
        };
        let (kind, role) = self.kind.resource();
        self.goal.update(cx, |goal, cx| {
            goal.link(kind, role, &id, window, cx, |_, window, cx| {
                window.close_dialog(cx)
            });
        });
        false
    }
    fn draw_item(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let asks = asks_first(self.kind);
        let on = self.chosen.as_ref() == Some(&item.id);
        let id = item.id.clone();
        let title = if item.title.is_empty() && item.kind != Kind::Request {
            cx.text(&format!("projects.panel.kind.{}", item.kind.id()))
        } else {
            item.title.clone().into()
        };
        let is_project = matches!(self.kind, Kind::Dependency | Kind::Reference);
        let under = match self.kind {
            Kind::Flow => None,
            _ if is_project => {
                let project = item.project.as_ref();
                let summary = project.and_then(|project| project.summary.clone());
                summary.map(|summary| summary.replace('\n', " "))
            }
            _ => Some(details(item, cx)),
        };
        let status = (asks && self.kind != Kind::Request && !item.status.is_empty())
            .then(|| state_badge(&item.status, cx).flex_none());
        // Several requests have the same title: whose it is says which one is meant.
        let owner = item.owner.as_ref().filter(|_| asks).map(|owner| {
            let who = (owner.id.as_str(), owner.name.as_str());
            let who = whose("owner", who, owner.picture.clone(), 24., cx);
            row().flex_none().max_w(px(180.)).child(who)
        });
        let mark = asks.then(|| {
            row()
                .flex_none()
                .size(px(18.))
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(if on { paint.primary } else { paint.outline })
                .when(on, |mark| {
                    mark.bg(paint.primary).text_color(paint.on_primary)
                })
                .children(on.then(|| symbol("check").size(px(14.))))
        });
        let words = column()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .truncate()
                    .font_weight(MEDIUM)
                    .child(cut(title.clone())),
            )
            .children(under.map(|under| div().truncate().text_size(px(12.)).child(cut(under))));
        let choice = row()
            .id(SharedString::from(format!("offer {id}")))
            .aria_label(title.clone())
            .when(asks, |line| line.aria_toggled(on.into()))
            .relative()
            .flex_1()
            .min_w_0()
            .gap(px(10.))
            .px(px(12.))
            .py(px(if asks { 10. } else { 8. }))
            .rounded(px(if asks { 10. } else { 8. }))
            .pressed(paint.focus_ring)
            .when(on, |line| {
                line.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .when(!on, |line| line.hover(|line| line.bg(paint.state_hover)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.chosen = (this.chosen.as_ref() != Some(&id)).then(|| id.clone());
                if !asks {
                    this.link(window, cx);
                }
                cx.notify();
            }))
            .children(mark)
            .child(words)
            .children(status)
            .named(format!("offer {title}"));
        row()
            .flex_none()
            .gap(px(8.))
            .when(asks, |line| {
                line.py(px(6.))
                    .border_b_1()
                    .border_color(paint.outline_variant)
            })
            .child(choice)
            .children(owner)
            .into_any_element()
    }
}
impl Render for Offers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let body = match &self.items {
            Loaded::Waiting => waiting_rows(4).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(items) => {
                let found = items
                    .iter()
                    .filter(|item| item.title.to_lowercase().contains(&wanted))
                    .take(200)
                    .cloned()
                    .collect::<Vec<_>>();
                if found.is_empty() {
                    quiet(cx.text("projects.panel.noResults"), cx).into_any_element()
                } else {
                    column()
                        .max_h(px(360.))
                        .overflow_y_scrollbar()
                        .children(
                            found
                                .iter()
                                .map(|item| self.draw_item(item, cx))
                                .collect::<Vec<_>>(),
                        )
                        .into_any_element()
                }
            }
        };
        let months = (self.kind == Kind::Event).then(|| {
            let (from, to) = self.during(cx);
            let words = cx.text_with(
                "projects.panel.range",
                &[
                    ("from", cx.clock().date(from).into()),
                    ("to", cx.clock().date(to - 1).into()),
                ],
            );
            let turn = |id: &'static str, label: &str, by: i64, cx: &mut Context<Self>| {
                tool(id, "", cx.text(label), cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.turn_to(by, cx)))
                    .named(id)
            };
            row()
                .flex_wrap()
                .gap(px(6.))
                .child(turn("months-before", "projects.panel.previous", -1, cx))
                .child(quiet(words, cx))
                .child(turn("months-after", "projects.panel.next", 1, cx))
        });
        let lead = match self.kind {
            Kind::Event => "projects.scope.eventHelp",
            Kind::Calendar => "projects.scope.calendarHelp",
            _ => "projects.panel.permission",
        };
        column()
            .gap(px(12.))
            .child(quiet(cx.text(lead), cx))
            .children(months)
            .child(
                div()
                    .relative()
                    .child(input(seeks(&self.find, cx), cx))
                    .named("find-offer"),
            )
            .child(body)
    }
}
