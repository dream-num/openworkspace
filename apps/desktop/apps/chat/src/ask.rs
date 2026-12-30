//! A question to an agent of the organization about what is shared in a space. Only the one who asks sees the answer.

use crate::{apps::question_title, card::route_of, place::RoomPlace, wire::Room};
use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{Enter, InputState},
};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words, open as go,
    parts::{Pressed, Waits, button, column, empty, input, quiet, row, symbol},
};
use serde::Deserialize;
use serde_json::{Value, json};

/// Where an answer comes from. The workspace leaves the place in a file open, so that only what is needed is read.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    id: String,
    revision: String,
    #[serde(default)]
    text: Option<String>,
    resource: Resource,
    #[serde(default)]
    anchor: Value,
}
#[derive(Clone, Deserialize)]
struct Resource {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}
#[derive(Deserialize)]
struct Reply {
    found: bool,
    answer: Option<String>,
    #[serde(default)]
    sources: Vec<Source>,
}
#[derive(Deserialize)]
struct Page {
    passages: Vec<Source>,
}

impl Reply {
    /// Whether the answer is nothing but the one place it comes from, which is shown with its text anyway.
    fn is_quoted(&self) -> bool {
        let answer = self.answer.as_deref().filter(|_| self.found);
        match self.sources.as_slice() {
            [only] => answer.is_some() && only.text.as_deref().map(str::trim) == answer,
            _ => false,
        }
    }
}

pub struct Question {
    room: Room,
    agent: String,
    /// Whether what was said in the space may be cited too.
    messages: bool,
    line: Entity<InputState>,
    answer: Option<SharedString>,
    /// Whether the only source says it itself, so that it is shown whole and not twice.
    quoted: bool,
    sources: Option<Vec<Source>>,
    problem: Option<SharedString>,
    busy: bool,
}

/// Opens the dialog, where the agent still answers in this space.
pub fn open(room: &Room, agent: &str, window: &mut Window, cx: &mut App) {
    let mut agents = room.mentionable_organization_agents.iter().flatten();
    let found = agents.find(|one| one.id == agent);
    let Some(agent) = found.cloned() else {
        let title = cx.text("chat.spaceQuestion.unavailable");
        return ows_ui::parts::toast_note(title, window, cx);
    };
    let hint = cx.text("chat.spaceQuestion.prompt");
    let line = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
    let own = room.settings.as_ref();
    let messages = own.is_some_and(|own| own.agent_message_answers == Some(true));
    let question = cx.new(|_| Question {
        room: room.clone(),
        agent: agent.id.clone(),
        messages,
        line: line.clone(),
        answer: None,
        quoted: false,
        sources: None,
        problem: None,
        busy: false,
    });
    let title = question_title(room, &agent.name, cx);
    window.open_dialog(cx, move |dialog, _, _| {
        ows_ui::parts::framed(dialog, title.clone(), 560.).child(question.clone())
    });
    line.update(cx, |line, cx| line.focus(window, cx));
}

