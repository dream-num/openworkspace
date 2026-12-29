//! Choosing a variable: the button that offers those that fit, what it opens, and the variable a value is.

use super::{Editor, form::filled};
use crate::{
    draw::marker,
    model::{
        expression::{Part, Reference},
        variables::{Variable, fits},
    },
    words,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Focusable, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Icon,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    popover::Popover,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Pressed, base_button, column, input, row, symbol},
    tip::Tip,
    written::seeks,
};
use serde_json::Value;
use std::rc::Rc;

/// As many outputs of the only step there is stand open at once.
const OPEN: usize = 6;

/// A variable as it is offered: with the step it comes from.
struct Output {
    source: String,
    group: SharedString,
    reference: Reference,
    label: SharedString,
}
impl Output {
    fn of(variable: &Variable, cx: &App) -> Self {
        let reference = &variable.reference;
        let chip = words::chip(reference, cx);
        let title = variable.schema["title"].as_str().unwrap_or_default();
        let last = matches!(reference.path.last(), Some(Part::Name(name)) if name == title);
        let label = if reference.variable == "workflow" && !title.is_empty() && !last {
            format!("{title} \u{b7} {chip}").into()
        } else {
            chip
        };
        let first = reference.path.first().map(|part| match part {
            Part::Name(name) => name.clone(),
            Part::At(at) => at.to_string(),
        });
        let (source, group) = match reference.variable.as_str() {
            "workflow" => ("workflow".to_owned(), cx.text("flows.chip.starter")),
            "context" => {
                let step = first.unwrap_or_default();
                (format!("context {step}"), step.into())
            }
            other => (other.to_owned(), other.to_owned().into()),
        };
        Self {
            source,
            group,
            reference: reference.clone(),
            label,
        }
    }
}

type Chosen = Rc<dyn Fn(Reference, &mut Window, &mut App)>;

/// What the button opens: the outputs by the step they come from, and what finds one of them.
struct Outputs {
    all: Vec<Output>,
    search: Entity<InputState>,
    /// The steps whose outputs are shown.
    open: Vec<String>,
    chosen: Chosen,
    _typed: Subscription,
}
impl Outputs {
    fn new(all: Vec<Output>, chosen: Chosen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("flows.panel.searchVariables");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => this.first(window, cx),
            _ => {}
        });
        let only = all.first().map(|one| one.source.clone());
        let only = only.filter(|only| all.iter().all(|one| one.source == *only));
        Self {
            open: only.filter(|_| all.len() <= OPEN).into_iter().collect(),
            all,
            search,
            chosen,
            _typed: typed,
        }
    }
    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }
    fn fits(&self, query: &str) -> Vec<&Output> {
        let fits = |one: &&Output| {
            let written = one.reference.written().to_lowercase();
            query.is_empty() || one.label.to_lowercase().contains(query) || written.contains(query)
        };
        self.all.iter().filter(fits).collect()
    }
    /// Enter takes the first of what was searched for.
    fn first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let first = self.fits(&query).first().map(|one| one.reference.clone());
        if let Some(first) = first.filter(|_| !query.is_empty()) {
            (self.chosen.clone())(first, window, cx);
        }
    }
    fn output(&self, one: &Output, inset: f32, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let written = one.reference.written();
        let (reference, chosen) = (one.reference.clone(), self.chosen.clone());
        row()
            .id(SharedString::from(written.clone()))
            .role(Role::Button)
            .aria_label(one.label.clone())
            .relative()
            .min_h(px(32.))
            .py(px(6.))
            .ps(px(inset))
            .pe(px(8.))
            .rounded(px(4.))
            .hover(|line| line.bg(paint.state_hover))
            .pressed(paint.focus_ring)
            .on_click(move |_, window, cx| chosen(reference.clone(), window, cx))
            .child(div().min_w_0().says(one.label.clone()))
            .named(format!("option {written}"))
            .into_any_element()
    }
}
impl Focusable for Outputs {
    fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
        self.search.focus_handle(cx)
    }
}
impl Render for Outputs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let query = self.query(cx);
        let found = self.fits(&query);
        let mut groups: Vec<(&Output, Vec<&Output>)> = vec![];
        for one in &found {
            match groups.iter_mut().find(|(of, _)| of.source == one.source) {
                Some((_, all)) => all.push(one),
                None => groups.push((one, vec![one])),
            }
        }
        let search = gpui::Styled::h(input(seeks(&self.search, cx), cx), px(32.))
            .rounded(px(16.))
            .border_color(paint.outline_variant)
            .bg(paint.surface);
        let said = |id: &str| {
            div()
                .mt(px(8.))
                .mb(px(4.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(paint.on_surface_variant)
                .says(cx.text(id))
        };
        let groups = groups.into_iter().map(|(of, all)| {
            if !query.is_empty() {
                return column().children(all.into_iter().map(|one| self.output(one, 8., cx)));
            }
            let open = self.open.contains(&of.source);
            let source = of.source.clone();
            let head = row()
                .id(SharedString::from(format!("source {source}")))
                .role(Role::Button)
                .aria_label(of.group.clone())
                .aria_expanded(open)
                .relative()
                .min_h(px(32.))
                .py(px(6.))
                .px(px(8.))
                .rounded(px(4.))
                .pressed(paint.focus_ring)
                .on_click(cx.listener(move |this, _, _, cx| {
                    match this.open.iter().position(|one| *one == source) {
                        Some(at) => drop(this.open.remove(at)),
                        None => this.open.push(source.clone()),
                    }
                    cx.notify();
                }))
                .gap(px(3.))
                .child(marker(open, 14.).ms(px(-3.)))
                .child(div().min_w_0().child(of.group.clone()))
                .named(format!("source {}", of.group));
            let all = all.into_iter().filter(|_| open);
            let all: Vec<_> = all.map(|one| self.output(one, 20., cx)).collect();
            column().child(head).children(all)
        });
        let groups: Vec<_> = groups.collect();
        let list = div()
            .id("outputs")
            .max_h(px(320.))
            .overflow_y_scroll()
            .px(px(24.))
            .py(px(12.))
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(paint.on_surface)
            .child(div().relative().child(search).named("search"))
            .child(said("flows.panel.availableOutputs"));
        if groups.is_empty() {
            return list.child(said("flows.panel.noMatchingVariables"));
        }
        list.children(groups)
    }
}

