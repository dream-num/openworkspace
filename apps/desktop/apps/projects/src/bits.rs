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
        Pressed, Worded, avatar, bare, chip, column, empty, glyph, icon_button, row, sized,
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
                .min_w(px(24.))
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
    let paint = cx.paint();
    div()
        .id(id)
        .relative()
        .min_w_0()
        .rounded(px(4.))
        .text_color(paint.primary)
        .hover(|way| way.underline())
        .pressed(paint.focus_ring)
        .on_click(move |_, window, cx| open(to.clone(), window, cx))
        .child(words.into())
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
    let clock = cx.clock();
    let (time, second) = (clock.time(at), clock.at(at).second());
    let end = time.rfind(|one: char| one.is_ascii_digit());
    let (time, rest) = time.split_at(end.map_or(time.len(), |end| end + 1));
    let day = clock.dated(clock.at(at).date());
    format!("{day}{}{time}:{second:02}{rest}", joint(cx)).into()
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
        .on_click(move |_, _, cx| goal.update(cx, |goal, cx| goal.widen(!wide, cx)))
        .named("wide")
}
