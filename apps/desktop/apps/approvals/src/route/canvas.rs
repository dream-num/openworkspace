//! The route as a chart: the steps from the request to its end, with a place for another between two of them, and
//! beside it the settings of the one that is chosen. After the page's `RouteCanvas.tsx`.

use super::{
    NODES,
    stuck::{scrolls_alone, stuck},
};
use crate::{
    amount,
    designer::Designer,
    edit::{self, list, renew, text},
    outline::condition_words,
};
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Render, Role, ScrollHandle,
    SharedString, Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::Value;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{
        Pressed, Worded, base_button, chip, column, glyph, held, icon_button, input, quiet, row,
        small_button, symbol,
    },
    sides,
    written::seeks,
};
use std::collections::HashSet;

/// The chart and the settings stand beside each other from this width on. Under it there is one of them at a time.
const BOTH: f32 = 920.;
/// How many steps can be taken back.
const STEPS: usize = 30;
/// The kinds of steps in the order they are offered.
const KINDS: [&str; 11] = [
    "manager",
    "users",
    "department_head",
    "department_heads",
    "branch",
    "manager_chain",
    "amount",
    "organization_head",
    "group",
    "role",
    "template_admins",
];

/// The route as it was, with what was looked at.
#[derive(Clone)]
struct Was {
    nodes: Value,
    chosen: Option<String>,
    folded: HashSet<String>,
    detail: bool,
}
/// How a route is looked at.
#[derive(Default)]
pub struct Canvas {
    begun: bool,
    chosen: Option<String>,
    /// The place between two steps where another is to go: the list it goes into, and where in it.
    slot: Option<(String, usize)>,
    find: Option<(Entity<InputState>, Subscription)>,
    /// The conditions whose branches are out of the way.
    folded: HashSet<String>,
    before: Vec<Was>,
    after: Vec<Was>,
    /// Whether the settings are shown where there is room for one alone.
    detail: bool,
}
impl Canvas {
    /// What is chosen at first is what asks for something: a condition, or several departments.
    fn begin(&mut self, nodes: &[Value], ends: bool) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        let asks = |node: &&Value| {
            text(node, "/kind") == "branch" || text(node, "/target/kind") == "department_heads"
        };
        let first = match ends {
            true => nodes.last(),
            false => nodes.iter().find(asks).or(nodes.first()),
        };
        self.chosen = first.map(|node| text(node, "/id").to_owned());
        self.detail = ends;
    }
    fn now(&self, nodes: Value) -> Was {
        Was {
            nodes,
            chosen: self.chosen.clone(),
            folded: self.folded.clone(),
            detail: self.detail && self.chosen.is_some(),
        }
    }
    /// Keeps the route as it was before a change.
    pub fn remember(&mut self, nodes: Value) {
        self.before.push(self.now(nodes));
        let more = self.before.len().saturating_sub(STEPS);
        self.before.drain(..more);
        self.after.clear();
    }
    /// Goes a step back or on again, and says what the route is then.
    fn travel(&mut self, back: bool, nodes: Value) -> Option<Value> {
        let now = self.now(nodes);
        let (from, to) = match back {
            true => (&mut self.before, &mut self.after),
            false => (&mut self.after, &mut self.before),
        };
        let next = from.pop()?;
        to.push(now);
        (self.chosen, self.folded, self.detail) = (next.chosen, next.folded, next.detail);
        (self.slot, self.find) = (None, None);
        Some(next.nodes)
    }
    fn choose(&mut self, id: Option<String>, slot: Option<(String, usize)>) {
        (self.chosen, self.slot, self.find, self.detail) = (id, slot, None, true);
    }
}

/// Where a step stands: the list it is in, and its place there.
fn place_of(design: &Value, path: &str, id: &str) -> Option<(String, usize)> {
    for (at, node) in list(design, path).iter().enumerate() {
        if text(node, "/id") == id {
            return Some((path.to_owned(), at));
        }
        if text(node, "/kind") != "branch" {
            continue;
        }
        let branches = 0..list(node, "/branches").len();
        let inside = branches.map(|branch| format!("{path}/{at}/branches/{branch}/steps"));
        let rest = std::iter::once(format!("{path}/{at}/defaultSteps"));
        for inside in inside.chain(rest) {
            if let Some(place) = place_of(design, &inside, id) {
                return Some(place);
            }
        }
    }
    None
}
/// The route a list of steps belongs to.
fn root_of(path: &str) -> &str {
    if path.starts_with(NODES) {
        return NODES;
    }
    let end = path.find(NODES).map(|at| at + NODES.len());
    end.map_or(path, |end| &path[..end])
}

