//! The search over the tasks. A plain word is looked for in titles and ids. What the project knows by that word is
//! offered as a condition, and only choosing it makes one.

use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, SharedString, Subscription, Window, deferred, div,
    prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_ui::{
    Named, Paints, Sides, Words,
    cut::cut,
    parts::{column, icon_button, row, small_input, symbol},
};

use super::criteria::offered;
use crate::work::{Work, label, model::Filter, tone::dot};

const MOST: usize = 10;

#[derive(Clone, Debug, PartialEq)]
struct Offered {
    field: String,
    name: SharedString,
    value: String,
    choice: String,
    color: String,
}
pub struct Search {
    work: Entity<Work>,
    line: Entity<InputState>,
    /// A field and what is written of its value. The rows stay as they are meanwhile.
    expression: Option<String>,
    offers: Vec<Offered>,
    is_open: bool,
    at: usize,
    _heard: Vec<Subscription>,
}
impl EventEmitter<DismissEvent> for Search {}
impl Focusable for Search {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.line.focus_handle(cx)
    }
}

/// The field and the value of `priority: high`, for either colon.
pub fn split(text: &str) -> Option<(&str, &str)> {
    let at = text.find([':', '\u{ff1a}'])?;
    let long = text[at..].chars().next().map_or(1, char::len_utf8);
    Some((text[..at].trim(), text[at + long..].trim()))
}

