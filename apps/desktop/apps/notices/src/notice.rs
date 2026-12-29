//! One attention item as it stands in the list, and the parts of it the card and the details show too.

use crate::{
    suggestion,
    words::{text, title, told_by, waits},
};
use gpui::{AnyElement, App, Div, FontWeight, Role, SharedString, div, prelude::*, px};
use ows_api::notifications::attention_list::{Item, PersonalAgent};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{chip, column, quiet, row, sized},
    people::{self, person},
    pieces::app_tile,
};

/// How large who tells it is in a row.
const FACE: f32 = 40.;

/// The person's own agent.
pub fn agent_face(agent: &PersonalAgent, size: f32, cx: &App) -> impl IntoElement + use<> {
    let face = agent.face.as_ref();
    let face = face.and_then(|face| {
        Some(people::Face {
            shape: face.shape.clone()?,
            color: face.color.clone()?,
            eyes: face.eyes.clone()?,
        })
    });
    let face = people::agent(&agent.id, agent.name.clone(), face, &agent.state, size);
    face.owned(people::Owner::me(cx))
}

/// Who or what tells: the person's agent, whoever did it, or the app.
pub fn face(item: &Item, size: f32, cx: &App) -> AnyElement {
    if let Some(agent) = &item.personal_agent {
        return agent_face(agent, size, cx).into_any_element();
    }
    if let Some(actor) = &item.actor {
        let picture = actor.picture.clone();
        return person(&actor.id, actor.name.clone(), picture, size, cx).into_any_element();
    }
    app_tile(suggestion::told_by(item), size, cx).into_any_element()
}
/// The same for a row, where a person stands in a square like everything else there.
pub fn row_face(item: &Item, cx: &App) -> AnyElement {
    match (&item.personal_agent, &item.actor) {
        (None, Some(actor)) => {
            let picture = actor.picture.clone();
            person(&actor.id, actor.name.clone(), picture, FACE, cx)
                .square()
                .into_any_element()
        }
        _ => face(item, FACE, cx),
    }
}
/// A picture on a quiet ground, for what is no person.
pub fn mark(icon: &str, size: f32, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .flex_none()
        .justify_center()
        .size(px(size))
        .rounded(px(if size < 30. { 6. } else { 8. }))
        .bg(paint.surface_container_high)
        .text_color(paint.on_surface_variant)
        .child(sized(icon, size * 0.6))
}

/// How much it presses: urgent and important are said, and the rest is not.
pub fn level(item: &Item, cx: &App) -> Option<Div> {
    let paint = cx.paint();
    let (label, ground, ink) = match item.level.as_str() {
        "P0" => ("urgent", paint.error, paint.on_error),
        "P1" => ("important", paint.primary, paint.on_primary),
        _ => return None,
    };
    let label = chip(cx.text(&format!("notices.attention.{label}")), ground, ink);
    Some(label.h(px(18.)).px(px(6.)).text_size(px(11.)))
}
/// A quiet word beside it.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    chip(text, paint.surface_container, paint.on_surface_variant)
}
pub fn behalf(item: &Item, cx: &App) -> Option<Div> {
    let name = item.on_behalf_of_user_name.as_deref()?;
    let said = cx.text_with("notices.attention.onBehalfOf", &[("name", name.into())]);
    Some(note(said, cx))
}

/// A quiet word at the foot of a row, such as what became of it.
pub fn pill(text: impl Into<SharedString>, cx: &App) -> Div {
    note(text, cx)
        .h(px(18.))
        .px(px(6.))
        .rounded_full()
        .text_size(px(11.))
        .font_weight(FontWeight::NORMAL)
}

/// What a row says, under the bell and in the list: the title, what there is to say, and at the foot who tells it,
/// when, and how things stand.
pub fn words(item: &Item, when: &str, cx: &App) -> Div {
    let language = cx.language();
    let from: SharedString = match &item.personal_agent {
        Some(agent) => agent.name.clone().into(),
        None => told_by(language, suggestion::told_by(item)),
    };
    let ended = !waits(&item.state) && item.state != "dismissed";
    let state = ended.then(|| {
        let state = cx.text(&format!("notices.attention.state.{}", item.state));
        pill(state, cx)
            .relative()
            .named(format!("state {}", item.state))
    });
    let behalf = item.on_behalf_of_user_name.as_deref().map(|name| {
        let given = [("name", name.into())];
        pill(cx.text_with("notices.attention.onBehalfOf", &given), cx)
    });
    let said = item.body.as_ref();
    let said = said.map(|body| quiet(text(language, item, body), cx).text_size(px(13.)));
    column()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .when(item.read_at.is_none(), |title| {
                    title.font_weight(FontWeight::BOLD)
                })
                .child(title(language, item)),
        )
        .children(said)
        .child(
            row()
                .flex_wrap()
                .mt(px(2.))
                // The room of what the pointer brings.
                .pe(px(48.))
                .gap_x(px(6.))
                .gap_y(px(2.))
                .child(quiet(format!("{from} \u{b7} {when}"), cx).line_height(px(16.)))
                .children(level(item, cx))
                .children(behalf)
                .children(state),
        )
}
/// The mark of what was not read yet.
pub fn dot(item: &Item, cx: &App) -> Option<impl Styled + IntoElement + use<>> {
    let paint = cx.paint();
    item.read_at.is_none().then(|| {
        div()
            .id("unread")
            .role(Role::Image)
            .aria_label(cx.text("notices.unread"))
            .flex_none()
            .size(px(8.))
            .rounded_full()
            .bg(paint.primary)
    })
}