/// A step on its way to another place in its list.
#[derive(Clone)]
struct Carried {
    path: String,
    at: usize,
    label: SharedString,
}
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        row()
            .gap(px(8.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.primary)
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .shadow_md()
            .child(symbol("group").size(px(20.)).text_color(paint.primary))
            .says(self.label.clone())
    }
}

impl Designer {
    /// A step back in a route, or on again.
    pub fn travel(&mut self, root: &str, back: bool, cx: &mut Context<Self>) {
        let now = self.design.pointer(root).cloned().unwrap_or_default();
        let next = self
            .canvases
            .get_mut(root)
            .and_then(|canvas| canvas.travel(back, now));
        if let Some(nodes) = next {
            edit::put(&mut self.design, root, Some(nodes));
            self.refresh(cx);
        }
    }
    /// Puts a step into the route and shows its settings.
    pub(super) fn insert(&mut self, path: &str, at: usize, node: Value, cx: &mut Context<Self>) {
        let id = text(&node, "/id").to_owned();
        let steps = list(&node, "/branches/0/steps");
        let by_amount = std::iter::once(&node)
            .chain(steps)
            .any(|step| amount::rule(&step["target"]).is_some());
        self.change(cx, |design| {
            if by_amount {
                amount::choose(design);
            }
            edit::list_mut(design, path).insert(at, node);
        });
        let canvas = self.canvases.entry(root_of(path).to_owned()).or_default();
        canvas.choose(Some(id), None);
    }
    fn choose_node(
        &mut self,
        path: &str,
        id: Option<String>,
        slot: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let canvas = self.canvases.entry(root_of(path).to_owned()).or_default();
        canvas.choose(id, slot.map(|at| (path.to_owned(), at)));
        // The keys for a step back are heard from here on.
        window.focus(&self.focus, cx);
        cx.notify();
    }
    fn move_node(&mut self, path: &str, from: usize, to: usize, cx: &mut Context<Self>) {
        if from != to {
            self.change(cx, |design| {
                let all = edit::list_mut(design, path);
                let node = all.remove(from);
                all.insert(to, node);
            });
        }
    }

    /// What a step is called.
    pub(super) fn node_label(&self, path: &str, node: &Value, cx: &Context<Self>) -> String {
        match text(node, "/label") {
            "" => cx.text("approvals.designer.branchTitle").to_string(),
            label if path.starts_with(NODES) => {
                let part = format!("node.{}", text(node, "/id"));
                crate::starters::say(&self.slug, &part, label, cx)
            }
            label => label.to_owned(),
        }
    }
    /// Who a step asks, in a few words.
    fn node_summary(&self, node: &Value, cx: &Context<Self>) -> SharedString {
        if text(node, "/kind") == "branch" {
            return cx.text("approvals.author.firstMatch");
        }
        let target = &node["target"];
        if amount::rule(target).is_some() {
            return cx.text("approvals.stopRule.until_approval_limit");
        }
        let all = &self.about.read(cx).departments;
        let known = |id: &str| all.iter().find(|one| one.id == id);
        let kind = text(target, "/kind");
        match kind {
            "department_heads" => {
                let ids = list(target, "/departmentIds").iter();
                let names = ids.filter_map(|id| Some(known(id.as_str()?)?.name.as_str()));
                let names: Vec<_> = names.collect();
                if !names.is_empty() {
                    let between = cx.text("approvals.departments.separator");
                    return names.join(&between).into();
                }
                return cx.text("approvals.setup.departments");
            }
            "department_head" => {
                if let Some(one) = known(text(target, "/departmentId")) {
                    return one.path().to_owned().into();
                }
            }
            "manager_chain" => {
                let rule = text(target, "/stopRule/kind");
                return cx.text(&format!("approvals.stopRule.{rule}"));
            }
            "manager" => {
                let level = target["level"].as_i64().unwrap_or(1);
                if level > 1 {
                    return cx.text_with("approvals.author.level", &[("level", level.into())]);
                }
            }
            _ => {}
        }
        cx.text(&format!("approvals.target.{kind}"))
    }

