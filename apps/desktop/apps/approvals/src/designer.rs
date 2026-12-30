//! Making and changing a template: who may use it, what it asks for, who decides and by which rules. The quick setup
//! shows what most templates need, the advanced one everything. The design is kept as the server has it, so that parts
//! nobody touched stay as they were.

mod begin;
mod controls;
mod draw;

use crate::{
    about::About,
    amount,
    edit::{self, fresh, is_open, list, text},
    fields,
    model::{
        GroupList, Named as Entry, Role, RoleList, Template, TemplateCreate, TemplateGet,
        TemplateUpdate,
    },
    route::{Canvas, Limits},
    starters, tools,
};
use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, IntoElement, KeyDownEvent, Pixels,
    Render, ScrollHandle, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    input::{InputState, TextareaState},
    scroll::ScrollableElement,
};
use ows_api::{Capability, Value};
use ows_ui::{
    Calls, Named, Words, Workspace,
    parts::{column, measured, row, toast, toast_problem},
    pick::People,
    pieces::ground,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};

pub use begin::{Begin, asks_for_money, rules};
pub use controls::{help, section, share, summary, wrong};

/// The currency of the organization, which the first amount of a form is in.
struct Money;
impl Capability for Money {
    const ID: &'static str = "localization.preferences.get";
    type Input = Value;
    type Output = Value;
}

pub enum Said {
    /// The template was saved.
    Saved,
    Left,
}