impl Editor {
    /// The button that chooses a variable whose kind fits. Where nothing does, it says so unless it may be left out.
    pub(super) fn variable(
        &self,
        key: &str,
        schema: &Value,
        optional: bool,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, Reference, &mut Window, &mut Context<Self>) + 'static,
    ) -> Option<Div> {
        let offered = self
            .variables
            .iter()
            .filter(|variable| fits(variable, schema));
        let offered: Vec<_> = offered.cloned().collect();
        self.choice_of(key, offered, optional, cx, chosen)
    }

    pub(super) fn choice_of(
        &self,
        key: &str,
        offered: Vec<Variable>,
        optional: bool,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, Reference, &mut Window, &mut Context<Self>) + 'static,
    ) -> Option<Div> {
        if !self.is_editable() || offered.is_empty() && optional {
            return None;
        }
        let paint = cx.paint();
        let name = SharedString::from(format!("variable {key}"));
        let line = row().flex_none();
        if offered.is_empty() {
            let none = filled(name, "", cx.text("flows.panel.noVariables"), cx);
            let none = none
                .bg(paint.surface_container)
                .text_color(paint.on_surface_variant);
            return Some(line.child(none.disabled(true)));
        }
        let (view, chosen) = (cx.entity(), Rc::new(chosen));
        let button = filled(
            name.clone(),
            "add",
            cx.text("flows.panel.insertVariable"),
            cx,
        );
        let id = SharedString::from(format!("outputs {key}"));
        let list = Popover::new(id.clone())
            .trigger(button)
            .rounded(px(12.))
            .p_0()
            .w(px(320.))
            .bg(paint.page)
            .content(move |_, window, cx| {
                let popover = cx.entity();
                let all = offered.iter().map(|one| Output::of(one, cx));
                let all: Vec<_> = all.collect();
                let (view, chosen) = (view.clone(), chosen.clone());
                window.use_keyed_state(id.clone(), cx, move |window, cx| {
                    let chosen = move |one: Reference, window: &mut Window, cx: &mut App| {
                        popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                        let (view, chosen) = (view.clone(), chosen.clone());
                        window.defer(cx, move |window, cx| {
                            view.update(cx, |this, cx| chosen(this, one, window, cx));
                        });
                    };
                    let outputs = Outputs::new(all, Rc::new(chosen), window, cx);
                    let focus = outputs.focus_handle(cx);
                    window.defer(cx, move |window, cx| window.focus(&focus, cx));
                    outputs
                })
            });
        Some(line.child(div().relative().child(list).named(name)))
    }

    /// A value that is a variable, with a button to take it away.
    pub(super) fn chip(
        &self,
        key: &str,
        reference: &Reference,
        cx: &mut Context<Self>,
        removed: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let paint = cx.paint();
        let mut known = self.variables.iter();
        let known = known.find(|variable| variable.reference == *reference);
        let title = known
            .filter(|_| reference.variable == "workflow")
            .and_then(|variable| variable.schema["title"].as_str())
            .filter(|title| !title.is_empty())
            .map(|title| SharedString::from(title.to_owned()));
        let label = title.unwrap_or_else(|| words::chip(reference, cx));
        let remove = cx.text_with(
            "flows.panel.removeVariable",
            &[("name", label.to_string().into())],
        );
        let id = SharedString::from(format!("clear {key}"));
        let chip = row()
            .max_w_full()
            .min_w_0()
            .min_h(px(32.))
            .gap(px(4.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(12.))
            .bg(paint.secondary_container)
            .text_color(paint.on_secondary_container)
            .line_height(px(20.))
            .font_weight(ows_ui::MEDIUM)
            .child(div().min_w_0().says(label));
        let chip = chip.when(self.is_editable(), |chip| {
            let cross: Icon = symbol("close").min_size(px(14.)).max_size(px(14.));
            let cross = base_button(id.clone())
                .ghost()
                .size(px(18.))
                .p_0()
                .rounded(px(9.))
                .icon(cross)
                .text_color(paint.on_secondary_container)
                .accessibility_label(remove.clone())
                .tip(remove)
                .on_click(cx.listener(move |this, _, window, cx| removed(this, window, cx)));
            chip.child(div().relative().flex_none().child(cross).named(id))
        });
        row().child(chip)
    }
}
