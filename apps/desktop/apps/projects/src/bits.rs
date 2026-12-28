//! Small parts several sections draw alike.

use gpui::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, Hsla, IntoElement, ParentElement,
    SharedString, Stateful, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Icon, Sizable,
    button::{Button, ButtonVariants},
};
use ows_api::projects::project_get::Project;
use ows_ui::{
    Language, MEDIUM, Named, Paints, Route, When, Words, open,
    parts::{
        Pressed, Worded, avatar, bare, chip, column, glyph, icon_button, quiet, row, sized,
        small_button,
    },
    people::person,
    who::{self, Card},
};
use serde_json::json;

use crate::{
    goal::Goal,
    sources::{self, Item},
};

/// A section of a project.
pub fn place(id: &str, section: &str) -> Route {
    Route::of(["projects", "p", id]).with("section", section)
}

/// The workspace's assistant with a new conversation that begins with these words, for a person to change and send.
pub fn assistant(words: impl Into<String>) -> Route {
    Route::of(["copilot"])
        .with("new", "1")
        .with("prompt", words)
}

/// The sign of a project, the page's folder. One of its own for each would say nothing, as nobody chose it.
pub fn project_sign(size: f32, cx: &App) -> Icon {
    sized("folder_special", size).text_color(cx.paint().primary)
}