    pub fn draw_canvas(&mut self, root: &str, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let nodes = list(&self.design, root).to_vec();
        let ends = self.ends && root == NODES;
        let canvas = self.canvases.entry(root.to_owned()).or_default();
        canvas.begin(&nodes, ends);
        let (both, detail) = (self.width >= px(BOTH), canvas.detail);
        let tools = self.draw_tools(root, cx);
        let map = (both || !detail).then(|| {
            let marker = |icon: &str, word: &str, cx: &Context<Self>| {
                row().justify_center().child(
                    row()
                        .gap(px(8.))
                        .px(px(18.))
                        .py(px(8.))
                        .rounded_full()
                        .border_1()
                        .border_color(paint.outline_variant)
                        .bg(paint.surface)
                        .child(symbol(icon).size(px(16.)))
                        .says(cx.text(word)),
                )
            };
            let path = {
                let _fixed = sides::fixed();
                self.draw_path(root, false, cx)
            };
            let path = div()
                .text_left()
                .w_full()
                .max_w(px(680.))
                .mx_auto()
                .child(path);
            column()
                .p(px(16.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .child(marker("send", "approvals.author.start", cx))
                .child(path)
                .child(marker("check", "approvals.author.end", cx))
        });
        let settings = (both || detail).then(|| {
            let inside = self.draw_inspector(root, both, window, cx);
            column()
                .gap(px(12.))
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.card)
                .child(inside)
        });
        let body = if both {
            // As high as what is seen, so that the settings of a step far down stay beside it.
            let high = (self.scroll.bounds().size.height - px(24.)).max(px(260.));
            let settings = settings.map(|settings| {
                let id = SharedString::from(format!("settings {root}"));
                let within = window.use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::new());
                let within = within.read(cx).clone();
                let settings = settings
                    .id(id)
                    .max_h(high)
                    .track_scroll(&within)
                    .overflow_y_scroll();
                let settings = div()
                    .relative()
                    .flex_none()
                    .on_scroll(scrolls_alone(within))
                    .child(settings);
                let settings = settings.named("inspector");
                stuck(settings, &self.scroll)
            });
            let mut left = div().flex_1().min_w_0().children(map);
            left.style().flex_grow = Some(1.2);
            row().items_start().gap(px(12.)).child(left).child(
                div()
                    .flex()
                    .flex_col()
                    .self_stretch()
                    .flex_1()
                    .min_w(px(328.))
                    .children(settings),
            )
        } else {
            column().children(map).children(settings)
        };
        column().gap(px(12.)).child(tools).child(body)
    }

