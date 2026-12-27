//! What the lists of the agent's pages are put together from. The measures are the page's (`.ag-*` and `.cp-pending-*`
//! in `modules/copilot/client/copilot.css`).

use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement, SharedString, Stateful, Styled,
    Transformation, div, percentage, prelude::*, px,
};
use gpui_component::Icon;
use ows_ui::{
    Language, MEDIUM, Named, Paints, Words,
    parts::{Parts, column, heading, row, symbol},
    when::Clock,
};

/// A word under what it is about.
pub fn detail(words: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(cx.paint().on_surface_variant)
        .child(words.into())
}
/// The same after the name of what it says.
pub fn told(name: &str, words: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let name = format!("{name}:");
    let bold = gpui::HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let end = name.len();
    let line = gpui::StyledText::new(format!("{name} {words}")).with_highlights([(0..end, bold)]);
    div()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(paint.on_surface_variant)
        .child(line)
}

/// A date with its year, and the time, as the page writes them where a list is kept for long: `Dec 28, 2026, 9:00 AM`.
pub fn full_time(at: i64, clock: &Clock) -> String {
    let time = clock.at(at);
    let day = if clock.language == Language::English {
        time.strftime("%b %-d, %Y, ")
    } else {
        time.strftime("%Y\u{5e74}%-m\u{6708}%-d\u{65e5} ")
    };
    format!("{day}{}", clock.time_of(&time))
}
/// The same as it is read in another zone, for a time whose zone is said beside it. A zone that this computer does not
/// know is read as the person's own.
pub fn time_in(at: i64, zone: &str, clock: &Clock) -> String {
    let mut there = clock.clone();
    if let Ok(zone) = jiff::tz::TimeZone::get(zone) {
        there.zone = zone;
    }
    full_time(at, &there)
}

/// How a change stands, or what it warns of.
pub fn badge(words: impl Into<SharedString>, warns: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink) = match warns {
        true => (paint.error_container, paint.on_error_container),
        false => (paint.surface_container, paint.on_surface_variant),
    };
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(ground)
        .text_color(ink)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .child(words.into())
}

/// A part of a page: what it lists, how many there are, and what can be done with all of them.
pub fn section(title: impl Into<SharedString>, count: usize, actions: Parts, cx: &App) -> Div {
    let paint = cx.paint();
    let count = (count > 0).then(|| {
        row()
            .flex_none()
            .justify_center()
            .min_w(px(20.))
            .h(px(20.))
            .px(px(6.))
            .rounded(px(10.))
            .bg(paint.primary)
            .text_color(paint.on_primary)
            .text_size(px(12.))
            .font_weight(MEDIUM)
            .child(count.to_string())
    });
    let head = row()
        .flex_wrap()
        .gap(px(8.))
        .child(heading(title))
        .children(count)
        .children(actions);
    column()
        .w_full()
        .p(px(16.))
        .gap(px(12.))
        .bg(paint.card)
        .border_1()
        .border_color(paint.card_outline)
        .rounded(px(8.))
        .child(head)
}

/// A way to somewhere else, with the sign of where it leads.
pub fn link(
    id: impl Into<SharedString>,
    icon: Option<&str>,
    words: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let words = words.into();
    row()
        .id(id.into())
        .relative()
        .role(gpui::Role::Link)
        .aria_label(words.clone())
        .tab_index(0)
        .self_start()
        .gap(px(4.))
        .text_color(cx.paint().primary)
        .font_weight(MEDIUM)
        .cursor_pointer()
        .hover(|link| link.underline())
        .children(icon.map(|icon| symbol(icon).size(px(16.)).flex_none()))
        .child(words)
}

/// The line that unfolds what stands under it.
pub fn fold(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    open: bool,
    cx: &App,
) -> Stateful<Div> {
    let words = words.into();
    row()
        .id(id.into())
        .relative()
        .role(gpui::Role::Button)
        .aria_label(words.clone())
        .aria_expanded(open)
        .tab_index(0)
        .self_start()
        .gap(px(3.))
        .ml(px(-5.))
        .text_color(cx.paint().primary)
        .cursor_pointer()
        .child(triangle(open))
        .child(words)
}
/// The sign before what can be unfolded.
pub fn triangle(open: bool) -> Icon {
    let turned = if open { 0.25 } else { 0. };
    symbol("play_arrow-fill")
        .size(px(16.))
        .flex_none()
        .transform(Transformation::rotate(percentage(turned)))
}

/// What came of the last thing that was done here.
pub fn done(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    div()
        .id("done-here")
        .relative()
        .role(gpui::Role::Status)
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(paint.secondary_container)
        .text_color(paint.on_secondary_container)
        .text_size(px(13.))
        .line_height(px(20.))
        .child(words.into())
        .named("done-here")
        .into_any_element()
}
/// Why it was not done.
pub fn wrong(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .id("wrong-here")
        .relative()
        .role(gpui::Role::Alert)
        .text_color(cx.paint().error)
        .child(words.into())
        .named("wrong-here")
        .into_any_element()
}
/// That nothing is left to do.
pub fn clear(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    row()
        .relative()
        .w_full()
        .gap(px(10.))
        .p(px(16.))
        .rounded(px(12.))
        .bg(paint.surface_container_low)
        .text_color(paint.on_surface_variant)
        .child(symbol("check").size(px(18.)).flex_none())
        .child(div().flex_1().min_w_0().child(words.into()))
        .named("all-clear")
        .into_any_element()
}

/// A day of the calendar with its year: `Dec 25, 2026`.
pub fn dated(day: &str, cx: &App) -> String {
    let Ok(date) = day.parse::<jiff::civil::Date>() else {
        return day.to_owned();
    };
    let pattern = match cx.language() {
        Language::English => "%b %-d, %Y",
        Language::Chinese => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}",
    };
    date.strftime(pattern).to_string()
}

/// The point before a line of a list.
pub fn point(cx: &App) -> Div {
    div()
        .flex_none()
        .w(px(20.))
        .pl(px(4.))
        .pt(px(9.))
        .child(div().size(px(5.)).rounded_full().bg(cx.paint().on_surface))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_said_in_the_zone_beside_it() {
        let clock = Clock {
            zone: jiff::tz::TimeZone::get("Asia/Shanghai").unwrap(),
            language: Language::English,
            twelve_hours: true,
            first_day: jiff::civil::Weekday::Monday,
            fixed: None,
        };
        let nine: jiff::Timestamp = "2026-12-28T09:00:00Z".parse().unwrap();
        let nine = nine.as_millisecond();
        assert_eq!(full_time(nine, &clock), "Dec 28, 2026, 5:00 PM");
        assert_eq!(time_in(nine, "UTC", &clock), "Dec 28, 2026, 9:00 AM");
        assert_eq!(
            time_in(nine, "Nowhere/Known", &clock),
            "Dec 28, 2026, 5:00 PM"
        );
    }
}
