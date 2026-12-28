//! What the panels are made of, whatever stands in them: a label over its control, hints and problems, a choice, a line
//! that folds, a box around what belongs together, and the two ways a value is read.

use super::Editor;
use crate::{
    choose::{FEW, Offer, choice},
    draw::{FIELD, INSET, OVER, ROUND, holds, marker, offered_in, rests, seeks},
    model::expression::{Reference, body, is_expression},
};
use gpui::{App, Context, Div, Role, SharedString, Stateful, Window, div, prelude::*, px};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants};
use ows_ui::{
    Named, Paints, Words,
    parts::{Pressed, base_button, column, icon_button, row, symbol},
};
use serde_json::Value;
use std::rc::Rc;

/// What a panel is called.
pub fn title_of(title: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(px(22.))
        .line_height(px(28.))
        .font_weight(ows_ui::MEDIUM)
        .child(title.into())
}
/// What a panel about the flow as a whole is called, such as its versions: the page's plain heading.
pub fn heading(title: impl Into<SharedString>) -> Div {
    title_of(title)
        .text_size(px(21.))
        .line_height(px(24.))
        .font_weight(gpui::FontWeight::BOLD)
}
/// The name of a field.
pub fn name_of(label: impl Into<SharedString>) -> Div {
    div()
        .w_full()
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(ows_ui::MEDIUM)
        .child(label.into())
}
/// A label over a control, as every field of the panel has it.
pub fn labeled(label: impl Into<SharedString>, control: impl IntoElement) -> Div {
    let field = column().w_full().min_w_0().gap(px(4.));
    field.child(name_of(label)).child(control)
}
/// What a field or a form says about itself, in the page's smallest letters.
pub fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    small(cx)
        .text_color(cx.paint().on_surface_variant)
        .child(text.into())
}
fn small(_: &App) -> Div {
    div()
        .w_full()
        .text_size(px(11.))
        .line_height(px(16.))
        .font_weight(ows_ui::MEDIUM)
}
/// What a step does, under its head.
pub fn lead(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .w_full()
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(cx.paint().on_surface_variant)
        .child(text.into())
}
pub fn wrong(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .w_full()
        .text_size(px(12.))
        .line_height(px(15.))
        .text_color(cx.paint().error)
        .child(text.into())
}
/// A line around what belongs together, such as the values a flow asks for.
pub fn boxed(cx: &App) -> Div {
    column()
        .w_full()
        .min_w_0()
        .gap(px(8.))
        .p(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(cx.paint().divider_soft)
}
/// A field that waits for something else first, such as a value for what it is compared with. It looks like any other.
pub fn waits(value: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .w_full()
        .h(px(FIELD))
        .px(px(INSET))
        .gap(px(8.))
        .rounded(px(ROUND))
        .border_1()
        .border_color(paint.line())
        .bg(paint.surface)
        .child(div().flex_1().min_w_0().truncate().child(value.into()))
}
/// A choice that waits so: its arrow is pale.
pub fn waits_to_choose(value: impl Into<SharedString>, cx: &App) -> Div {
    let arrow = symbol("arrow_drop_down").size(px(16.)).flex_none();
    waits(value, cx).child(arrow.text_color(cx.paint().on_surface_disabled))
}
/// A button of words in the flow of a form: in the main color, and without a ground until the pointer comes. An empty
/// `icon` is none.
pub fn link(
    name: impl Into<SharedString>,
    icon: &str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let paint = cx.paint();
    let looks = ButtonCustomVariant::new(cx)
        .foreground(paint.primary)
        .hover(paint.state_hover)
        .active(paint.state_hover);
    pill(name, icon, 16., label, 6.)
        .custom(looks)
        .px(px(8.))
        .rounded(px(16.))
}
/// The same on a quiet ground: what else can be done about the field over it. Its sign is a little larger.
pub fn soft(
    name: impl Into<SharedString>,
    icon: &str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let paint = cx.paint();
    let looks = ButtonCustomVariant::new(cx)
        .foreground(paint.primary)
        .hover(paint.secondary_container)
        .active(paint.secondary_container)
        .hover_foreground(paint.on_secondary_container);
    pill(name, icon, 18., label, 6.)
        .custom(looks)
        .bg(paint.surface_container)
}
/// The one that puts a variable into a field.
pub fn filled(
    name: impl Into<SharedString>,
    icon: &str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let paint = cx.paint();
    let looks = ButtonCustomVariant::new(cx)
        .foreground(paint.on_secondary_container)
        .hover(paint.secondary_container)
        .active(paint.secondary_container);
    pill(name, icon, 16., label, 4.)
        .custom(looks)
        .bg(paint.secondary_container)
}
fn pill(
    name: impl Into<SharedString>,
    icon: &str,
    size: f32,
    label: impl Into<SharedString>,
    gap: f32,
) -> Button {
    let label = label.into();
    // The button's own room between its sign and its words is wider than the page's.
    let sign = (!icon.is_empty()).then(|| symbol(icon).size(px(size)).flex_none());
    let line = row().gap(px(gap)).children(sign).child(label.clone());
    base_button(name.into())
        .h(px(32.))
        .px(px(9.))
        .rounded(px(12.))
        .font_weight(ows_ui::MEDIUM)
        .accessibility_label(label)
        .child(line)
}

/// A round button at the end of a line of the panel, as high as the field beside it.
pub fn round(
    id: impl Into<SharedString>,
    icon: &str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let button = icon_button(id.into(), icon, label);
    let icon = symbol(icon).min_size(px(20.)).max_size(px(20.));
    button
        .size(px(36.))
        .rounded(px(18.))
        .text_color(cx.paint().on_surface_variant)
        .icon(icon)
}

/// The variable a value is, where it is nothing else.
pub fn reference(value: &Value) -> Option<Reference> {
    let text = value.as_str().filter(|text| is_expression(text))?;
    Reference::read(body(text))
}
pub fn of_reference(reference: &Reference) -> Value {
    crate::model::expression::written(&reference.written()).into()
}
/// The items of a list, or none yet. Nothing where the value is something else.
pub fn listed(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::Null => Some(vec![]),
        Value::Array(items) => Some(items.clone()),
        _ => None,
    }
}

