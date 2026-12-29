//! The three parts of a skill, to write or change where it stands, and the flows that its instructions name.

use crate::skill_text::{self, Linked};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    input::{InputEvent, InputState, TextareaState},
    scroll::ScrollableElement,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    fields::{hint, problem},
    parts::{area, column, field, input, row, symbol, tiny_icon_button},
};

/// `SKILL_LIMITS` of platform/core/src/skills.ts.
const NAME_MOST: usize = 100;
const LINE_MOST: usize = 1024;
const INSTRUCTIONS_MOST: usize = 20_000;

/// What is written so far, or what a form begins with.
#[derive(Clone, Default, PartialEq)]
pub struct Begun {
    pub name: String,
    pub description: String,
    pub instructions: String,
}

pub struct SkillForm {
    name: Entity<InputState>,
    line: Entity<InputState>,
    body: Entity<TextareaState>,
    linked: Vec<Linked>,
    /// The flows that can be named now.
    there: Vec<Linked>,
    /// Whether they are offered.
    adds: bool,
    /// What the skill was when this began.
    was: Begun,
}

impl SkillForm {
    pub fn new(begun: &Begun, there: &[Linked], window: &mut Window, cx: &mut App) -> Entity<Self> {
        let (body, linked) = skill_text::read(&begun.instructions);
        let line = |value: &str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(value.to_owned()))
        };
        cx.new(|cx| {
            let name = line(&begun.name, window, cx);
            let applies = line(&begun.description, window, cx);
            let words = cx.text("copilot.skills.linePlaceholder");
            applies.update(cx, |applies, cx| applies.set_placeholder(words, window, cx));
            let body = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(10, 24)
                    .default_value(body.to_owned())
            });
            for one in [&name, &applies] {
                cx.subscribe(one, |_: &mut Self, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                })
                .detach();
            }
            cx.subscribe(&body, |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            Self {
                name,
                line: applies,
                body,
                linked,
                there: there.to_vec(),
                adds: false,
                was: begun.clone(),
            }
        })
    }

    pub fn begun(&self, cx: &App) -> Begun {
        let body = self.body.read(cx).value();
        Begun {
            name: self.name.read(cx).value().trim().to_owned(),
            description: self.line.read(cx).value().trim().to_owned(),
            instructions: skill_text::write(body.trim_end(), &self.linked),
        }
    }
    pub fn is_changed(&self, cx: &App) -> bool {
        self.begun(cx) != self.was
    }
    /// Whether nothing is missing or too long.
    pub fn is_ready(&self, cx: &App) -> bool {
        let Begun {
            name,
            description,
            instructions,
        } = self.begun(cx);
        let fits = |text: &str, most: usize| !text.is_empty() && text.chars().count() <= most;
        let written = !self.body.read(cx).value().trim().is_empty();
        fits(&name, NAME_MOST) && fits(&description, LINE_MOST) && written && {
            instructions.encode_utf16().count() <= INSTRUCTIONS_MOST
        }
    }

    fn flows(&self, cx: &mut Context<Self>) -> Option<Div> {
        let rest = self.there.iter();
        let is_new = |flow: &&Linked| !self.linked.iter().any(|one| one.id == flow.id);
        let rest: Vec<_> = rest.filter(is_new).cloned().collect();
        if self.linked.is_empty() && self.there.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let named = self.linked.iter().enumerate().map(|(at, flow)| {
            let now = self.there.iter().find(|one| one.id == flow.id);
            let name = now.map_or(&flow.name, |now| &now.name);
            let words = cx.text_with("copilot.skills.removeFlow", &[("name", name.into())]);
            let away = tiny_icon_button(("remove-flow", at), "close", words)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.linked.remove(at);
                    cx.notify();
                }))
                .named(format!("remove flow {at}"));
            flow_line(flow, &self.there, cx)
                .child(away)
                .into_any_element()
        });
        let named: Vec<_> = named.collect();
        let (icon, words) = match self.adds {
            true => (None, "copilot.skills.cancel"),
            false => (Some("add"), "copilot.skills.addFlow"),
        };
        let add = row()
            .id("add-flow")
            .role(Role::Button)
            .aria_label(cx.text(words))
            .aria_expanded(self.adds)
            .tab_index(0)
            .relative()
            .min_h(px(36.))
            .gap(px(6.))
            .text_color(paint.primary)
            .font_weight(MEDIUM)
            .cursor_pointer()
            .hover(|add| add.underline())
            .focus_visible(|add| add.underline())
            .children(icon.map(|icon| symbol(icon).size(px(18.))))
            .says(cx.text(words))
            .on_click(cx.listener(|this, _, _, cx| {
                this.adds = !this.adds;
                cx.notify();
            }))
            .named("add-flow");
        let help = (self.adds || !self.linked.is_empty())
            .then(|| hint(cx.text("copilot.skills.flowHelp"), cx));
        let offered = self.adds.then(|| match rest.is_empty() {
            true => hint(cx.text("copilot.skills.flowEmpty"), cx).into_any_element(),
            false => self.offered(rest, cx),
        });
        let part = column().w_full().gap(px(8.)).children(named);
        Some(
            part.child(row().child(add))
                .children(help)
                .children(offered),
        )
    }
    fn offered(&self, rest: Vec<Linked>, cx: &mut Context<Self>) -> AnyElement {
        let hover = cx.paint().secondary_container;
        let rows = rest.into_iter().map(|flow| {
            let line = flow_line(&flow, &self.there, cx);
            let name = format!("add flow {}", flow.id);
            line.id(SharedString::from(name.clone()))
                .role(Role::Button)
                .aria_label(flow.name.clone())
                .tab_index(0)
                .relative()
                .cursor_pointer()
                .hover(move |line| line.bg(hover))
                .focus_visible(move |line| line.bg(hover))
                .child(symbol("add").size(px(18.)).flex_none())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.linked.push(flow.clone());
                    this.adds = false;
                    cx.notify();
                }))
                .named(name)
        });
        let rows: Vec<_> = rows.collect();
        div()
            .id("flows-offered")
            .w_full()
            .max_h(px(240.))
            .child(column().gap(px(8.)).children(rows))
            .overflow_y_scrollbar()
            .into_any_element()
    }
}