/// What a line of text is written into the design as.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    /// A number, or nothing where the line is empty.
    Number,
    /// Names with commas between them; each gets an id that begins with this word.
    Names(&'static str),
    /// What a condition compares with: a number where the field holds one, and a list for `in`.
    Compared {
        numeric: bool,
        several: bool,
    },
}
impl Kind {
    fn read(self, text: &str) -> Option<Value> {
        let parts = || {
            text.split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
        };
        let number = || {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .map(whole)
        };
        match self {
            Self::Text => Some(text.into()),
            Self::Number => number(),
            Self::Names(word) => {
                let names = parts()
                    .enumerate()
                    .map(|(at, name)| json!({ "id": format!("{word}_{}", at + 1), "label": name }));
                Some(names.collect::<Vec<_>>().into())
            }
            Self::Compared { several: true, .. } => {
                Some(parts().map(Value::from).collect::<Vec<_>>().into())
            }
            Self::Compared { numeric, .. } => {
                number().filter(|_| numeric).or_else(|| Some(text.into()))
            }
        }
    }
    fn write(self, value: Option<&Value>) -> String {
        match value {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Array(all)) => {
                let names = all
                    .iter()
                    .map(|one| one["label"].as_str().or(one.as_str()).unwrap_or_default());
                names.collect::<Vec<_>>().join(", ")
            }
            _ => String::new(),
        }
    }
}
/// A whole number is written without a point.
fn whole(number: f64) -> Value {
    if number.fract() == 0. && number.abs() < 1e15 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// What is kept on this computer until it is saved.
#[derive(Serialize, Deserialize)]
struct Draft {
    original: Value,
    design: Value,
    advanced: bool,
}

pub struct Designer {
    pub about: Entity<About>,
    pub roles: Vec<Role>,
    pub groups: Vec<Entry>,
    pub design: Value,
    original: Value,
    /// The form as the server keeps it, whose choices may be words alone.
    kept_form: Value,
    pub id: Option<String>,
    pub revision: Option<i64>,
    pub slug: String,
    of: String,
    restored: bool,
    pub advanced: bool,
    /// The fields text is written in, by the places in the design they write to.
    lines: HashMap<String, (Entity<InputState>, Subscription)>,
    /// The same for people, and whether the names of some were not known yet.
    people: HashMap<String, (Entity<People>, bool, Subscription)>,
    /// What the open steps that decide by amount would do, and which of them were drawn the last time.
    pub limits: HashMap<String, Entity<Limits>>,
    pub drawn: HashSet<String>,
    pub versions: Vec<Value>,
    pub compared: usize,
    /// What the template is for, in several lines.
    words: Option<(Entity<TextareaState>, Subscription)>,
    /// What is out of the way or not, where somebody chose so.
    folds: HashMap<String, bool>,
    /// How each route is looked at, by its place in the design.
    pub canvases: HashMap<String, Canvas>,
    /// The route that has all the room.
    pub full: Option<String>,
    /// Whether the last step of the route is chosen at first, as after the assistant wrote it.
    pub ends: bool,
    /// The design before the assistant changed it.
    planned: Option<Value>,
    /// The routes of the quick setup that were left for another, to come back to.
    pub left: HashMap<String, Value>,
    /// The answers the route is tried with, by the field they are to.
    pub tries: HashMap<String, (Entity<InputState>, Subscription)>,
    typing: Option<String>,
    /// Whether it asked for an amount from the beginning, and the currency for one that comes to it.
    had_money: bool,
    currency: SharedString,
    /// The part of the design that is looked at, and how wide the design is.
    part: &'static str,
    pub width: Pixels,
    pub scroll: ScrollHandle,
    pub focus: FocusHandle,
    pub report_file: Option<String>,
    pub busy: bool,
    /// Whether another route was asked for where there is one already.
    pub twice: bool,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Said> for Designer {}

impl Designer {
    pub fn new(mut begin: Begin, about: Entity<About>, cx: &mut Context<Self>) -> Self {
        let kept_form = begin.design["formSchema"].clone();
        fields::write_out(&mut begin.design);
        let key = key_of(&begin.of);
        let kept = Workspace::of(cx).own::<Option<Draft>>(&key).flatten();
        let kept = kept.filter(|kept| kept.original == begin.design);
        let restored = kept.is_some();
        let (design, advanced) = kept.map_or((begin.design.clone(), begin.advanced), |kept| {
            (kept.design, kept.advanced)
        });
        let heard = vec![cx.observe(&about, |this: &mut Self, _, cx| {
            this.people.retain(|_, (_, nameless, _)| !*nameless);
            cx.notify();
        })];
        let had_money = begin::asks_for_money(&design["formSchema"]);
        let mut this = Self {
            about,
            roles: vec![],
            groups: vec![],
            design,
            original: begin.design,
            kept_form,
            id: begin.id,
            revision: begin.revision,
            slug: begin.slug,
            of: begin.of,
            restored,
            advanced,
            lines: HashMap::new(),
            people: HashMap::new(),
            limits: HashMap::new(),
            drawn: HashSet::new(),
            versions: vec![],
            compared: 0,
            words: None,
            folds: HashMap::new(),
            canvases: HashMap::new(),
            full: None,
            ends: false,
            planned: None,
            left: HashMap::new(),
            tries: HashMap::new(),
            typing: None,
            had_money,
            currency: "USD".into(),
            part: "basics",
            width: px(0.),
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            report_file: None,
            busy: false,
            twice: false,
            _heard: heard,
        };
        cx.read::<RoleList>("", json!({}), |this, answer, _| {
            if let Ok(answer) = answer {
                this.roles = answer.roles;
            }
        });
        cx.read::<GroupList>("", json!({}), |this, answer, _| {
            if let Ok(groups) = answer {
                this.groups = groups;
            }
        });
        cx.read::<Money>("", json!({}), |this, answer, _| {
            if let Ok(answer) = answer
                && let Some(currency) = answer["context"]["defaultCurrency"].as_str()
            {
                this.currency = currency.to_owned().into();
            }
        });
        this.read_versions(cx);
        this.read_report_file(cx);
        this
    }
    fn read_versions(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.id.clone() else { return };
        cx.call::<TemplateGet>(
            ows_api::approvals::TemplateGetInput { id },
            |this, answer, cx| {
                if let Ok(answer) = answer {
                    (this.versions, this.compared) = (answer.versions, 0);
                }
                cx.notify();
            },
        );
    }

    /// Whether anything differs from what is saved.
    pub fn is_changed(&self) -> bool {
        self.design != self.original
    }
    fn keep(&self, cx: &Context<Self>) {
        let draft = self.is_changed().then(|| Draft {
            original: self.original.clone(),
            design: self.design.clone(),
            advanced: self.advanced,
        });
        Workspace::of(cx).keep_own(&key_of(&self.of), &draft);
    }
    /// The steps of every route as they are now. The quick setup has no steps back.
    fn routes(&self) -> Vec<(String, Value)> {
        if !self.advanced {
            return vec![];
        }
        let others = 0..list(&self.design, "/departmentOverrides").len();
        let others = others.map(|at| format!("/departmentOverrides/{at}/chainSpec/nodes"));
        std::iter::once("/chainSpec/nodes".to_owned())
            .chain(others)
            .filter_map(|root| Some((root.clone(), self.design.pointer(&root)?.clone())))
            .collect()
    }
    /// Keeps what a change took from a route, so that it can be taken back there.
    fn remember(&mut self, was: Vec<(String, Value)>) {
        for (root, nodes) in was {
            if self.design.pointer(&root).is_some_and(|now| *now != nodes) {
                self.canvases.entry(root).or_default().remember(nodes);
            }
        }
        // The first amount of a form is in the organization's currency, however it came to it.
        if !self.had_money {
            begin::in_currency(&mut self.design["formSchema"], &self.currency);
        }
    }
    /// Changes the design. The fields are made anew, because the places they write to may have moved.
    pub fn change(&mut self, cx: &mut Context<Self>, act: impl FnOnce(&mut Value)) {
        let was = self.routes();
        act(&mut self.design);
        self.remember(was);
        self.refresh(cx);
    }
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.lines.clear();
        self.people.clear();
        (self.words, self.typing) = (None, None);
        self.keep(cx);
        cx.notify();
    }
    pub fn put(&mut self, path: &str, value: impl Into<Value>, cx: &mut Context<Self>) {
        let value = value.into();
        self.change(cx, |design| edit::put(design, path, Some(value)));
    }
    /// The results went to a table of the file, which the server wrote into the template.
    pub fn synced(&mut self, revision: i64, table: String, cx: &mut Context<Self>) {
        self.revision = Some(revision);
        self.original["reportingBaseFileId"] = self.design["reportingBaseFileId"].clone();
        self.original["reportingBaseTableId"] = table.as_str().into();
        self.put("/reportingBaseTableId", table, cx);
    }
    /// What is typed into one field is one step back.
    fn type_in(&mut self, path: &str, value: Option<Value>, cx: &mut Context<Self>) {
        let begins = self.typing.as_deref() != Some(path);
        let was = if begins { self.routes() } else { vec![] };
        // A bound is kept at two places, which must not say two things.
        if let Some(twin) = edit::twin_of(path) {
            edit::put(&mut self.design, &twin, value.clone());
        }
        edit::put(&mut self.design, path, value);
        self.typing = Some(path.to_owned());
        self.remember(was);
        self.keep(cx);
        cx.notify();
    }
    pub fn fields(&self) -> &[Value] {
        list(&self.design, "/formSchema/fields")
    }

    /// Whether it says enough to be saved.
    pub fn is_whole(&self) -> bool {
        let has_amount = amount::field(&self.design["formSchema"]).is_some();
        let route = |at: &Value| {
            let nodes = list(at, "/nodes");
            !nodes.is_empty() && !is_open(nodes, self.fields(), has_amount)
        };
        let others = list(&self.design, "/departmentOverrides");
        let audience = &self.design["submitterAudience"];
        let someone = text(audience, "/kind") == "everyone" || !list(audience, "/ids").is_empty();
        route(&self.design["chainSpec"])
            && someone
            && others
                .iter()
                .all(|one| one["chainSpec"].is_null() || route(&one["chainSpec"]))
    }
    /// What the server reviews, simulates and changes.
    pub fn input(&self) -> Value {
        let part = |name: &str| self.design[name].clone();
        let mut input = json!({
            "scopeDepartmentId": Some(text(&self.design, "/scopeDepartmentId")).filter(|id| !id.is_empty()),
            "design": {
                "name": part("name"), "formSchema": fields::folded(&self.design["formSchema"], &self.kept_form), "chainSpec": part("chainSpec"),
                "specialCases": part("specialCases"), "departmentOverrides": part("departmentOverrides"),
                "submitterAudience": part("submitterAudience"),
            },
        });
        if let Some(id) = &self.id {
            input["id"] = id.clone().into();
        }
        if let Some(revision) = self.revision {
            input["expectedRevision"] = revision.into();
        }
        // Without them the server goes by those it keeps with the draft.
        if let Some(changes) = self.design.get(CHANGES) {
            input[CHANGES] = changes.clone();
        }
        input
    }
    /// Takes a design the assistant changed.
    pub fn take(&mut self, design: &Value, cx: &mut Context<Self>) {
        let design = design.clone();
        self.planned = Some(self.design.clone());
        self.change(cx, |known| {
            for name in ["name", "formSchema", "chainSpec"] {
                known[name] = design[name].clone();
            }
            known["specialCases"] = rules(&design["specialCases"]);
        });
        self.set_up(true, cx);
        self.ends = true;
    }
    /// Goes back to the design as it was before the assistant changed it.
    fn unplan(&mut self, cx: &mut Context<Self>) {
        if let Some(design) = self.planned.take() {
            self.design = design;
            (self.ends, self.full) = (false, None);
            self.canvases.clear();
            self.refresh(cx);
        }
    }
    /// The quick setup, or the advanced one, each looked at from its beginning.
    pub fn set_up(&mut self, advanced: bool, cx: &mut Context<Self>) {
        (self.advanced, self.part) = (advanced, "basics");
        self.canvases.clear();
        self.keep(cx);
        cx.notify();
    }

    pub fn valid_timing(&self) -> bool {
        let hours = &self.design["specialCases"]["timeouts"];
        let reminder = hours["remindAfterHours"].as_f64();
        let escalation = hours["escalateAfterHours"].as_f64();
        matches!((reminder, escalation), (Some(first), Some(last)) if first > 0. && last > first)
    }

    pub fn save(&mut self, publish: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.valid_timing() {
            return;
        }
        let trimmed = |name: &str| text(&self.design, &format!("/{name}")).trim().to_owned();
        let some = |name: &str| Some(trimmed(name)).filter(|text| !text.is_empty());
        let mut input = self.design.clone();
        for (name, value) in [
            ("name", trimmed("name")),
            ("description", trimmed("description")),
        ] {
            input[name] = value.into();
        }
        for name in ["reportingBaseFileId", "reportingBaseTableId"] {
            input[name] = json!(some(name));
        }
        let form = fields::folded(&self.design["formSchema"], &self.kept_form);
        input["formSchema"] = form.clone();
        input["timeoutConfig"] = self.design["specialCases"]["timeouts"].clone();
        input["publish"] = publish.into();
        self.busy = true;
        cx.notify();
        let took = move |this: &mut Self,
                         answer: ows_ui::Answer<Template>,
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            this.busy = false;
            match answer {
                Ok(template) => {
                    // The limits go with the draft once, and what is undone does not bring them back.
                    edit::put(&mut this.design, &format!("/{CHANGES}"), None);
                    this.planned = None;
                    // The draft on this computer is of the template that was opened.
                    this.original = this.design.clone();
                    this.kept_form = form.clone();
                    this.keep(cx);
                    (this.id, this.revision, this.slug) = (
                        Some(template.id.clone()),
                        Some(template.updated_at),
                        template.slug.clone(),
                    );
                    this.of = format!("edit {}", template.id);
                    this.restored = false;
                    let word = if publish {
                        "approvals.templates.publishedNotice"
                    } else {
                        "approvals.templates.savedNotice"
                    };
                    toast(cx.text(word), window, cx);
                    this.read_versions(cx);
                    cx.emit(Said::Saved);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        };
        match &self.id {
            Some(id) => {
                input["id"] = id.clone().into();
                input["expectedRevision"] = json!(self.revision);
                // Where a template belongs is settled when it is made.
                edit::put(&mut input, "/scopeDepartmentId", None);
                cx.call_in::<TemplateUpdate>(window, input, took);
            }
            None => {
                input["scopeDepartmentId"] = json!(some("scopeDepartmentId"));
                if !self.slug.is_empty() {
                    input["slug"] = self.slug.clone().into();
                }
                cx.call_in::<TemplateCreate>(window, input, took);
            }
        }
    }

    pub fn role_names(&self) -> Vec<(String, SharedString)> {
        let named = |role: &Role| (role.id.clone(), SharedString::from(&role.name));
        self.roles.iter().map(named).collect()
    }
    pub fn group_names(&self) -> Vec<(String, SharedString)> {
        let named = |group: &Entry| (group.id.clone(), SharedString::from(&group.name));
        self.groups.iter().map(named).collect()
    }
    /// The fields an amount can come from, by the names this person reads.
    pub fn amounts(&self, cx: &gpui::App) -> Vec<(String, SharedString)> {
        let named = |field: Value| {
            let (id, label) = (text(&field, "/id"), text(&field, "/label"));
            let label = starters::say(&self.slug, &format!("field.{id}"), label, cx);
            (id.to_owned(), label.into())
        };
        let fields = amount::fields(&self.design["formSchema"]).into_iter();
        fields.map(named).collect()
    }

    /// The names of what a route may lead to.
    pub fn names(&self, cx: &Context<Self>) -> tools::Names {
        tools::Names {
            about: self.about.clone(),
            departments: self.departments(cx),
            roles: self.roles.clone(),
            groups: self.groups.clone(),
        }
    }
}

/// Where the design keeps the limits that a draft would change.
pub const CHANGES: &str = "limitChanges";
fn key_of(of: &str) -> String {
    format!("approvals design {of}")
}

/// A step of a route that begins with nobody chosen.
pub fn step(label: SharedString, mode: &str, target: Value) -> Value {
    json!({ "id": fresh(), "kind": "step", "label": label.as_ref(), "mode": mode, "target": target })
}

impl Designer {
    /// The parts of the advanced setup, in the order they stand.
    fn parts(&self) -> Vec<&'static str> {
        let versions = (!self.versions.is_empty()).then_some("versions");
        ["basics", "fields", "chain", "specialCases", "reporting"]
            .into_iter()
            .chain(versions)
            .collect()
    }
    /// The parts of the advanced setup with their places beside them, or over them where there is little room.
    fn draw_advanced(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut parts = vec![
            self.draw_basics(window, cx),
            self.draw_fields(window, cx),
            self.draw_chain(window, cx),
        ];
        parts.extend(self.draw_rest(window, cx));
        let names = self.parts();
        let parts: Vec<_> = parts
            .into_iter()
            .zip(names)
            .map(|(part, name)| {
                let looks = cx.listener(move |this, _: &gpui::MouseDownEvent, _, cx| {
                    if this.part != name {
                        this.part = name;
                        cx.notify();
                    }
                });
                part.flex_none()
                    .capture_any_mouse_down(looks)
                    .into_any_element()
            })
            .collect();
        let wide = self.width >= px(WIDE);
        let bar = self.draw_bar(cx).into_any_element();
        let all = std::iter::once(bar).chain(parts).collect();
        let all = self.draw_scroll(all, cx);
        let places = self.draw_places(wide, cx);
        match wide {
            true => row()
                .size_full()
                .items_stretch()
                .child(places)
                .child(div().relative().flex_1().min_w_0().h_full().child(all))
                .into_any_element(),
            false => column()
                .size_full()
                .child(places)
                .child(div().relative().w_full().flex_1().min_h_0().child(all))
                .into_any_element(),
        }
    }
    /// The quick setup: what it is called over the form and the route, which stand beside each other.
    fn draw_simple(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let bar = self.draw_bar(cx);
        let basics = self.draw_basics(window, cx).flex_none();
        let fields = self.draw_simple_fields(window, cx);
        let route = self.draw_chain(window, cx);
        let both = if self.width >= px(WIDE) {
            row()
                .items_stretch()
                .gap(px(16.))
                .child(fields.flex_1().min_w_0())
                .child(route.flex_1().min_w_0())
        } else {
            column().gap(px(16.)).child(fields).child(route)
        };
        let all = vec![
            bar.into_any_element(),
            basics.into_any_element(),
            both.flex_none().into_any_element(),
        ];
        self.draw_scroll(all, cx)
    }
    /// Each of these is a place that can be scrolled to.
    fn draw_scroll(&self, all: Vec<AnyElement>, _: &mut Context<Self>) -> AnyElement {
        div()
            .relative()
            .size_full()
            .child(
                column()
                    .id("design")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(16.))
                    .pt(px(16.))
                    // Under the last line stays room, so that a message in the corner never lies over its buttons.
                    .pb(px(72.))
                    .gap(px(16.))
                    .children(all),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }
    /// Shows a part, which stands behind the bar with the assistant.
    fn go(&mut self, name: &'static str, cx: &mut Context<Self>) {
        self.part = name;
        let at = self.parts().iter().position(|part| *part == name);
        self.scroll.scroll_to_top_of_item(at.map_or(0, |at| at + 1));
        cx.notify();
    }
    /// Shows the route of the advanced setup.
    pub fn show_route(&mut self, cx: &mut Context<Self>) {
        self.go("chain", cx);
    }
    /// What the keys do outside of a field: a step back in the route that is looked at, and Escape gives its room back.
    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (keys, key) = (event.keystroke.modifiers, event.keystroke.key.as_str());
        if key == "escape" && self.full.take().is_some() {
            cx.stop_propagation();
            cx.notify();
        } else if self.advanced && keys.secondary(cx) && !keys.alt && matches!(key, "z" | "y") {
            let root = self.full.clone().unwrap_or("/chainSpec/nodes".into());
            cx.stop_propagation();
            self.travel(&root, key == "z" && !keys.shift, cx);
        }
    }
}
/// Where the places stand beside the parts, and the two halves of the quick setup beside each other.
const WIDE: f32 = 820.;