    /// Over the chart: a step back and on, another condition, the trial, and all the room there is.
    fn draw_tools(&self, root: &str, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let canvas = self.canvases.get(root);
        let (back, on) = canvas.map_or((false, false), |canvas| {
            (!canvas.before.is_empty(), !canvas.after.is_empty())
        });
        let main = root == NODES;
        let step = |name: &'static str, back: bool, any: bool, cx: &mut Context<Self>| {
            let root = root.to_owned();
            icon_button(name, name, cx.text(&format!("approvals.author.{name}")))
                .disabled(!any)
                .on_click(cx.listener(move |this, _, _, cx| this.travel(&root, back, cx)))
                .named(name)
        };
        let to = root.to_owned();
        let branch = small_button("add-branch")
            .ghost()
            .icon(glyph("call_split"))
            .worded(cx.text("approvals.designer.addBranch"))
            .text_color(paint.primary)
            .on_click(cx.listener(move |this, _, _, cx| {
                let (node, at) = (this.new_node("branch", cx), list(&this.design, &to).len());
                this.insert(&to, at, node, cx);
            }));
        let full = self.full.is_some();
        let (icon, word) = match full {
            true => ("fullscreen_exit", "approvals.author.exitFullscreen"),
            false => ("fullscreen", "approvals.author.enterFullscreen"),
        };
        let to = root.to_owned();
        let screen = icon_button("full-route", icon, cx.text(word)).on_click(cx.listener(
            move |this, _, window, cx| {
                this.full = match this.full.take() {
                    Some(_) => None,
                    None => Some(to.clone()),
                };
                window.focus(&this.focus, cx);
                cx.notify();
            },
        ));
        row()
            .flex_wrap()
            .gap(px(4.))
            .p(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.card)
            .child(step("undo", true, back, cx))
            .child(step("redo", false, on, cx))
            .child(
                div()
                    .w(px(1.))
                    .h(px(24.))
                    .mx(px(8.))
                    .bg(paint.outline_variant),
            )
            .child(branch.named("add-branch"))
            .child(div().flex_1())
            .children(main.then(|| self.draw_try(cx)))
            .child(held(screen, full, cx).named("full-route"))
    }

    /// The steps of a list, one under another, with a place for another before and after each.
    fn draw_path(&self, path: &str, nested: bool, cx: &mut Context<Self>) -> Div {
        let nodes = list(&self.design, path).to_vec();
        let mut all: Vec<AnyElement> = vec![];
        for (at, node) in nodes.iter().enumerate() {
            all.push(self.draw_slot(path, at, cx).into_any_element());
            all.push(self.draw_card(path, at, node, nested, cx));
            if text(node, "/kind") == "branch" {
                all.push(self.draw_fold(path, node, cx).into_any_element());
                let canvas = self.canvases.get(root_of(path));
                let folded = canvas.is_some_and(|canvas| canvas.folded.contains(text(node, "/id")));
                if !folded {
                    let lanes = self.draw_lanes(&format!("{path}/{at}"), path, node, nested, cx);
                    all.push(lanes.into_any_element());
                }
            }
        }
        all.push(self.draw_slot(path, nodes.len(), cx).into_any_element());
        column().w_full().min_w_0().children(all)
    }
    fn draw_slot(&self, path: &str, at: usize, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let slot = self.canvases.get(root_of(path));
        let slot = slot.and_then(|canvas| canvas.slot.as_ref());
        let here = slot.is_some_and(|(list, index)| list == path && *index == at);
        let to = path.to_owned();
        let name = format!("insert {path} {at}");
        let label = cx.text_with("approvals.author.insert", &[("index", (at + 1).into())]);
        let button = base_button(SharedString::from(name.clone()))
            .size(px(32.))
            .p_0()
            .rounded(px(16.))
            .accessibility_label(label)
            .icon(glyph("add").size(px(20.)))
            .map(|button| match here {
                true => button.primary(),
                false => button.bg(paint.surface).text_color(paint.primary),
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose_node(&to, None, Some(at), window, cx)
            }));
        row()
            .relative()
            .justify_center()
            .h(px(48.))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .starts_at(relative(0.5))
                    .ms(px(-1.))
                    .w(px(2.))
                    .bg(paint.outline_variant),
            )
            .child(div().relative().child(button).named(name))
    }
    fn draw_card(
        &self,
        path: &str,
        at: usize,
        node: &Value,
        nested: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let id = text(node, "/id").to_owned();
        let is_branch = text(node, "/kind") == "branch";
        let label = self.node_label(path, node, cx);
        let canvas = self.canvases.get(root_of(path));
        let chosen = canvas.is_some_and(|canvas| canvas.chosen.as_ref() == Some(&id));
        let kind = text(node, "/target/kind");
        let several = matches!(kind, "users" | "department_heads" | "group" | "role");
        let mode = (!is_branch && several).then(|| {
            let mode = match text(node, "/mode") {
                "all" => "approvals.mode.all",
                _ => "approvals.mode.any_one",
            };
            let (ground, ink) = (paint.secondary_container, paint.on_secondary_container);
            chip(cx.text(mode), ground, ink)
        });
        let words = column()
            .flex_1()
            .min_w(px(96.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(label.clone())),
            )
            .child(quiet(self.node_summary(node, cx), cx).text_size(px(13.)));
        let carried = Carried {
            path: path.to_owned(),
            at,
            label: label.clone().into(),
        };
        let (from, to) = (path.to_owned(), path.to_owned());
        let icon = if is_branch { "call_split" } else { "group" };
        row()
            .id(SharedString::from(format!("node {id}")))
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_selected(chosen)
            .relative()
            .w_full()
            .text_start()
            .min_h(px(64.))
            .map(|card| match nested {
                true => card.gap(px(6.)).p(px(10.)).flex_wrap(),
                false => card.gap(px(12.)).px(px(14.)).py(px(12.)),
            })
            .rounded(px(8.))
            .border_1()
            .map(|card| match chosen {
                true => card
                    .bg(paint.primary_container)
                    .border_color(paint.primary)
                    .text_color(paint.on_primary_container),
                false => card
                    .bg(paint.surface)
                    .border_color(paint.outline_variant)
                    .hover(|card| card.border_color(paint.primary)),
            })
            .pressed(paint.primary)
            .child(
                symbol(icon)
                    .size(px(20.))
                    .flex_none()
                    .text_color(paint.primary),
            )
            .child(words)
            .children(mode)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose_node(&from, Some(id.clone()), None, window, cx)
            }))
            .on_drag(carried, |carried, _, _, cx| cx.new(|_| carried.clone()))
            .drag_over::<Carried>(move |card, _, _, _| card.border_color(paint.primary))
            .on_drop(cx.listener(move |this, carried: &Carried, _, cx| {
                // A step stays in its list: another branch is another way.
                if carried.path == to {
                    this.move_node(&to, carried.at, at, cx);
                }
            }))
            .named(format!("edit {label}"))
            .into_any_element()
    }
    /// Shows the branches of a condition, or puts them out of the way.
    fn draw_fold(&self, path: &str, node: &Value, cx: &mut Context<Self>) -> Div {
        let id = text(node, "/id").to_owned();
        let label = self.node_label(path, node, cx);
        let canvas = self.canvases.get(root_of(path));
        let folded = canvas.is_some_and(|canvas| canvas.folded.contains(&id));
        let word = match folded {
            true => "approvals.author.expand",
            false => "approvals.author.collapse",
        };
        let path = path.to_owned();
        let button = small_button(SharedString::from(format!("fold {id}")))
            .ghost()
            .worded(cx.text(word))
            .text_color(cx.paint().primary)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose_node(&path, Some(id.clone()), None, window, cx);
                if let Some(canvas) = this.canvases.get_mut(root_of(&path))
                    && !canvas.folded.remove(&id)
                {
                    canvas.folded.insert(id.clone());
                }
            }))
            .named(format!("fold {label}"));
        row().justify_center().my(px(4.)).child(button)
    }
    /// The branches of a condition, beside each other where they have room.
    fn draw_lanes(
        &self,
        place: &str,
        path: &str,
        node: &Value,
        nested: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let id = text(node, "/id").to_owned();
        let lane = || {
            column()
                .min_w_0()
                .p(px(8.))
                .rounded(px(8.))
                .border_s(px(2.))
                .border_color(paint.outline_variant)
                .bg(paint.surface_container_low)
                .text_center()
        };
        let branches = list(node, "/branches").iter().enumerate();
        let lanes = branches.map(|(at, branch)| {
            let when = &branch["when"];
            let words = match text(when, "/kind") {
                "and" | "or" | "not" => {
                    cx.text(&format!("approvals.routing.{}", text(when, "/kind")))
                }
                _ => condition_words(when, self.fields(), cx),
            };
            let (path, id) = (path.to_owned(), id.clone());
            let condition = div()
                .id(SharedString::from(format!("when {id} {at}")))
                .role(Role::Button)
                .aria_label(words.clone())
                .relative()
                .p(px(6.))
                .rounded(px(8.))
                .text_color(paint.primary)
                .hover(|line| line.bg(paint.state_hover))
                .pressed(paint.primary)
                .says(words)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_node(&path, Some(id.clone()), None, window, cx)
                }));
            let steps = self.draw_path(&format!("{place}/branches/{at}/steps"), true, cx);
            lane().child(condition).child(steps)
        });
        let mut lanes: Vec<_> = lanes.collect();
        let rest = format!("{place}/defaultSteps");
        let none = list(&self.design, &rest)
            .is_empty()
            .then(|| quiet(cx.text("approvals.routing.skip"), cx).text_size(px(13.)));
        lanes.push(
            lane()
                .child(
                    div()
                        .p(px(6.))
                        .font_weight(FontWeight::BOLD)
                        .says(cx.text("approvals.routing.otherwise")),
                )
                .children(none)
                .child(self.draw_path(&rest, true, cx)),
        );
        if nested {
            return column().gap(px(10.)).children(lanes);
        }
        let lanes = lanes.into_iter().map(|lane| lane.flex_1().min_w(px(190.)));
        row()
            .items_stretch()
            .flex_wrap()
            .gap(px(10.))
            .children(lanes)
    }

    /// What is chosen in the chart, and what can be set about it.
    fn draw_inspector(
        &mut self,
        root: &str,
        both: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let to = root.to_owned();
        let back = (!both).then(|| {
            row().child(
                small_button("back-to-route")
                    .ghost()
                    .icon(glyph("arrow_back"))
                    .worded(cx.text("approvals.author.back"))
                    .text_color(cx.paint().primary)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(canvas) = this.canvases.get_mut(&to) {
                            canvas.detail = false;
                        }
                        cx.notify();
                    }))
                    .named("back-to-route"),
            )
        });
        let canvas = &self.canvases[root];
        let (chosen, slot) = (canvas.chosen.clone(), canvas.slot.clone());
        let chosen = chosen.and_then(|id| place_of(&self.design, root, &id));
        let inside = match (slot, chosen) {
            (Some((path, at)), _) => self.draw_kinds(&path, at, window, cx),
            (None, Some((path, at))) => {
                let count = list(&self.design, &path).len();
                column()
                    .gap(px(12.))
                    .child(self.draw_acts(&path, at, count, cx))
                    .child(self.draw_settings(&format!("{path}/{at}"), window, cx))
            }
            _ => div().says(cx.text("approvals.author.guide")),
        };
        column().min_w_0().gap(px(12.)).children(back).child(inside)
    }
    /// Which step it is, and what can be done with it.
    fn draw_acts(&self, path: &str, at: usize, count: usize, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let node = list(&self.design, path)[at].clone();
        let (id, label) = (text(&node, "/id"), self.node_label(path, &node, cx));
        let act = |name: &str, icon: &'static str, word: &str, off: bool, cx: &Context<Self>| {
            icon_button(
                SharedString::from(format!("{name} {id}")),
                icon,
                cx.text(word),
            )
            .disabled(off)
        };
        let moved = |button: gpui_component::button::Button, to: usize, cx: &mut Context<Self>| {
            let path = path.to_owned();
            button.on_click(cx.listener(move |this, _, _, cx| this.move_node(&path, at, to, cx)))
        };
        let up = act("up", "arrow_upward", "approvals.routing.up", at == 0, cx);
        let up = moved(up, at.saturating_sub(1), cx);
        let last = at + 1 == count;
        let down = act("down", "arrow_downward", "approvals.routing.down", last, cx);
        let down = moved(down, at + 1, cx);
        let (from, twin) = (path.to_owned(), node.clone());
        let copy = act("copy", "content_copy", "approvals.author.copy", false, cx).on_click(
            cx.listener(move |this, _, _, cx| {
                let mut twin = twin.clone();
                renew(&mut twin);
                this.insert(&from, at + 1, twin, cx);
            }),
        );
        let from = path.to_owned();
        let remove = act("remove", "delete", "approvals.action.remove", false, cx).on_click(
            cx.listener(move |this, _, _, cx| {
                this.change(cx, |design| drop(edit::list_mut(design, &from).remove(at)));
                // What stands beside it is chosen then.
                let rest = list(&this.design, &from);
                let next = rest
                    .get(at)
                    .or(at.checked_sub(1).and_then(|at| rest.get(at)));
                let next = next.map(|node| text(node, "/id").to_owned());
                if let Some(canvas) = this.canvases.get_mut(root_of(&from)) {
                    canvas.detail &= next.is_some();
                    canvas.chosen = next;
                }
            }),
        );
        let count = cx.text_with("approvals.routing.count", &[("index", (at + 1).into())]);
        row()
            .gap(px(2.))
            .child(chip(
                count,
                paint.secondary_container,
                paint.on_secondary_container,
            ))
            .child(div().flex_1())
            .child(up.named(format!("up {label}")))
            .child(down.named(format!("down {label}")))
            .child(copy.named(format!("copy {label}")))
            .child(remove.named(format!("remove {label}")))
    }
    /// The kinds of steps that can go to a place of the route.
    fn draw_kinds(
        &mut self,
        path: &str,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let hint = cx.text("approvals.author.find");
        let canvas = self.canvases.entry(root_of(path).to_owned()).or_default();
        let find = canvas.find.get_or_insert_with(|| {
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            let heard = cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            (state, heard)
        });
        let find = find.0.clone();
        let term = find.read(cx).value().trim().to_lowercase();
        let nodes = list(&self.design, path);
        let before = match at.checked_sub(1).and_then(|at| nodes.get(at)) {
            Some(node) => self.node_label(path, node, cx),
            None => cx.text("approvals.author.start").to_string(),
        };
        let after = match nodes.get(at) {
            Some(node) => self.node_label(path, node, cx),
            None => cx.text("approvals.author.continue").to_string(),
        };
        let place = cx.text_with(
            "approvals.author.position",
            &[
                ("before", before.as_str().into()),
                ("after", after.as_str().into()),
            ],
        );
        let counts = self.counts();
        let kinds = KINDS.iter().filter(|kind| **kind != "amount" || counts);
        let kinds = kinds.filter_map(|kind| {
            let (title, help, icon) = match *kind {
                "branch" => (
                    cx.text("approvals.designer.addBranch"),
                    cx.text("approvals.author.help.branch"),
                    "call_split",
                ),
                "amount" => (
                    cx.text("approvals.target.amount"),
                    cx.text("approvals.author.until_approval_limit"),
                    "group",
                ),
                kind => (
                    cx.text(&format!("approvals.target.{kind}")),
                    cx.text(&format!("approvals.author.help.{kind}")),
                    "group",
                ),
            };
            let fits = format!("{title}{help}").to_lowercase().contains(&term);
            let path = path.to_owned();
            fits.then(|| {
                row()
                    .id(SharedString::from(format!("kind {kind}")))
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .relative()
                    .flex_none()
                    .min_h(px(64.))
                    .gap(px(12.))
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.surface)
                    .hover(|line| line.border_color(paint.primary))
                    .pressed(paint.primary)
                    .child(
                        symbol(icon)
                            .size(px(20.))
                            .flex_none()
                            .text_color(paint.primary),
                    )
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::BOLD).says(title))
                            .child(quiet(help, cx).text_size(px(13.))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let node = this.new_node(kind, cx);
                        this.insert(&path, at, node, cx);
                    }))
                    .named(format!("kind {kind}"))
            })
        });
        let kinds: Vec<_> = kinds.collect();
        let sign = symbol("search")
            .size(px(18.))
            .text_color(paint.on_surface_variant);
        column()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .says(cx.text("approvals.designer.addStep")),
            )
            .child(quiet(place, cx).text_size(px(14.)))
            .child(
                div()
                    .relative()
                    .child(input(seeks(&find, cx), cx).prefix(sign))
                    .named("find-kind"),
            )
            .child(column().gap(px(10.)).children(kinds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: &str) -> Value {
        json!({ "id": id, "kind": "step", "label": id, "target": { "kind": "manager" } })
    }
    fn design() -> Value {
        let inner = json!({ "id": "b2", "kind": "branch", "branches": [{ "steps": [node("deep")] }],
            "defaultSteps": [] });
        let branch = json!({ "id": "b1", "kind": "branch", "branches": [{ "steps": [node("one")] }],
            "defaultSteps": [inner] });
        json!({ "chainSpec": { "nodes": [node("first"), branch] } })
    }

    #[test]
    fn a_step_is_found_wherever_it_stands() {
        let place = |id: &str| place_of(&design(), NODES, id);
        assert_eq!(place("first"), Some((NODES.into(), 0)));
        assert_eq!(
            place("one"),
            Some((format!("{NODES}/1/branches/0/steps"), 0))
        );
        let deep = format!("{NODES}/1/defaultSteps/0/branches/0/steps");
        assert_eq!(place("deep"), Some((deep.clone(), 0)));
        assert_eq!(place("gone"), None);
        assert_eq!(root_of(&deep), NODES);
        let other = "/departmentOverrides/3/chainSpec/nodes";
        assert_eq!(root_of(&format!("{other}/0/defaultSteps")), other);
    }

    #[test]
    fn what_asks_for_something_is_chosen_first() {
        let nodes = design();
        let nodes = list(&nodes, NODES);
        let mut canvas = Canvas::default();
        canvas.begin(nodes, false);
        assert_eq!(canvas.chosen.as_deref(), Some("b1"));
        let mut canvas = Canvas::default();
        canvas.begin(&nodes[..1], true);
        assert!(canvas.detail && canvas.chosen.as_deref() == Some("first"));
    }

    #[test]
    fn a_step_back_brings_back_what_was_chosen() {
        let (one, two) = (json!([node("a")]), json!([node("a"), node("b")]));
        let mut canvas = Canvas::default();
        canvas.begin(one.as_array().unwrap(), false);
        canvas.remember(one.clone());
        canvas.choose(Some("b".into()), None);
        assert_eq!(canvas.travel(true, two.clone()), Some(one.clone()));
        assert_eq!(canvas.chosen.as_deref(), Some("a"));
        assert_eq!(canvas.travel(true, one.clone()), None);
        assert_eq!(canvas.travel(false, one), Some(two));
        assert_eq!(canvas.chosen.as_deref(), Some("b"));
    }
}