/// A flow a skill names, and whether it is still what it was.
pub fn flow_line(flow: &Linked, there: &[Linked], cx: &App) -> Div {
    let now = there.iter().find(|one| one.id == flow.id);
    let changed = match now {
        None => Some("copilot.skills.flowMissing"),
        Some(now) if now.revision != flow.revision => Some("copilot.skills.flowChanged"),
        _ => None,
    };
    let name = now.map_or(&flow.name, |now| &now.name);
    let words = column()
        .flex_1()
        .min_w_0()
        .child(SharedString::from(name))
        .children(changed.map(|text| hint(cx.text(text), cx)));
    row()
        .w_full()
        .gap(px(12.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(12.))
        .bg(cx.paint().surface_container_low)
        .child(symbol("conversion_path").size(px(20.)).flex_none())
        .child(words)
}

impl Render for SkillForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let over = self.begun(cx).instructions.encode_utf16().count();
        let over = over.saturating_sub(INSTRUCTIONS_MOST);
        let over = (over > 0).then(|| {
            let given = [("count", over.into())];
            problem(cx.text_with("copilot.skills.flowLength", &given), cx)
        });
        let line = |state: &Entity<InputState>, name: &'static str, label: &str, cx: &App| {
            let label = cx.text(label);
            let one = input(state, cx).aria_label(label.clone());
            field(label, div().relative().child(one).named(name), cx)
        };
        let words = cx.text("copilot.skills.instructions");
        let body = area(&self.body, cx).aria_label(words.clone());
        let body = div().relative().child(body).named("instructions");
        column()
            .w_full()
            .gap(px(14.))
            .child(line(&self.name, "name", "copilot.skills.name", cx))
            .child(line(&self.line, "line", "copilot.skills.line", cx))
            .child(field(
                words,
                column().gap(px(4.)).child(body).children(over),
                cx,
            ))
            .children(self.flows(cx))
    }
}
