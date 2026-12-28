//! A copy, a move or a download that the workspace refuses because the file has protected parts, which would leave
//! their protection with it. It is said which they are, and the person may ask for access to each: the page's
//! `platform/client-core/src/PartsRefused.tsx`. What a part is called, and which capability asks for it, comes with the
//! refusal, so nothing here knows a document.

use gpui::{
    AnyElement, App, AppContext, Context, IntoElement, Render, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::WindowExt;
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, Named, Paints, Route, Words,
    fields::{panel, problem},
    open,
    parts::{Waits, Worded, bare, button, column, row, small_button, toast_problem},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Part {
    id: String,
    /// The file it is in.
    parent: String,
    name: Option<String>,
}

/// The parts a refusal names, and the capability that asks for access to one.
fn parts_of(error: &CallError) -> Option<(Vec<Part>, String)> {
    let CallError::Refused(refused) = error else {
        return None;
    };
    let parts: Vec<Part> = serde_json::from_value(refused.detail.get("parts")?.clone()).ok()?;
    let ask = refused.hint_capabilities.first()?.clone();
    (!parts.is_empty()).then_some((parts, ask))
}

/// Says why the workspace did not do something with a file: with its protected parts, where they are the reason.
pub fn say(error: &CallError, window: &mut Window, cx: &mut App) {
    if parts_of(error).is_some() {
        offer(error, window, cx);
    } else {
        toast_problem(error, window, cx);
    }
}
/// The same where the refusal is said elsewhere already, as in the list of transfers: only its parts are missing there.
pub fn offer(error: &CallError, window: &mut Window, cx: &mut App) {
    // Of several files the first is asked about.
    let Some((parts, ask)) = parts_of(error).filter(|_| !window.has_active_dialog(cx)) else {
        return;
    };
    let states = parts.into_iter().map(|part| (part, State::Idle)).collect();
    let view = cx.new(|_| Parts { states, ask });
    let title = |cx: &App| cx.text("drive.parts.refusedTitle");
    panel(title, 480., view, window, cx);
}

enum State {
    Idle,
    Busy,
    /// The request, to be followed.
    Asked(String),
    /// Somebody gave the access meanwhile.
    Passes,
    Failed(SharedString),
}
struct Parts {
    states: Vec<(Part, State)>,
    ask: String,
}

impl Parts {
    fn ask(&mut self, at: usize, cx: &mut Context<Self>) {
        let (part, state) = &mut self.states[at];
        *state = State::Busy;
        let input = json!({ "file": part.parent, "part": part.id });
        let ask = self.ask.clone();
        cx.work(
            move |api| api.call_value(&ask, &input),
            move |this, answer: Answer<Value>, cx| {
                this.states[at].1 = match answer {
                    Ok(answer) => match answer["request"]["id"].as_str() {
                        Some(request) => State::Asked(request.to_owned()),
                        None => State::Passes,
                    },
                    Err(error) if error.code() == "conflict" => {
                        State::Failed(cx.text("drive.parts.askedAlready"))
                    }
                    Err(error) => State::Failed(cx.problem(&error)),
                };
                cx.notify();
            },
        );
        cx.notify();
    }

    fn draw_state(&self, at: usize, state: &State, cx: &mut Context<Self>) -> AnyElement {
        let name = |name: &str| format!("{name} {}", at + 1);
        match state {
            State::Asked(request) => {
                let to = Route::of(["requests", request]);
                row()
                    .gap(px(4.))
                    .child(cx.text("drive.parts.asked"))
                    .child(
                        bare(small_button(name("follow-part")), cx)
                            .worded(cx.text("drive.parts.follow"))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                open(to.clone(), window, cx);
                            })
                            .named(name("follow-part")),
                    )
                    .into_any_element()
            }
            State::Passes => div()
                .child(cx.text("drive.parts.passes"))
                .into_any_element(),
            State::Idle | State::Busy | State::Failed(_) => {
                let ask = bare(small_button(name("ask-part")), cx)
                    .worded(cx.text("drive.parts.ask"))
                    .waits(matches!(state, State::Busy), cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.ask(at, cx)));
                ask.named(name("ask-part")).into_any_element()
            }
        }
    }
}

impl Render for Parts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let rows: Vec<_> = self
            .states
            .iter()
            .enumerate()
            .map(|(at, (part, state))| {
                let named = part.name.clone().filter(|name| !name.is_empty());
                let named = named.map_or_else(|| cx.text("drive.parts.unnamed"), Into::into);
                let failed = match state {
                    State::Failed(why) => Some(problem(why.clone(), cx).into_any_element()),
                    _ => None,
                };
                column()
                    .py(px(10.))
                    .gap(px(4.))
                    .when(at > 0, |line| line.border_t_1().border_color(paint.line()))
                    .child(
                        row()
                            .gap(px(12.))
                            .justify_between()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .child(named),
                            )
                            .child(self.draw_state(at, state, cx)),
                    )
                    .children(failed)
                    .named(format!("part {}", at + 1))
            })
            .collect();
        column()
            .gap(px(14.))
            .child(div().child(cx.text("drive.parts.refused")))
            .child(column().children(rows))
            .child(
                row().justify_end().child(
                    bare(button("close-parts"), cx)
                        .label(cx.text("drive.close"))
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .named("close-parts"),
                ),
            )
            .named("parts-refused")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_client::api::Refused;

    #[test]
    fn a_refusal_names_the_parts_and_what_asks_for_them() {
        let refused = |body: Value| {
            let refused: Refused = serde_json::from_value(body).unwrap();
            parts_of(&CallError::Refused(Box::new(refused)))
        };
        let part = json!({ "type": "sheet.range", "id": "p", "parent": "f", "name": "Pay", "kind": "range" });
        let (parts, ask) = refused(json!({
            "code": "forbidden",
            "detail": { "parts": [part] },
            "hintCapabilities": ["office.part.request"],
        }))
        .unwrap();
        assert_eq!(
            (&parts[0].name.as_deref(), &ask[..]),
            (&Some("Pay"), "office.part.request")
        );
        // Without what asks for them there is nothing to offer.
        assert_eq!(refused(json!({ "detail": { "parts": [part] } })), None);
        assert_eq!(
            refused(json!({ "hintCapabilities": ["office.part.request"] })),
            None
        );
        assert_eq!(parts_of(&CallError::Offline), None);
    }
}
