//! The colors of an editor: the page's own grid of them, none, and one that is typed.

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Rgba, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    button::ButtonVariants,
    input::{InputEvent, InputState},
    tooltip::Tooltip,
};
use ows_ui::{
    Named, Paints,
    parts::{column, glyph, lifted, row, small_button, small_input},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Took {
    Color(String),
    Reset,
    Nothing,
}

pub struct Colors {
    rows: Vec<Vec<String>>,
    reset: Option<SharedString>,
    custom: SharedString,
    /// The color at the selection, as the page writes it.
    value: Option<SharedString>,
    at: Option<(usize, usize)>,
    typed: Entity<InputState>,
    focus: FocusHandle,
    _typing: Subscription,
}
impl EventEmitter<Took> for Colors {}
impl Focusable for Colors {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Colors {
    pub fn new(
        rows: Vec<Vec<String>>,
        reset: Option<SharedString>,
        custom: SharedString,
        value: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let typed = cx.new(|cx| InputState::new(window, cx).placeholder("#1A73E8"));
        let _typing = cx.subscribe_in(&typed, window, |_, typed, event, _, cx| {
            if let InputEvent::PressEnter { .. } = event
                && let Some(color) = color(&typed.read(cx).value())
            {
                cx.emit(Took::Color(color));
            }
        });
        let at = value.as_ref().and_then(|value| place(&rows, value));
        Self {
            rows,
            reset,
            custom,
            value,
            at,
            typed,
            focus: cx.focus_handle(),
            _typing,
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            cx.stop_propagation();
            return cx.emit(Took::Nothing);
        }
        // The rest is the field's, while it is typed in.
        if !self.focus.is_focused(window) || self.rows.is_empty() {
            return;
        }
        let (row, column) = self.at.unwrap_or((0, 0));
        let last = self.rows.len() - 1;
        let next = match key {
            _ if self.at.is_none() && matches!(key, "up" | "down" | "left" | "right") => (0, 0),
            "up" => (row.saturating_sub(1), column),
            "down" => ((row + 1).min(last), column),
            "left" => (row, column.saturating_sub(1)),
            "right" => (row, column + 1),
            "enter" | "space" => {
                if let Some(color) = self.rows.get(row).and_then(|row| row.get(column)) {
                    cx.emit(Took::Color(color.clone()));
                }
                return cx.stop_propagation();
            }
            _ => return,
        };
        self.at = Some((
            next.0,
            next.1.min(self.rows[next.0].len().saturating_sub(1)),
        ));
        cx.stop_propagation();
        cx.notify();
    }
}

fn place(rows: &[Vec<String>], value: &str) -> Option<(usize, usize)> {
    rows.iter().enumerate().find_map(|(at, row)| {
        let column = row.iter().position(|one| one.eq_ignore_ascii_case(value))?;
        Some((at, column))
    })
}
/// What was typed as a color, with or without its sign, in six letters or the three that stand for them.
fn color(typed: &str) -> Option<String> {
    let hex = typed.trim().trim_start_matches('#').to_lowercase();
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        6 => Some(format!("#{hex}")),
        3 => Some(
            hex.chars()
                .fold("#".into(), |hex, one| format!("{hex}{one}{one}")),
        ),
        _ => None,
    }
}
/// A color of the document's, as it is drawn. The document may name one that only a style sheet knows.
pub fn drawn(value: &str) -> Option<Rgba> {
    Rgba::try_from(value).ok()
}

impl Render for Colors {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let rows = self.rows.iter().enumerate().map(|(at_row, colors)| {
            let cells = colors.iter().enumerate().map(|(at_column, name)| {
                let (name, taken, tip) = (name.clone(), name.clone(), name.clone());
                let is_value = self
                    .value
                    .as_ref()
                    .is_some_and(|value| value.eq_ignore_ascii_case(&name));
                let chosen = self.at == Some((at_row, at_column));
                let ring = if is_value || chosen {
                    paint.primary
                } else {
                    gpui::transparent_black()
                };
                div()
                    .id(("color", at_row * 100 + at_column))
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .relative()
                    .p(px(2.))
                    .rounded_full()
                    .border_1()
                    .border_color(ring)
                    .hover(|cell| cell.border_color(paint.outline))
                    .child(
                        div()
                            .size(px(16.))
                            .rounded_full()
                            .border_1()
                            .border_color(paint.outline_variant.opacity(0.6))
                            .when_some(drawn(&name), |cell, color| cell.bg(color)),
                    )
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Took::Color(taken.clone()));
                    }))
                    .named(format!("color {name}"))
            });
            row()
                .gap(px(1.))
                .children(cells)
                .mb(px(if at_row == 1 { 4. } else { 0. }))
        });
        let ready = color(&self.typed.read(cx).value());
        column()
            .id("editor-colors")
            .key_context("Popover")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .occlude()
            .p(px(10.))
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.card_outline)
            .bg(paint.raised())
            .shadow(lifted())
            .children(self.reset.clone().map(|reset| {
                small_button("reset")
                    .ghost()
                    .icon(glyph("format_color_reset"))
                    .label(reset)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Took::Reset)))
                    .named("color-reset")
            }))
            .child(column().children(rows))
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(20.))
                            .flex_none()
                            .rounded_full()
                            .border_1()
                            .border_color(paint.outline_variant)
                            .when_some(ready.as_deref().and_then(drawn), |cell, color| {
                                cell.bg(color)
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(small_input(&self.typed, cx).aria_label(self.custom.clone()))
                            .relative()
                            .named("color-typed"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_color_is_one_or_none() {
        assert_eq!(color("#1A73E8").as_deref(), Some("#1a73e8"));
        assert_eq!(color(" 0af ").as_deref(), Some("#00aaff"));
        for typed in ["", "#", "12345", "red", "#1234567"] {
            assert_eq!(color(typed), None, "{typed}");
        }
    }

    #[test]
    fn the_color_at_the_selection_is_found_in_either_case() {
        let rows = vec![
            vec!["#000000".into()],
            vec!["#ff0000".into(), "#FF9900".into()],
        ];
        assert_eq!(place(&rows, "#ff9900"), Some((1, 1)));
        assert_eq!(place(&rows, "#123456"), None);
    }
}