/// The title of a part with what leads on from it.
pub fn head(title: impl Into<SharedString>, end: impl IntoElement) -> Div {
    // Where there is no room for both, what leads on goes below the title.
    row()
        .flex_wrap()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::BOLD)
                .child(ows_ui::cut::cut(title.into())),
        )
        .child(row().flex_none().gap(px(8.)).child(end))
}
/// The title of a section, with what may be done in all of it.
pub fn section_head(title: impl Into<SharedString>, tools: impl IntoElement) -> Div {
    row()
        .flex_wrap()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(17.))
                .line_height(px(25.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(row().flex_wrap().gap(px(6.)).child(tools))
}
/// The title of a part of a section, and how many there are of what stands in it.
pub fn counted(title: impl Into<SharedString>, count: Option<usize>, cx: &App) -> Div {
    let count = count.map(|count| quiet(count.to_string(), cx).text_size(px(13.)));
    row()
        .gap(px(8.))
        .text_size(px(15.))
        .line_height(px(22.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .children(count)
}
/// Something that can be done, as words in the palette's color with a sign before them.
pub fn tool(
    id: impl Into<ElementId>,
    icon: &str,
    words: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let button = bare(small_button(id), cx);
    let button = if icon.is_empty() {
        button
    } else {
        button.icon(glyph(icon).size(px(16.)))
    };
    button.worded(words)
}
/// Reads the project again, as the page's button does at the end of a section's title.
pub fn again(goal: &Entity<Goal>, cx: &App) -> AnyElement {
    let goal = goal.clone();
    icon_button("read-again", "refresh", cx.text("projects.panel.refresh"))
        .text_color(cx.paint().primary)
        .on_click(move |_, _, cx| goal.update(cx, |goal, cx| goal.read(cx)))
        .named("read-again")
        .into_any_element()
}
/// The track of a few ways to see a section, each a `pill`.
pub fn pills(cx: &App) -> Div {
    row()
        .p(px(4.))
        .gap(px(2.))
        .rounded_full()
        .bg(cx.paint().surface_container_low)
}
pub fn pill(id: impl Into<ElementId>, on: bool, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(id)
        .relative()
        .flex_none()
        .justify_center()
        .h(px(34.))
        .px(px(12.))
        .gap(px(6.))
        .rounded_full()
        .font_weight(MEDIUM)
        .whitespace_nowrap()
        .aria_selected(on)
        // Its name: who calls this gives it.
        .pressed(paint.focus_ring)
        .text_color(if on {
            paint.primary
        } else {
            paint.on_surface_variant
        })
        .when(on, |pill| pill.bg(paint.surface).shadow_sm())
        .when(!on, |pill| pill.hover(|pill| pill.bg(paint.state_hover)))
}
/// Leads to another section of the project.
pub fn leads(id: &str, section: &'static str, label: &str, cx: &App) -> impl IntoElement + use<> {
    let to = place(id, section);
    small_button(SharedString::from(format!("to {section} {label}")))
        .ghost()
        .text_color(cx.paint().primary)
        .worded(cx.text(label))
        .child(glyph("chevron_right"))
        // Its arrow ends where the card's content does.
        .mr(px(-10.))
        .on_click(move |_, window, cx| open(to.clone(), window, cx))
        .named(format!("to {section}"))
}
/// The way from an event to what it is connected with. One that only its calendar brings along has no such place.
pub fn event_ties(goal: &Project, event: &Item, cx: &App) -> Option<AnyElement> {
    let bound = goal.bindings.iter().any(|binding| {
        binding.resource.r#type == sources::EVENT && binding.resource.id == event.id
    });
    if !bound {
        return None;
    }
    let focus = json!([sources::EVENT, event.id]).to_string();
    let to = place(&goal.id, "graph").with("focus", focus);
    let button = icon_button(
        SharedString::from(format!("ties {}", event.id)),
        "radar",
        cx.text("projects.plan.relations"),
    );
    Some(
        button
            .xsmall()
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                open(to.clone(), window, cx);
            })
            .named(format!("ties {}", event.title))
            .into_any_element(),
    )
}
/// Somebody who is named, as the page's chip: their card opens under the pointer, and stays for a press. Whoever has no
/// account is a name alone.
pub fn whose(
    at: impl Into<ElementId>,
    (id, name): (&str, &str),
    picture: Option<String>,
    size: f32,
    cx: &App,
) -> AnyElement {
    let shown = if id.is_empty() {
        row()
            .min_w_0()
            .gap(px(6.))
            .text_size(px(13.))
            .font_weight(MEDIUM)
            .child(avatar(name.to_owned(), picture, size))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(name.to_owned())),
            )
            .into_any_element()
    } else {
        let card = Card::person(id, name).picture(picture);
        who::chip(at, card, size, cx).into_any_element()
    };
    div()
        .relative()
        .flex()
        .min_w_0()
        .max_w_full()
        .child(shown)
        .named(format!("who {name}"))
        .into_any_element()
}
/// Their face alone, which does the same.
pub fn face_of(
    at: impl Into<ElementId>,
    (id, name): (&str, &str),
    picture: Option<String>,
    size: f32,
    cx: &App,
) -> AnyElement {
    let face = person(id, name.to_owned(), picture.clone(), size, cx).plain();
    if id.is_empty() {
        return face.into_any_element();
    }
    let card = Card::person(id, name).picture(picture);
    div()
        .relative()
        .flex_none()
        .child(who::known(at, card, face))
        .named(format!("who {name}"))
        .into_any_element()
}
/// A sentence with somebody in it, who stands there as that chip. `more` is what else it says.
pub fn told(who: impl IntoElement, id: &str, more: &[(&'static str, &str)], cx: &App) -> Div {
    let more = more.iter().map(|(name, value)| (*name, (*value).into()));
    who::told(id, "name", who, more.collect(), cx)
}

/// One line of a list: an icon or a face, what it is with something under it, and what stands at its end. With a
/// route it opens that.
pub fn line(
    name: String,
    start: impl IntoElement,
    title: impl Into<SharedString>,
    under: Option<AnyElement>,
    end: Option<AnyElement>,
    to: Option<Route>,
    cx: &App,
) -> AnyElement {
    let (paint, title) = (cx.paint(), title.into());
    let line = row()
        .id(SharedString::from(name.clone()))
        .relative()
        .min_h(px(44.))
        .gap(px(12.))
        // The line's ground reaches over the card's padding, so that its words begin where the title does.
        .mx(px(-8.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(6.))
        .child(
            row()
                .flex_none()
                .min_w(px(24.))
                .justify_center()
                .text_color(paint.on_surface_variant)
                .child(start),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(ows_ui::cut::cut(title.clone())))
                .children(under),
        )
        .children(end.map(|end| row().flex_none().gap(px(6.)).child(end)));
    let line = match to {
        Some(to) => line
            .role(gpui::Role::Link)
            .aria_label(title)
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .on_click(move |_, window: &mut Window, cx: &mut App| open(to.clone(), window, cx)),
        None => line,
    };
    line.named(name).into_any_element()
}
/// A card at the right of the overview: quieter than what stands at the left of it.
pub fn soft_card(cx: &App) -> Div {
    column()
        .relative()
        .min_w_0()
        .px(px(20.))
        .py(px(18.))
        .gap(px(10.))
        .rounded(px(12.))
        .bg(cx.paint().surface_tonal)
}
/// A part of the page that is shut until somebody wants it: the button with its name, for the page's `<details>`.
pub fn fold(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    open: bool,
    cx: &App,
) -> Button {
    let icon = if open {
        "keyboard_arrow_down"
    } else {
        "chevron_right"
    };
    bare(small_button(id), cx)
        // Its sign begins where the lines above do.
        .ml(px(-10.))
        .icon(glyph(icon).size(px(18.)))
        .worded(label)
}
/// A name that leads somewhere, as a link in a text does.
pub fn way(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    to: Route,
    cx: &App,
) -> Stateful<Div> {
    let (paint, words) = (cx.paint(), words.into());
    div()
        .id(id)
        .role(gpui::Role::Link)
        .aria_label(words.clone())
        .relative()
        .min_w_0()
        .rounded(px(4.))
        .text_color(paint.primary)
        .hover(|way| way.underline())
        .pressed(paint.focus_ring)
        .on_click(move |_, window, cx| open(to.clone(), window, cx))
        .child(words)
}
/// A plain day such as `2027-01-04` as its reader writes dates. The year is left out while it is this one.
pub fn plain_day(day: &str, cx: &App) -> String {
    let known = day.parse::<jiff::civil::Date>();
    known.map_or_else(|_| day.to_owned(), |day| cx.clock().date_of(day))
}
/// A day with its year and the time, as the page writes when something is due.
pub fn on_day(at: i64, cx: &App) -> SharedString {
    let clock = cx.clock();
    let joint = joint(cx);
    format!(
        "{}{joint}{}",
        clock.dated(clock.at(at).date()),
        clock.time(at)
    )
    .into()
}
/// The same to the second, for what was published.
pub fn exactly(at: i64, cx: &App) -> SharedString {
    cx.clock().exact(at).into()
}
fn joint(cx: &App) -> &'static str {
    if cx.clock().language == Language::English {
        ", "
    } else {
        " "
    }
}
/// The time of something that happened today, and the day of anything else.
pub fn when(at: i64, cx: &App) -> SharedString {
    let clock = cx.clock();
    if clock.at(at).date() == clock.now().date() {
        clock.time(at).into()
    } else {
        clock.date(at).into()
    }
}

/// How a linked project or flow stands.
pub fn state_badge(status: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink) = match status {
        "enabled" | "active" => (paint.success_container, paint.on_success_container),
        _ => (paint.surface_container, paint.on_surface_variant),
    };
    let words = cx.text(&format!("projects.panel.status.{status}"));
    badge(words, ground, ink)
}
/// Words in the small type, in a color that says how it stands.
pub fn small(text: impl Into<SharedString>, urgent: bool, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .truncate()
        .text_color(if urgent {
            paint.error
        } else {
            paint.on_surface_variant
        })
        .child(ows_ui::cut::cut(text.into()))
}
/// The same as the page's records have it: a round word in the colors that say what it is.
pub fn badge(text: impl Into<SharedString>, ground: Hsla, ink: Hsla) -> Div {
    chip(text, ground, ink)
        .h(px(22.))
        .px(px(10.))
        .rounded_full()
}
pub fn plain_chip(text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    chip(text, paint.surface_container_high, paint.on_surface_variant)
}
/// How a request stands, in the color that says it at a glance.
pub fn request_chip(status: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink) = match status {
        "approved" => (paint.success_container, paint.on_success_container),
        "declined" => (paint.error_container, paint.on_error_container),
        "returned" => (paint.warning_container, paint.on_warning_container),
        "pending" => (paint.primary_container, paint.on_primary_container),
        _ => (paint.surface_container_high, paint.on_surface_variant),
    };
    chip(
        cx.text(&format!("projects.approval.state.{status}")),
        ground,
        ink,
    )
}