impl Search {
    pub fn new(work: Entity<Work>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (hint, query) = (
            cx.text("projects.plan.search"),
            work.read(cx).view.query.clone(),
        );
        let line = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .default_value(query)
        });
        let heard = vec![
            cx.subscribe(&line, |this, _, event, cx| match event {
                InputEvent::Change => this.written(cx),
                InputEvent::Blur => {
                    this.is_open = false;
                    cx.notify();
                }
                _ => {}
            }),
            // Another view, or the sign that takes the search away, changes what is looked for.
            cx.observe_in(&work, window, |this, work, window, cx| {
                let query = work.read(cx).view.query.clone();
                let is_same = this.line.read(cx).value() == query;
                if this.expression.is_none() && !is_same {
                    this.line
                        .update(cx, |line, cx| line.set_value(query, window, cx));
                }
            }),
        ];
        Self {
            work,
            line,
            expression: None,
            offers: vec![],
            is_open: false,
            at: 0,
            _heard: heard,
        }
    }
    fn written(&mut self, cx: &mut Context<Self>) {
        let text = self.line.read(cx).value().to_string();
        let lower = text.to_lowercase();
        let work = self.work.read(cx);
        let is_of_field = split(&lower).is_some_and(|(prefix, _)| {
            let mut fields = work.model.filterable().into_iter();
            !prefix.is_empty()
                && fields.any(|(field, name)| {
                    (name.to_lowercase() == prefix || field == prefix)
                        && work.model.options(&field).is_some()
                })
        });
        self.is_open = !text.is_empty();
        self.expression = is_of_field.then(|| text.clone());
        self.at = 0;
        let query = if is_of_field { String::new() } else { text };
        self.offers = find(work, lower.trim(), cx);
        if work.view.query != query {
            self.work.update(cx, |work, cx| {
                work.update(|view| view.query = query, cx);
            });
        }
        cx.notify();
    }
    fn take(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.offers.get(at).cloned() else {
            return;
        };
        (self.expression, self.is_open) = (None, false);
        self.line
            .update(cx, |line, cx| line.set_value("", window, cx));
        self.work.update(cx, |work, cx| {
            work.update(
                |view| {
                    view.query.clear();
                    view.filters.push(Filter {
                        field: offer.field,
                        op: "is".into(),
                        value: offer.value,
                    });
                },
                cx,
            );
        });
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let is_shown = self.is_open && !self.offers.is_empty();
        let count = self.offers.len();
        match event.keystroke.key.as_str() {
            "down" if is_shown => self.at = (self.at + 1) % (count + 1),
            "up" if is_shown => self.at = (self.at + count) % (count + 1),
            // None is taken until one was gone to.
            "enter" if is_shown && self.at > 0 => self.take(self.at - 1, window, cx),
            "escape" if is_shown => self.is_open = false,
            "escape" => cx.emit(DismissEvent),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn draw_offers(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.is_open || self.offers.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let lines = self.offers.iter().enumerate().map(|(at, offer)| {
            row()
                .id(("offer", at))
                .relative()
                .gap(px(8.))
                .h(px(32.))
                .px(px(10.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(self.at == at + 1, |line| line.bg(paint.state_hover))
                .hover(|line| line.bg(paint.state_hover))
                .role(gpui::Role::ListBoxOption)
                .aria_label(SharedString::from(format!(
                    "{} \u{b7} {}",
                    offer.name, offer.choice
                )))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.take(at, window, cx);
                    }),
                )
                .child(
                    div()
                        .flex_none()
                        .w(gpui::relative(0.36))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(paint.on_surface_variant)
                        .child(cut(offer.name.clone())),
                )
                .child(dot(&offer.color, cx))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(cut(SharedString::from(offer.choice.clone()))),
                )
                .named(format!("offer {} {}", offer.field, offer.value))
        });
        let lines = lines.collect::<Vec<_>>();
        let list = column()
            .id("offers")
            .absolute()
            .top_full()
            .at_start()
            .mt(px(8.))
            .w(px(320.))
            .max_h(px(368.))
            .overflow_y_scroll()
            .occlude()
            .p(px(6.))
            .rounded(px(10.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.raised())
            .shadow_lg()
            .text_size(px(13.))
            .text_color(paint.on_surface)
            .role(gpui::Role::ListBox)
            .child(
                div()
                    .px(px(10.))
                    .py(px(5.))
                    .text_size(px(12.))
                    .text_color(paint.on_surface_variant)
                    .child(label("addFilter", cx)),
            )
            .children(lines);
        Some(deferred(list).with_priority(1).into_any_element())
    }
}
/// What of the project a text could mean.
fn find(work: &Work, term: &str, cx: &App) -> Vec<Offered> {
    let mut found = vec![];
    if term.is_empty() {
        return found;
    }
    let (prefix, wanted) = split(term).unwrap_or(("", term));
    let has_colon = split(term).is_some();
    for (field, name) in work.model.filterable() {
        let key = name.to_lowercase();
        if !prefix.is_empty() && !key.starts_with(prefix) && !field.starts_with(prefix) {
            continue;
        }
        let is_named = !has_colon && key.starts_with(wanted);
        for option in offered(work, &field, cx).unwrap_or_default() {
            let fits = is_named
                || option.name.to_lowercase().contains(wanted)
                || (wanted.starts_with('@') && option.id.starts_with(wanted));
            let is_there = work.view.filters.iter().any(|filter| {
                filter.field == field && filter.op == "is" && filter.value == option.id
            });
            if !fits || is_there {
                continue;
            }
            found.push(Offered {
                field: field.clone(),
                name: name.clone(),
                value: option.id,
                choice: option.name,
                color: option.color,
            });
            if found.len() == MOST {
                return found;
            }
        }
    }
    found
}
impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = icon_button("close-search", "close", cx.text("ui.close"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .named("close-search");
        let field = small_input(&self.line, cx)
            .h(px(32.))
            .aria_label(cx.text("projects.plan.search"))
            .prefix(symbol("search").size(px(16.)));
        row()
            .flex_none()
            .gap(px(3.))
            .capture_key_down(cx.listener(Self::key))
            .child(
                div()
                    .relative()
                    .w(px(240.))
                    .child(field)
                    .children(self.draw_offers(cx))
                    .named("work-search"),
            )
            .child(close)
    }
}
#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_field_stands_before_either_colon() {
        assert_eq!(split("priority: high"), Some(("priority", "high")));
        assert_eq!(
            split("\u{9636}\u{6bb5}\u{ff1a}x"),
            Some(("\u{9636}\u{6bb5}", "x"))
        );
        assert_eq!(split("plain words"), None);
    }
}
