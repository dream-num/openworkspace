//! What stands on a page of the desk: its name, its words, its table or its first slide, and the buttons at its foot.

use super::{
    layouts::How,
    paper::{Colors, amount, cell, columns, ems, is_heading, is_point, lines_of, rows_of},
};
use crate::file::File;
use gpui::{
    Animation, AnimationExt, App, Div, Entity, Hsla, IntoElement, Role, SharedString, Stateful,
    Transformation, div, percentage, prelude::*, transparent_black,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    MEDIUM, Named, Paints,
    desk::{Write, mixed, says, u},
    look::over,
    parts::{column, symbol},
};
use std::time::Duration;
/// The name over a page, or the line it is written anew in.
pub fn heading(name: SharedString, naming: Option<Entity<Write>>, how: How, compact: bool) -> Div {
    if let Some(write) = naming {
        return div().flex_none().m(u(8.)).child(write);
    }
    let (top, side, foot) = match (compact, how.first) {
        (true, _) => (11., 12., 8.),
        (false, true) => (18., 18., 12.),
        (false, false) => (13., 14., 11.),
    };
    let words = if how.read.is_some() {
        says(name, 2, 20., 28.)
    } else {
        says(name, 2, 14., 20.).font_weight(MEDIUM)
    };
    div()
        .flex_none()
        .min_w_0()
        .pt(u(top))
        .px(u(side))
        .pb(u(foot))
        .child(words)
}
pub fn says_when(at: String, colors: Colors) -> Div {
    says(at, 1, 13., 18.).text_color(colors.soft)
}

/// A file is being made.
pub fn turning() -> impl IntoElement {
    let turn = Animation::new(Duration::from_millis(900)).repeat();
    symbol("progress_activity")
        .size(u(20.))
        .with_animation("making", turn, |icon, way| {
            icon.transform(Transformation::rotate(percentage(way)))
        })
}

/// Something to do with a page. It comes up with the pointer over the page, and with the keyboard on it.
pub fn tool(
    name: String,
    icon: &'static str,
    says: SharedString,
    read: SharedString,
    colors: Colors,
    group: &SharedString,
    cx: &App,
) -> Stateful<Div> {
    let own = SharedString::from(name.clone());
    let over = over(colors.ink, 0.09, colors.paper);
    let ring = cx.paint().focus_ring;
    div()
        .id(own.clone())
        .role(Role::Button)
        .aria_label(read)
        .group(own.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(u(32.))
        .h(u(44.))
        .text_color(colors.soft)
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(says.clone()).build(window, cx))
        .group_hover(group.clone(), |tool| tool.opacity(1.))
        .focus_visible(|tool| tool.opacity(1.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(u(30.))
                .rounded_full()
                .border_1()
                .border_color(transparent_black())
                .group_hover(own, move |round| round.bg(over))
                .focus_visible(move |round| round.border_color(ring))
                .child(symbol(icon).size(u(18.))),
        )
        .named(name)
}

/// The words of a text, its headings strong and its points with a dot.
pub fn prose(file: &File, colors: Colors, how: How) -> Div {
    let lines = lines_of(file).into_iter().take(14).enumerate();
    column()
        .flex_none()
        .px(u(if how.first { 18. } else { 14. }))
        .gap(u(if how.wall { 4. } else { 3. }))
        .text_size(u(13.))
        .line_height(u(18.))
        .text_color(colors.soft)
        .children(lines.map(|(at, line)| {
            let place = div().relative().min_w_0();
            if is_heading(&line) {
                return place
                    .when(at > 0, |line| line.mt(u(7.)))
                    .text_color(colors.ink)
                    .font_weight(MEDIUM)
                    .child(line);
            }
            let point = is_point(&line);
            let dot = point.then(|| {
                let dot = div().absolute().left(u(1.)).top(u(7.)).size(u(5.));
                dot.rounded_full().bg(colors.tone)
            });
            let place = place.when(point, |line| line.pl(u(12.)));
            place.children(dot).child(line)
        }))
}

/// The cells of a table, as wide as what is in them, and the numbers at the end of theirs.
pub fn table(file: &File, most: usize, colors: Colors, how: How) -> Div {
    let rows: Vec<_> = rows_of(file).into_iter().take(12).collect();
    let count = columns(&rows).min(most);
    let left = |at: usize| match (at, how.first) {
        (0, true) => 18.,
        (0, false) => 14.,
        _ => 7.,
    };
    let empty = String::new();
    let of = |row: &Vec<String>, at: usize| cell(row.get(at).unwrap_or(&empty));
    let widths: Vec<f32> = (0..count)
        .map(|at| {
            let long = rows.iter().map(|row| ems(&of(row, at))).fold(0., f32::max);
            long * 13. + left(at) + 7.
        })
        .collect();
    column()
        .flex_none()
        .w_full()
        .text_size(u(13.))
        .line_height(u(18.))
        .text_color(colors.soft)
        .children(rows.iter().enumerate().map(|(line, row)| {
            let cells = widths.iter().enumerate().map(|(at, wide)| {
                let number = row.get(at).is_some_and(|cell| amount(cell).is_some());
                let place = div().min_w_0().overflow_hidden().whitespace_nowrap();
                let mut place = place.flex().when(number, |cell| cell.justify_end());
                let style = place.style();
                (style.flex_grow, style.flex_basis) =
                    (Some(*wide), Some(gpui::relative(0.).into()));
                place
                    .pl(u(left(at)))
                    .pr(u(7.))
                    .py(u(5.))
                    .border_b_1()
                    .border_r_1()
                    .border_color(colors.grid)
                    .child(of(row, at))
            });
            let cells: Vec<_> = cells.collect();
            div()
                .flex()
                .w_full()
                .children(cells)
                .when(line == 0, |row| {
                    row.text_color(colors.ink).font_weight(MEDIUM)
                })
        }))
}

/// The first slide, with its title and what is under it.
pub fn slide(lines: &[String], colors: Colors, how: How) -> impl IntoElement + use<> {
    let (side, x, y) = if how.wall {
        (16., 18., 16.)
    } else {
        (14., 14., 12.)
    };
    let (size, high) = if how.wall { (20., 28.) } else { (14., 20.) };
    let title = lines.first().cloned().unwrap_or_default();
    let under = lines.get(1).cloned();
    let ground: Hsla = mixed(colors.tone, 0.24, colors.paper);
    let mut place = column().flex_none().mx(u(side));
    place.style().aspect_ratio = Some(if how.bare { 1.6 } else { 16. / 9. });
    place
        .px(u(x))
        .py(u(y))
        .justify_end()
        .gap(u(3.))
        .rounded(u(8.))
        .bg(ground)
        .child(says(title, 2, size, high).font_weight(MEDIUM))
        .children(under.map(|under| says(under, 1, 13., 18.)))
}