/// Gives the schedule or the graph the whole window, and takes it back.
pub fn wide_button(
    goal: &Entity<Goal>,
    expand: &str,
    collapse: &str,
    cx: &App,
) -> impl IntoElement + use<> {
    let (goal, wide) = (goal.clone(), goal.read(cx).wide);
    let (icon, label) = if wide {
        ("fullscreen_exit", collapse)
    } else {
        ("fullscreen", expand)
    };
    icon_button("wide", icon, cx.text(label))
        .text_color(cx.paint().primary)
        .on_click(move |_, _, cx| goal.update(cx, |goal, cx| goal.widen(!wide, cx)))
        .named("wide")
}

/// An id of its own for what is made here, as the page gives one: `crypto.randomUUID()`.
pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system gives random bytes");
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let ends = [8, 12, 16, 20, 32];
    let starts = [0, 8, 12, 16, 20];
    let parts = starts
        .iter()
        .zip(ends)
        .map(|(start, end)| &hex[*start..end]);
    parts.collect::<Vec<_>>().join("-")
}
/// `Dec 23` whatever its year is, as the page says the days of a schedule.
pub fn short_day(at: i64, cx: &App) -> String {
    let day = cx.clock().at(at).date();
    let form = match cx.language() {
        ows_ui::Language::English => "%b %-d",
        ows_ui::Language::Chinese => "%-m\u{6708}%-d\u{65e5}",
    };
    day.strftime(form).to_string()
}
/// The same with its time: `Dec 23, 9:46 PM`.
pub fn short_time(at: i64, cx: &App) -> SharedString {
    format!("{}{}{}", short_day(at, cx), joint(cx), cx.clock().time(at)).into()
}
/// The same with how far the clock here is from Greenwich, where a time is said to somebody who may be elsewhere.
pub fn zoned_time(at: i64, cx: &App) -> SharedString {
    let clock = cx.clock();
    let seconds = clock.at(at).offset().seconds();
    let (hours, minutes) = (seconds.abs() / 3600, seconds.abs() / 60 % 60);
    let sign = if seconds < 0 { '-' } else { '+' };
    let zone = match (hours, minutes) {
        (0, 0) => "GMT".to_owned(),
        (_, 0) => format!("GMT{sign}{hours}"),
        _ => format!("GMT{sign}{hours}:{minutes:02}"),
    };
    let (day, time) = (short_day(at, cx), clock.time(at));
    match clock.language {
        Language::English => format!("{day}, {time} {zone}"),
        Language::Chinese => format!("{day} {zone} {time}"),
    }
    .into()
}
/// The days of a cycle, with their year: `Jan 4 \u{2013} 17, 2027`, as the page's `formatRange` writes them.
pub fn span_of(
    first: jiff::civil::Date,
    last: jiff::civil::Date,
    language: ows_ui::Language,
) -> String {
    let said = |form: &str, day: jiff::civil::Date| day.strftime(form).to_string();
    let (from, to) = match language {
        ows_ui::Language::Chinese => (said("%Y/%-m/%-d", first), said("%Y/%-m/%-d", last)),
        ows_ui::Language::English if first == last => {
            return said("%b %-d, %Y", first);
        }
        ows_ui::Language::English if first.year() != last.year() => {
            (said("%b %-d, %Y", first), said("%b %-d, %Y", last))
        }
        ows_ui::Language::English if first.month() != last.month() => {
            (said("%b %-d", first), said("%b %-d, %Y", last))
        }
        ows_ui::Language::English => (said("%b %-d", first), said("%-d, %Y", last)),
    };
    match first == last {
        true => from,
        false => format!("{from} \u{2013} {to}"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ows_ui::Language::{Chinese, English};

    #[test]
    fn a_cycle_is_said_with_its_year() {
        let said = |first: &str, last: &str, language| {
            span_of(first.parse().unwrap(), last.parse().unwrap(), language)
        };
        for (first, last, words) in [
            ("2027-01-04", "2027-01-17", "Jan 4 \u{2013} 17, 2027"),
            ("2027-01-25", "2027-02-07", "Jan 25 \u{2013} Feb 7, 2027"),
            (
                "2026-12-28",
                "2027-01-03",
                "Dec 28, 2026 \u{2013} Jan 3, 2027",
            ),
            ("2027-01-04", "2027-01-04", "Jan 4, 2027"),
        ] {
            assert_eq!(said(first, last, English), words);
        }
        assert_eq!(
            said("2027-01-04", "2027-01-17", Chinese),
            "2027/1/4 \u{2013} 2027/1/17"
        );
    }
    #[test]
    fn a_new_id_is_a_random_uuid() {
        let id = new_id();
        assert_eq!(id.len(), 36);
        assert_eq!(id.as_bytes()[14], b'4');
        assert!(b"89ab".contains(&id.as_bytes()[19]));
        assert_ne!(id, new_id());
    }
}
