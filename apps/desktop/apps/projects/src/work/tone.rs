//! The colors, signs and small marks that stages, fields and options have, by the names that are kept of them.

use gpui::{App, Div, Hsla, SharedString, div, prelude::*, px};
use ows_ui::{
    Paints,
    cut::cut,
    look::over,
    parts::{row, symbol},
};

/// The color a tone stands for (`project-work.css`, `data-tone`).
pub fn tone(color: &str, cx: &App) -> Hsla {
    let paint = cx.paint();
    match color {
        "blue" => paint.primary,
        "teal" => over(paint.success, 0.64, paint.primary),
        "green" => paint.success,
        "yellow" => paint.rich_text_yellow,
        "orange" => paint.warning,
        "red" => paint.error,
        "pink" => over(paint.error, 0.55, paint.tertiary),
        "purple" => paint.tertiary,
        _ => paint.outline,
    }
}
/// The dot before a stage or an option.
pub fn dot(color: &str, cx: &App) -> Div {
    dot_of(color, 8., cx)
}
pub fn dot_of(color: &str, size: f32, cx: &App) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .bg(tone(color, cx))
}
/// A stage or an option as a cell shows it.
pub fn tag(color: &str, name: impl Into<SharedString>, cx: &App) -> Div {
    bare_tag(color, cx)
        .child(dot(color, cx))
        .child(div().min_w_0().truncate().child(cut(name.into())))
}
/// The same without its dot, for a word of its own.
pub fn bare_tag(color: &str, cx: &App) -> Div {
    let (tone, paint) = (tone(color, cx), cx.paint());
    row()
        .min_w_0()
        .max_w_full()
        .gap(px(6.))
        .px(px(8.))
        .py(px(3.))
        .rounded(px(7.))
        .bg(over(tone, 0.11, paint.surface))
        .text_color(over(tone, 0.48, paint.on_surface))
        .text_size(px(12.))
        .line_height(px(17.))
        .font_weight(ows_ui::MEDIUM)
}
/// How many stand in a group, on the ground of the table.
pub fn count(words: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(6.))
        .bg(paint.surface)
        .text_size(px(12.))
        .line_height(px(17.))
        .font_weight(gpui::FontWeight::NORMAL)
        .text_color(paint.on_surface_variant)
        .child(words.into())
}
/// What stands before the name of a field, by its kind or, for one that every task has, by its own name.
pub fn icon_of(kind: &str) -> &'static str {
    match kind {
        "owner" | "people" => "group",
        "person" => "contacts",
        "author" => "alternate_email",
        "due" | "date" | "range" => "calendar_month",
        "cycle" => "repeat",
        "createdAt" | "updated" | "completedAt" => "schedule",
        "stage" | "state" => "check_circle",
        "single" => "arrow_drop_down_circle",
        "multiple" => "checklist",
        "checkbox" => "check_box",
        "text" => "text_fields",
        "longText" => "wrap_text",
        "priority" | "milestone" => "flag",
        "blocked" => "block",
        "parentTask" | "children" => "toc",
        "file" => "attach_file",
        "url" => "link",
        "relation" => "call_split",
        "lookup" => "search",
        "id" | "number" => "123",
        "currency" => "attach_money",
        "percent" => "percent",
        "formula" => "functions",
        "rollup" => "insert_chart",
        _ => "label",
    }
}
/// The sign of how work is laid out.
pub fn layout_icon(layout: &str) -> &'static str {
    match layout {
        "board" => "view_column",
        "gantt" => "insert_chart",
        "calendar" => "calendar_month",
        _ => "table",
    }
}
pub fn layout_name(layout: &str, cx: &App) -> SharedString {
    use ows_ui::Words;
    cx.text(match layout {
        "board" => "projects.work.board",
        "gantt" => "projects.panel.gantt",
        "calendar" => "projects.panel.kind.calendar",
        _ => "projects.plan.list",
    })
}
/// How much of something is done, as the page's `progress`.
pub fn bar(share: f32, color: Hsla, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .h(px(6.))
        .rounded(px(8.))
        .overflow_hidden()
        .bg(paint.outline_variant)
        .child(
            div()
                .h_full()
                .w(gpui::relative(share.clamp(0., 1.)))
                .bg(color),
        )
}
pub fn sign(name: &str, size: f32, ink: Hsla) -> gpui::Stateful<Div> {
    div()
        .id(SharedString::from(format!("sign {name}")))
        .flex_none()
        .size(px(size))
        .child(symbol(name).size(px(size)).text_color(ink))
}
/// The arrow of what can be closed.
pub fn chevron(is_open: bool) -> impl IntoElement {
    let sign = if is_open {
        "keyboard_arrow_down"
    } else {
        "chevron_right"
    };
    symbol(sign).size(px(16.)).flex_none()
}