impl Render for Designer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn.clear();
        let full = self.full.clone().filter(|_| self.advanced);
        let body = match &full {
            Some(root) => {
                let route = self.draw_canvas(&root.clone(), window, cx).flex_none();
                self.draw_scroll(vec![route.into_any_element()], cx)
            }
            None if self.advanced => self.draw_advanced(window, cx),
            None => self.draw_simple(window, cx),
        };
        let drawn = &self.drawn;
        self.limits.retain(|step, _| drawn.contains(step));
        let whole = full.is_none();
        column()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .children(whole.then(|| self.draw_head(cx)))
            .child(
                ground(cx).child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(measured(
                            |this: &mut Self, size, cx| {
                                if this.width != size.width {
                                    this.width = size.width;
                                    cx.notify();
                                }
                            },
                            cx,
                        ))
                        .child(body)
                        .named("design"),
                ),
            )
            .children(whole.then(|| self.draw_foot(cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_written_as_its_place_holds_it() {
        assert_eq!(Kind::Number.read("12"), Some(json!(12)));
        assert_eq!(Kind::Number.read(""), None);
        assert_eq!(
            Kind::Names("row").read("One, , Two"),
            Some(json!([{ "id": "row_1", "label": "One" }, { "id": "row_2", "label": "Two" }]))
        );
        let compared = |numeric, several| Kind::Compared { numeric, several };
        assert_eq!(compared(true, false).read("4.5"), Some(json!(4.5)));
        assert_eq!(compared(false, false).read("4.5"), Some(json!("4.5")));
        assert_eq!(compared(false, true).read("a, b"), Some(json!(["a", "b"])));
        assert_eq!(
            Kind::Names("row").write(Some(&json!([{ "label": "One" }, { "label": "Two" }]))),
            "One, Two"
        );
    }

    #[test]
    fn rules_an_older_template_does_not_say_are_the_usual_ones() {
        let rules = rules(
            &json!({ "duplicateApprover": "require_each", "timeouts": { "remindAfterHours": 4 } }),
        );
        assert_eq!(rules["duplicateApprover"], "require_each");
        assert_eq!(
            rules["timeouts"],
            json!({ "remindAfterHours": 4, "escalateAfterHours": 72, "action": "escalate_next_level" })
        );
        assert_eq!(rules["awayDelegate"]["enabled"], true);
    }
}