impl Editor {
    /// Whether the checks found an error in a place of the definition.
    pub(super) fn is_wrong(&self, pointer: &str) -> bool {
        self.finding_at(pointer).is_some() || self.is_part_wrong(pointer)
    }
    /// Whether it stands inside a field that is wrong as a whole, such as the parts of a time that is missing.
    pub(super) fn is_part_wrong(&self, pointer: &str) -> bool {
        self.findings.iter().flatten().any(|finding| {
            let inside = pointer.strip_prefix(finding.pointer.as_str());
            finding.error
                && finding.pointer.contains("/with/")
                && inside.is_some_and(|rest| rest.starts_with('/'))
        })
    }
    fn finding_at(&self, pointer: &str) -> Option<&super::Finding> {
        let inside = format!("{pointer}/");
        self.findings.iter().flatten().find(|finding| {
            finding.error && (finding.pointer == pointer || finding.pointer.starts_with(&inside))
        })
    }
    /// The same without what would mend it, for the steps whose form says that already.
    pub(super) fn fault_at(&self, pointer: &str, cx: &App) -> Option<Div> {
        let found = self.finding_at(pointer)?;
        let words = wrong(found.message.clone(), cx);
        Some(words.relative().named("problem"))
    }
    /// The first error the checks found in a place of the definition.
    pub(super) fn problem_at(&self, pointer: &str, cx: &App) -> Option<Div> {
        let found = self.finding_at(pointer)?;
        let words = wrong(format!("{} {}", found.message, found.fix), cx);
        Some(words.relative().named("problem"))
    }