impl Question {
    fn asked(&self, cx: &App) -> Option<String> {
        let asked = self.line.read(cx).value().trim().to_owned();
        (!asked.is_empty() && !self.busy).then_some(asked)
    }
    /// Looks for what the question is about, without asking the agent.
    fn look(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(asked) = self.asked(cx) else { return };
        (self.busy, self.answer, self.problem) = (true, None, None);
        self.quoted = false;
        let input = json!({
            "conversation": self.room.id, "address": self.agent, "question": asked, "limit": 8,
        });
        cx.work_in(
            window,
            move |api| api.call_value("chat.agent.sources", &input),
            |this, answer, _, cx| {
                this.busy = false;
                match answer {
                    Ok(page) => {
                        let page = serde_json::from_value::<Page>(page);
                        this.sources = Some(page.map(|page| page.passages).unwrap_or_default());
                    }
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            },
        );
        cx.notify();
    }
    fn ask(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(asked) = self.asked(cx) else { return };
        (self.busy, self.answer, self.problem) = (true, None, None);
        self.quoted = false;
        let mut input = json!({
            "conversation": self.room.id, "address": self.agent, "question": asked,
        });
        // What was found before is what the answer rests on.
        let evidence = self.sources.take().filter(|sources| !sources.is_empty());
        if let Some(sources) = evidence {
            let sources = sources
                .iter()
                .map(|one| json!({ "id": one.id, "revision": one.revision }));
            input["evidence"] = sources.collect();
            input["ranking"] = "keyword".into();
        }
        let nothing = if self.messages {
            "chat.spaceQuestion.messagesEmpty"
        } else {
            "chat.spaceQuestion.empty"
        };
        cx.work_in(
            window,
            move |api| api.call_value("chat.agent.ask", &input),
            move |this, answer, _, cx| {
                this.busy = false;
                match answer.map(serde_json::from_value::<Reply>) {
                    Ok(Ok(reply)) => {
                        this.quoted = reply.is_quoted();
                        let words = reply.answer.filter(|_| reply.found).map(SharedString::from);
                        this.answer = Some(words.unwrap_or_else(|| cx.text(nothing)));
                        this.sources = Some(reply.sources).filter(|sources| !sources.is_empty());
                    }
                    Ok(Err(_)) => this.answer = Some(cx.text(nothing)),
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn source(&self, source: &Source, cx: &App) -> impl IntoElement + use<> {
        let said = source.anchor["kind"] == "message";
        let label = cx.text(if said {
            "chat.spaceQuestion.message"
        } else {
            "chat.spaceQuestion.source"
        });
        let route: Route = if said {
            let message = source.anchor["messageId"]
                .as_str()
                .or(source.anchor["message"].as_str());
            RoomPlace::of(&self.room.id)
                .message(message.unwrap_or(&source.resource.id))
                .route()
        } else {
            route_of(&source.resource.id, &source.resource.kind)
        };
        let named = match &source.text {
            Some(text) => format!("{label}, {text}").into(),
            None => label.clone(),
        };
        row()
            .id(SharedString::from(source.id.clone()))
            .relative()
            .items_start()
            .gap(px(8.))
            .p(px(8.))
            .rounded(px(8.))
            .aria_label(named)
            .pressed(cx.paint().focus_ring)
            .hover(|line| line.bg(cx.paint().surface_hover))
            .child(symbol(if said { "comment" } else { "draft" }).size(px(18.)))
            .child(column().flex_1().min_w_0().says(label.clone()).children(
                source.text.clone().map(|text| {
                    quiet(text, cx).when(!self.quoted, |text| text.line_clamp(3).text_ellipsis())
                }),
            ))
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                go(route.clone(), window, cx);
            })
            .named(format!("source {label}"))
    }
}

impl Render for Question {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let ready = self.asked(cx).is_some();
        let private = if self.messages {
            "chat.spaceQuestion.messagesPrivate"
        } else {
            "chat.spaceQuestion.private"
        };
        let sources = self
            .sources
            .iter()
            .flatten()
            .map(|source| self.source(source, cx));
        let sources: Vec<_> = sources.collect();
        let nothing =
            self.sources.as_ref().is_some_and(Vec::is_empty).then(|| {
                empty("search", cx.text("chat.spaceQuestion.nothing"), None, cx).h(px(120.))
            });
        let problem = self.problem.clone().map(|problem| {
            div()
                .relative()
                .text_color(paint.error)
                .says(problem)
                .named("form-problem")
        });
        let answer = self.answer.clone().filter(|_| !self.quoted);
        let answer = answer.map(|answer| {
            let answer = div()
                .relative()
                .p(px(12.))
                .rounded(px(8.))
                .bg(paint.surface_container)
                .says(answer);
            answer.named("agent-answer")
        });
        let look = button("find-sources")
            .label(cx.text("chat.spaceQuestion.look"))
            .disabled(!ready)
            .on_click(cx.listener(|this, _, window, cx| this.look(window, cx)))
            .named("find-sources");
        let ask = button("ask-agent")
            .primary()
            .label(cx.text("chat.spaceQuestion.ask"))
            .waits(!ready, cx)
            .loading(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.ask(window, cx)))
            .named("ask-agent");
        column()
            .gap(px(12.))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                this.ask(window, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .relative()
                    .child(input(&self.line, cx))
                    .named("agent-question"),
            )
            .child(quiet(cx.text(private), cx))
            .children(problem)
            .children(answer)
            .children(sources)
            .children(nothing)
            .child(row().justify_to_end().gap(px(8.)).child(look).child(ask))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_is_only_its_source_is_not_said_twice() {
        let source = |text: Value| json!({ "id": "one", "revision": "1", "text": text, "resource": { "type": "file", "id": "file" } });
        let quoted = |found: bool, answer: Value, sources: Vec<Value>| {
            let reply = json!({ "found": found, "answer": answer, "sources": sources });
            serde_json::from_value::<Reply>(reply).unwrap().is_quoted()
        };
        let due = || source(json!(" Reports are due on Friday.\n"));
        let friday = || json!("Reports are due on Friday.");
        assert!(quoted(true, friday(), vec![due()]));
        assert!(!quoted(true, json!("On Friday."), vec![due()]));
        assert!(!quoted(true, friday(), vec![due(), due()]));
        assert!(!quoted(true, friday(), vec![source(Value::Null)]));
        assert!(!quoted(false, Value::Null, vec![source(Value::Null)]));
        assert!(!quoted(true, friday(), vec![]));
    }
}
