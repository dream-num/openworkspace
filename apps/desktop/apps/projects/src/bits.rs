//! Small parts several sections draw alike.

use gpui::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px,
};
use gpui_component::{Icon, Sizable, button::ButtonVariants};
use ows_api::projects::project_get::Project;
use ows_ui::{
    MEDIUM, Named, Paints, Route, When, Words, open,
    parts::{
        Pressed, Worded, avatar, chip, column, empty, glyph, icon_button, row, sized, small_button,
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
/// Nothing is here. The first sentence says so, and what follows it says what comes here, below and quieter.
pub fn nothing(icon: &str, words: SharedString, cx: &App) -> Div {
    let whole = words.trim();
    let ends = ["\u{3002}", ". "];
    let cut = ends.iter().find_map(|end| whole.split_once(end));
    let (title, lead) = match cut {
        Some((title, lead)) if !lead.trim().is_empty() => (title, Some(lead.trim().to_owned())),
        _ => (whole.trim_end_matches(['.', '\u{3002}']), None),
    };
    empty(icon, title.to_owned(), lead.map(SharedString::from), cx)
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
    let paint = cx.paint();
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
                .w(px(24.))
                .justify_center()
                .text_color(paint.on_surface_variant)
                .child(start),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(ows_ui::cut::cut(title.into())))
                .children(under),
        )
        .children(end.map(|end| row().flex_none().gap(px(6.)).child(end)));
    let line = match to {
        Some(to) => line
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .on_click(move |_, window: &mut Window, cx: &mut App| open(to.clone(), window, cx)),
        None => line,
    };
    line.named(name).into_any_element()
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