    /// The first error in the first of some places that has one, for a field that speaks for all of them.
    pub(super) fn problem_of(&self, pointers: &[&str], cx: &App) -> Option<Div> {
        pointers
            .iter()
            .find_map(|pointer| self.problem_at(pointer, cx))
    }

    /// A choice among a few in a menu, or among many in a list that is searched.
    pub(super) fn select(
        &self,
        name: impl Into<SharedString>,
        options: Vec<(String, SharedString)>,
        current: &str,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let name = name.into();
        let is_wrong = self.is_wrong(&name);
        self.select_of(name, options, current, FEW, is_wrong, cx, chosen)
    }
    /// The same with its own number that a menu still holds, and with its own word on whether it is wrong.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn select_of(
        &self,
        name: impl Into<SharedString>,
        options: Vec<(String, SharedString)>,
        current: &str,
        most: usize,
        is_wrong: bool,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let name = name.into();
        let label = options
            .iter()
            .find(|(value, _)| value == current)
            .map_or_else(|| cx.text("flows.panel.choose"), |(_, label)| label.clone());
        let error = cx.paint().error;
        let marked = move |field: Button| field.when(is_wrong, |field| field.border_color(error));
        if !self.is_editable() {
            return div().child(marked(rests(name, label, cx)));
        }
        let view = cx.entity();
        let chosen = Rc::new(chosen);
        let chosen = move |value: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| chosen(this, value, window, cx));
        };
        if options.len() <= most {
            let mut options = options;
            if !options.iter().any(|(value, _)| value == current) {
                options.insert(0, (current.to_owned(), label.clone()));
            }
            let offers = options.iter();
            let offers = offers.map(|(value, label)| {
                let holds = (value != OVER).then_some(value == current);
                (holds, label.clone())
            });
            let field = marked(holds(name.clone(), label, cx));
            return offered_in(name, field, offers.collect(), move |at, window, cx| {
                chosen(options[at].0.clone(), window, cx);
            });
        }
        let mut over = SharedString::default();
        let mut offers = vec![];
        for (value, label) in &options {
            if value == OVER {
                over = label.clone();
            } else {
                offers.push(Offer::new(value, label.clone()).group(over.clone()));
            }
        }
        let field = marked(seeks(
            SharedString::from(format!("{name} field")),
            label,
            cx,
        ));
        let what = cx.text("flows.panel.choose");
        choice(name, field, what, current, offers, chosen, cx)
    }

    /// A line that opens and closes what stands under it, with the page's small triangle.
    pub(super) fn disclosure(
        &self,
        name: &str,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> (Div, bool) {
        let open = self.manual.contains_key(name);
        let line = self.unfolding(fold(name.to_owned(), label, open, cx), name, cx);
        (row().child(line.named(name.to_owned())), open)
    }
    pub(super) fn unfolding(
        &self,
        line: Stateful<Div>,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = name.to_owned();
        line.on_click(cx.listener(move |this, _, _, cx| {
            if this.manual.remove(&key).is_none() {
                this.manual.insert(key.clone(), String::new());
            }
            cx.notify();
        }))
    }
}

/// The line of what folds: closed the triangle points to the words, open down to what they opened.
pub fn fold(
    name: impl Into<SharedString>,
    label: SharedString,
    open: bool,
    cx: &App,
) -> Stateful<Div> {
    folds(name, label, open, 11., cx).font_weight(ows_ui::MEDIUM)
}
/// The same in letters of another size, as light as the text around it.
pub fn folds(
    name: impl Into<SharedString>,
    label: SharedString,
    open: bool,
    letters: f32,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(name.into())
        .role(Role::Button)
        .aria_expanded(open)
        .aria_label(label.clone())
        .relative()
        .py(px(4.))
        .text_size(px(letters))
        .line_height(px(16.))
        .text_color(paint.primary)
        .rounded(px(4.))
        .pressed(paint.focus_ring)
        .gap(px(3.))
        .child(marker(open, letters).ml(px(-3.)))
        .child(label)
}
