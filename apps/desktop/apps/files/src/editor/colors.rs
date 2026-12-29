//! The colors of an editor: the page's own grid of them, none, and one that is typed.

use super::pieces::{bare, popup};
use gpui::{
    App, AppContext, BoxShadow, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_ui::{
    Named, Paints, Sides,
    parts::{column, row},
    sides,
    tip::Tip,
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
        // The color that is there stands in the field until another is typed, as the square beside it shows.
        let is = value.as_deref().and_then(color);
        let is = is.unwrap_or_else(|| "#000000".into());
        let typed = cx.new(|cx| InputState::new(window, cx).placeholder(is));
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
        let key = sides::arrow(&event.keystroke.key);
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
        let ring = BoxShadow::new(px(0.), px(0.), paint.on_surface.opacity(0.25));
        let ring = vec![ring.spread_radius(px(2.))];
        let rows = self.rows.iter().enumerate().map(|(at_row, colors)| {
            let cells = colors.iter().enumerate().map(|(at_column, name)| {
                let (name, taken, tip) = (name.clone(), name.clone(), name.clone());
                let is_value = self
                    .value
                    .as_ref()
                    .is_some_and(|value| value.eq_ignore_ascii_case(&name));
                let chosen = self.at == Some((at_row, at_column));
                let ringed = ring.clone();
                div()
                    .id(("color", at_row * 100 + at_column))
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .relative()
                    .size(px(18.))
                    .rounded(px(4.))
                    .when_some(drawn(&name), |cell, color| cell.bg(color))
                    // White would not be seen on the ground of the list.
                    .when(name.eq_ignore_ascii_case("#ffffff"), |cell| {
                        cell.border_1().border_color(paint.outline_variant)
                    })
                    .when(is_value || chosen, |cell| cell.shadow(ring.clone()))
                    .hover(move |cell| cell.shadow(ringed))
                    .tip(tip)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Took::Color(taken.clone()));
                    }))
                    .named(format!("color {name}"))
            });
            row().gap(px(3.)).children(cells)
        });
        // The color that is typed, and until then the one at the selection. The page's field begins with black.
        let typed = color(&self.typed.read(cx).value());
        let shown = typed.as_deref().or(self.value.as_deref()).and_then(drawn);
        let shown = shown.or_else(|| drawn("#000000"));
        let reset = self.reset.clone().map(|reset| {
            row()
                .id("reset")
                .role(Role::Button)
                .aria_label(reset.clone())
                .relative()
                .h(px(30.))
                .mb(px(6.))
                .px(px(8.))
                .rounded(px(4.))
                .hover(|line| line.bg(paint.state_hover))
                .says(reset)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Took::Reset)))
                .named("color-reset")
        });
        let custom = div()
            .flex_none()
            .text_size(px(11.))
            .font_weight(FontWeight::BOLD)
            .text_color(paint.on_surface_variant)
            .says(SharedString::from(self.custom.to_uppercase()));
        let field = bare(&self.typed, 13., 20.).aria_label(self.custom.clone());
        let custom = row()
            .h(px(31.))
            .mt(px(6.))
            .px(px(8.))
            .gap(px(8.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(custom)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(field)
                    .named("color-typed"),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(24.))
                    .h(px(12.))
                    .border_1()
                    .border_color(paint.line())
                    .when_some(shown, |place, color| place.bg(color)),
            );
        popup(cx)
            .id("editor-colors")
            .key_context("Popover")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .p(px(8.))
            .children(reset)
            .child(column().gap(px(3.)).children(rows))
            .child(custom)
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
