//! The step that sends a message. Whom it reaches and what it says are kept here until its author has seen them for
//! every destination; only then are they the step's.

use super::{
    Editor, Fact,
    form::{labeled, link, of_reference, wrong},
    text::{Kind, Line},
};
use crate::{
    draw::{FIELD, ROUND},
    model::{
        expression::{Part, Piece, Reference, is_expression, pieces},
        schedule,
    },
    told::Told,
    words,
};
use gpui::{
    AnyElement, App, Context, Div, Focusable, MouseButton, Role, SharedString, Stateful, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable, Icon,
    button::ButtonVariants,
    input::{Backspace, Escape, IndentInline, MoveDown, MoveUp},
};
use ows_api::Capability;
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{Waits, avatar, base_button, button, column, row, symbol},
    people::person,
    tip::Tip,
};
use serde_json::{Value, json};
use std::collections::HashMap;

const PREVIEW: &str = ows_api::chat::FlowmessagePreview::ID;
const SEARCH: &str = ows_api::chat::RecipientSearch::ID;
/// The search field's text, which the definition has no place for, and which of those found the keys stand on.
const QUERY: &str = "recipient";
const AT: &str = "recipient at";
/// The list under the field was closed while the field kept the keyboard.
const SHUT: &str = "recipient shut";
/// Whom a message can go to, in the order they are offered: what stands over them, and their kinds.
const SECTIONS: [(&str, &[&str]); 4] = [
    ("flows.recipients.me", &["me"]),
    ("flows.recipients.inside", &["member", "conversation"]),
    ("flows.recipients.outsideConversations", &["target"]),
    ("flows.recipients.outsidePeople", &["outsidePerson"]),
];

pub struct Draft {
    /// The inputs of the step, and what they said when this began.
    at: String,
    saved: Value,
    recipients: Vec<Value>,
    text: Value,
    example: Value,
    names: HashMap<String, SharedString>,
    /// Whether the flow is its owner's alone. A shared one names its recipients.
    personal: bool,
    preview: Option<(Value, Value)>,
    problem: Option<SharedString>,
    busy: bool,
}

/// The id of a recipient: the person's own account is a target, everyone else an id.
fn id(recipient: &Value) -> &str {
    let key = if recipient["kind"] == "me" {
        "target"
    } else {
        "id"
    };
    recipient[key].as_str().unwrap_or_default()
}

/// A value with its variables taken from the example: `input` is what the flow starts with, and `steps` what the
/// steps before gave.
fn resolved(value: &Value, example: &Value) -> Option<Value> {
    let read = |reference: &Reference| {
        let whole = match reference.variable.as_str() {
            "workflow" => json!({ "input": example["input"] }),
            "context" => example["steps"].clone(),
            name => example[name].clone(),
        };
        let mut found = &whole;
        for part in &reference.path {
            found = match part {
                Part::Name(name) => found.get(name)?,
                Part::At(at) => found.get(at)?,
            };
        }
        Some(found.clone())
    };
    let pieces = pieces(value)?;
    if let [Piece::Variable(only)] = &pieces[..] {
        return read(only);
    }
    let mut text = String::new();
    for piece in &pieces {
        match piece {
            Piece::Words(words) => text.push_str(words),
            Piece::Variable(reference) => match read(reference)? {
                Value::String(words) => text.push_str(&words),
                other => text.push_str(&other.to_string()),
            },
        }
    }
    Some(text.into())
}

impl Draft {
    fn selection(&self) -> Value {
        json!([self.recipients, self.text, self.example])
    }
    fn is_open(&self) -> bool {
        let text = self.text.as_str().is_some_and(is_expression);
        text || self.recipients.iter().any(|one| is_expression(id(one)))
    }
}

/// What the search for recipients came to.
enum Found {
    Waiting,
    Failed,
    Ready {
        sections: Vec<(&'static str, Vec<Value>)>,
        more: bool,
    },
}
/// One that was found, as the step keeps it.
fn reference(found: &Value) -> Value {
    let kind = found["kind"].clone();
    let mut kept = json!({ "kind": kind });
    if let Some(id) = found["id"].as_str() {
        let key = if kept["kind"] == "me" { "target" } else { "id" };
        kept[key] = id.into();
    }
    kept
}
/// The second line of one that was found.
fn detail(one: &Value, cx: &App) -> SharedString {
    let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
    let platform = one["target"]["display"]["platform"].as_str();
    let both = |all: [Option<String>; 2]| {
        let all: Vec<_> = all
            .into_iter()
            .flatten()
            .filter(|one| !one.is_empty())
            .collect();
        SharedString::from(all.join(" \u{b7} "))
    };
    let refused = &one["unavailable"];
    if !refused.is_null() {
        return match refused["why"].as_str() {
            Some("encrypted") => cx.text("flows.recipients.encrypted"),
            _ => refused["reason"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
                .into(),
        };
    }
    match one["kind"].as_str().unwrap_or_default() {
        "me" if platform.is_some() => text("detail").into(),
        "me" => cx.text_with(
            "flows.recipients.meDetail",
            &[("name", text("name").into())],
        ),
        "member" => {
            let guest = one["external"] == true;
            let guest = guest.then(|| cx.text("flows.people.guest").to_string());
            both([Some(text("detail")), guest])
        }
        "conversation" => {
            let is_space = one["conversationKind"] == "space";
            let id = match is_space {
                true => "flows.recipients.space",
                false => "flows.recipients.group",
            };
            let count = one["memberCount"].as_i64().unwrap_or_default();
            cx.text_with(id, &[("count", count.into())])
        }
        "target" => {
            let platform = platform.map_or_else(|| text("detail"), str::to_owned);
            let words = [("platform", platform.into())];
            cx.text_with("flows.recipients.outsideOn", &words)
        }
        _ => both([Some(text("account")), platform.map(str::to_owned)]),
    }
}
/// The face of a person, the cover of a space, and a sign for every other.
fn face(one: &Value, name: &str, size: f32, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let picture = one["picture"].as_str().map(str::to_owned);
    let sign = |icon: &str| {
        row()
            .flex_none()
            .justify_center()
            .size(px(size))
            .rounded(px(size * 0.25))
            .bg(paint.surface_container)
            .text_color(paint.on_surface_variant)
            .child(symbol(icon).size(px(size * 0.625)))
            .into_any_element()
    };
    match one["kind"].as_str() {
        Some("conversation") if picture.is_some() || one["conversationKind"] == "space" => {
            avatar(name.to_owned(), picture, size)
                .square()
                .into_any_element()
        }
        Some("conversation") => sign("group"),
        Some("target") => sign("language"),
        Some("member") => {
            let id = one["id"].as_str().unwrap_or_default();
            person(id, name.to_owned(), picture, size, cx)
                .plain()
                .into_any_element()
        }
        _ => avatar(name.to_owned(), picture, size).into_any_element(),
    }
}

impl Editor {
    /// The conversation a message flow starts in, which its answers may go back to.
    fn from(&self) -> Option<String> {
        let event = schedule::event(&self.definition)?;
        if !matches!(event, "chat.message.created" | "chat.forwardrule.message") {
            return None;
        }
        let from = self.at("/schedule/on/one/with/data/conversation");
        from.as_str().map(str::to_owned)
    }

    fn previewed(&self, recipients: &Value, text: &str) -> Value {
        let mut ask = json!({ "flow": self.id, "recipients": recipients, "text": text });
        if let Some(from) = self.from() {
            ask["from"] = from.into();
        }
        ask
    }

    /// Begins with what the step says, and asks for the names of its recipients. That sends nothing.
    fn begin_message(&mut self, base: &str, cx: &mut Context<Self>) {
        let saved = self.at(base);
        let recipients = saved["recipients"].as_array().cloned().unwrap_or_default();
        let text = match &saved["text"] {
            Value::Null => "".into(),
            text => text.clone(),
        };
        let fixed = recipients.iter().filter(|one| !is_expression(id(one)));
        let ask = self.previewed(&fixed.cloned().collect::<Vec<_>>().into(), "");
        self.message = Some(Draft {
            at: base.to_owned(),
            saved,
            recipients,
            text,
            example: json!({ "input": {}, "steps": {} }),
            names: HashMap::new(),
            personal: false,
            preview: None,
            problem: None,
            busy: false,
        });
        cx.work(
            move |api| api.call_value(PREVIEW, &ask),
            |this, answer, cx| {
                let (Some(draft), Ok(answer)) = (&mut this.message, answer) else {
                    return;
                };
                draft.personal = answer["personal"] == true;
                for one in answer["destinations"].as_array().into_iter().flatten() {
                    let name = one["name"].as_str().unwrap_or_default().to_owned();
                    draft
                        .names
                        .insert(one["recipient"].to_string(), name.into());
                }
                cx.notify();
            },
        );
    }

    fn add_recipient(&mut self, one: Value, name: Option<String>, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.message else {
            return;
        };
        if let Some(name) = name {
            draft.names.insert(one.to_string(), name.into());
        }
        if !draft.recipients.contains(&one) {
            draft.recipients.push(one);
        }
        self.manual.remove(QUERY);
        self.manual.remove(AT);
        self.shut_recipients(cx);
    }
    fn shut_recipients(&mut self, cx: &mut Context<Self>) {
        self.manual.insert(SHUT.to_owned(), String::new());
        cx.notify();
    }

    fn preview_message(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &self.message else { return };
        let words = resolved(&draft.text, &draft.example);
        let words = words.as_ref().and_then(Value::as_str);
        let words = words
            .filter(|words| !words.trim().is_empty())
            .map(str::to_owned);
        let recipients = draft.recipients.iter().map(|one| {
            if one["kind"] == "me" {
                return Some(one.clone());
            }
            let id = resolved(&one["id"], &draft.example)?;
            id.is_string()
                .then(|| json!({ "kind": one["kind"], "id": id }))
        });
        let recipients: Option<Vec<Value>> = recipients.collect();
        let ask = words
            .zip(recipients)
            .map(|(words, recipients)| self.previewed(&recipients.into(), &words));
        let unready = cx.text("flows.chatMessage.exampleError");
        let Some(draft) = &mut self.message else {
            return;
        };
        draft.preview = None;
        draft.problem = None;
        let Some(ask) = ask else {
            draft.problem = Some(unready);
            return cx.notify();
        };
        draft.busy = true;
        let selection = draft.selection();
        cx.work(
            move |api| api.call_value(PREVIEW, &ask),
            move |this, answer, cx| {
                let problem = answer.as_ref().err().map(|error| cx.problem(error));
                let Some(draft) = &mut this.message else {
                    return;
                };
                draft.busy = false;
                draft.problem = problem;
                if let Ok(answer) = answer {
                    draft.personal = answer["personal"] == true;
                    draft.preview = Some((selection, answer));
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    pub(super) fn chat_send(
        &mut self,
        base: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let saved = self.at(base);
        let known = self.message.as_ref();
        if !known.is_some_and(|draft| draft.at == base && draft.saved == saved) {
            self.begin_message(base, cx);
        }
        let Some(draft) = &self.message else {
            return div();
        };
        let editable = self.is_editable();
        let (text, open) = (draft.text.clone(), draft.is_open());
        let example = draft.example.clone();
        let (busy, none) = (draft.busy, draft.recipients.is_empty());
        let problem = draft.problem.clone();
        let selection = draft.selection();
        let preview = draft.preview.as_ref();
        let preview = preview
            .filter(|(of, _)| *of == selection)
            .map(|(_, it)| it.clone());
        let recipients = self.recipients(window, cx);
        let words = json!({ "type": "string" });
        let said = self.words_of(
            "message-text",
            text,
            &words,
            None,
            |this, value, cx| {
                if let Some(draft) = &mut this.message {
                    draft.text = value.unwrap_or_else(|| "".into());
                }
                cx.notify();
            },
            window,
            cx,
        );
        let member = self.variable("member", &words, true, cx, |this, one, _, cx| {
            let one = json!({ "kind": "member", "id": of_reference(&one) });
            this.add_recipient(one, None, cx);
        });
        let member = member.map(|member| labeled(cx.text("flows.chatMessage.memberField"), member));
        let example = open.then(|| {
            let typed = self.typed(
                Line::new("message-example", Kind::Pretty, example).rows(5),
                |this, value, cx| {
                    if let (Some(draft), Some(value)) = (&mut this.message, value) {
                        draft.example = value;
                    }
                    cx.notify();
                },
                window,
                cx,
            );
            labeled(cx.text("flows.chatMessage.example"), typed)
        });
        let ask = link(
            "preview-message",
            "",
            cx.text("flows.chatMessage.preview"),
            cx,
        )
        .disabled(busy || none)
        .on_click(cx.listener(|this, _, _, cx| this.preview_message(cx)));
        let shown = preview.map(|preview| self.preview_card(&preview, cx));
        column()
            .w_full()
            .gap(px(16.))
            .child(labeled(cx.text("flows.chatMessage.recipients"), recipients))
            .children(member)
            .child(labeled(cx.text("flows.chatMessage.text"), said))
            .children(example)
            .children(editable.then(|| row().child(ask.named("preview-message"))))
            .children(problem.map(|problem| wrong(problem, cx)))
            .children(shown)
    }

    /// Those chosen, and among them the field that finds others. In it stand first the person and whom they wrote to
    /// last.
    fn recipients(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(draft) = &self.message else {
            return div();
        };
        let paint = cx.paint();
        let editable = self.is_editable();
        let (chosen, shared) = (draft.recipients.clone(), !draft.personal);
        let named = chosen.iter().map(|one| {
            let known = draft.names.get(&one.to_string()).cloned();
            let written = id(one);
            let name = known.unwrap_or_else(|| match pieces(&written.into()).as_deref() {
                Some([Piece::Variable(reference)]) => words::chip(reference, cx),
                _ if one["kind"] == "me" => cx.text("flows.recipients.me"),
                _ => written.to_owned().into(),
            });
            (one.clone(), name)
        });
        let named: Vec<(Value, SharedString)> = named.collect();
        let query = self.manual.get(QUERY).cloned().unwrap_or_default();
        let line = Line::new(QUERY, Kind::Draft, query.clone().into()).high(30.);
        let write = |this: &mut Self, text: Option<Value>, cx: &mut Context<Self>| {
            let Some(text) = text.as_ref().and_then(Value::as_str) else {
                return this.take_recipient(cx);
            };
            this.manual.insert(QUERY.to_owned(), text.to_owned());
            this.manual.remove(AT);
            this.manual.remove(SHUT);
            cx.notify();
        };
        let (state, field) = self.bare(line, write, window, cx);
        let focus = state.focus_handle(cx);
        let mut chips = vec![];
        for (at, (one, name)) in named.into_iter().enumerate() {
            let words = [("name", name.clone().into())];
            let label = cx.text_with("flows.recipients.remove", &words);
            let field = focus.clone();
            let id = SharedString::from(format!("without {at}"));
            let cross: Icon = symbol("close").min_size(px(16.)).max_size(px(16.));
            let face = face(&one, &name, 20., cx);
            let drop = base_button(id.clone())
                .ghost()
                .size(px(18.))
                .p_0()
                .icon(cross)
                .text_color(paint.on_primary_container)
                .accessibility_label(label.clone())
                .tip(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(draft) = &mut this.message {
                        draft.recipients.retain(|other| *other != one);
                    }
                    window.focus(&field, cx);
                    this.shut_recipients(cx);
                }));
            let drop = editable.then(|| div().relative().flex_none().child(drop).named(id));
            chips.push(
                row()
                    .max_w_full()
                    .h(px(26.))
                    .gap(px(6.))
                    .ps(px(3.))
                    .pe(px(6.))
                    .rounded(px(6.))
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
                    .text_size(px(13.))
                    .child(face)
                    .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name)))
                    .children(drop),
            );
        }
        let is_focused = focus.is_focused(window);
        if !is_focused {
            self.manual.remove(SHUT);
        }
        let line = if is_focused {
            paint.focus_ring
        } else {
            paint.line()
        };
        let whole = row()
            .relative()
            .w_full()
            .min_h(px(FIELD))
            .flex_wrap()
            .gap(px(6.))
            .px(px(8.))
            .py(px(5.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(line)
            .bg(paint.surface)
            .cursor_text()
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.manual.remove(SHUT);
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !window.default_prevented() {
                    window.focus(&focus, cx);
                    window.prevent_default();
                }
            })
            .children(chips)
            .child(field.min_w(px(140.)).px(px(4.)));
        if !editable || !is_focused {
            return whole;
        }
        let whole = whole
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.manual.remove(SHUT).is_none() {
                    this.walk_recipients(true, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.walk_recipients(false, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Backspace, _, cx| {
                if this.manual.get(QUERY).is_none_or(String::is_empty)
                    && let Some(draft) = &mut this.message
                {
                    draft.recipients.pop();
                    cx.stop_propagation();
                    cx.notify();
                }
            }));
        if self.manual.contains_key(SHUT) {
            return whole;
        }
        let whole = whole
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                this.shut_recipients(cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &IndentInline, _, cx| {
                if !this.offered_recipients(cx).is_empty() {
                    this.take_recipient(cx);
                    cx.stop_propagation();
                }
            }));
        let found = self.found_recipients(&query, shared, cx);
        let list = self.recipient_list(found, cx);
        whole.child(
            gpui::deferred(list.absolute().top_full().mt(px(4.)).at_start().w_full())
                .with_priority(1),
        )
    }

    /// Whom the server finds for what is typed, in the order they are shown, without those chosen already.
    fn found_recipients(&mut self, query: &str, shared: bool, cx: &mut Context<Self>) -> Found {
        let mut ask = json!({
            "query": query,
            "purpose": "flow",
            "limit": 20,
            "meName": cx.text("flows.recipients.me").to_string(),
        });
        if shared {
            ask["shared"] = true.into();
        }
        if let Some(from) = self.from() {
            ask["from"] = from.into();
        }
        let found = match self.fact(SEARCH, ask, cx) {
            Fact::Waiting => return Found::Waiting,
            Fact::Failed => return Found::Failed,
            Fact::Ready(found) => found,
        };
        let chosen = self.message.as_ref().map(|draft| draft.recipients.clone());
        let chosen = chosen.unwrap_or_default();
        let results = found["results"].as_array().cloned().unwrap_or_default();
        let results: Vec<_> = results
            .into_iter()
            .filter(|one| !chosen.contains(&reference(one)))
            .collect();
        let sections = SECTIONS.iter().map(|(title, kinds)| {
            let of = |one: &&Value| kinds.contains(&one["kind"].as_str().unwrap_or_default());
            (*title, results.iter().filter(of).cloned().collect())
        });
        Found::Ready {
            sections: sections
                .filter(|(_, all): &(_, Vec<_>)| !all.is_empty())
                .collect(),
            more: found["more"] == true,
        }
    }
    /// Those the keys go through: who is shown and cannot be chosen is left out.
    fn offered_recipients(&mut self, cx: &mut Context<Self>) -> Vec<Value> {
        let query = self.manual.get(QUERY).cloned().unwrap_or_default();
        let shared = !self.message.as_ref().is_some_and(|draft| draft.personal);
        match self.found_recipients(&query, shared, cx) {
            Found::Ready { sections, .. } => {
                let all = sections.into_iter().flat_map(|(_, all)| all);
                all.filter(|one| one["unavailable"].is_null()).collect()
            }
            _ => vec![],
        }
    }
    fn stands_at(&self) -> usize {
        self.manual
            .get(AT)
            .and_then(|at| at.parse().ok())
            .unwrap_or(0)
    }
    /// Enter takes the one the keys stand on.
    fn take_recipient(&mut self, cx: &mut Context<Self>) {
        if self.manual.contains_key(SHUT) {
            return;
        }
        let at = self.stands_at();
        if let Some(one) = self.offered_recipients(cx).into_iter().nth(at) {
            let name = one["name"].as_str().unwrap_or_default().to_owned();
            self.add_recipient(reference(&one), Some(name), cx);
        }
    }
    /// Up and Down go round those that can be chosen.
    fn walk_recipients(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.offered_recipients(cx).len();
        if count == 0 || self.manual.contains_key(SHUT) {
            return;
        }
        let step = if down { 1 } else { count - 1 };
        let at = (self.stands_at() + step) % count;
        self.manual.insert(AT.to_owned(), at.to_string());
        cx.notify();
    }

    fn recipient_list(&self, found: Found, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let list = column()
            .id("recipients found")
            .occlude()
            .max_h(px(360.))
            .overflow_y_scroll()
            .py(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.page)
            .shadow_lg();
        let end = |id: &str, cx: &App| {
            let end = div().px(px(14.)).py(px(8.)).text_size(px(13.));
            end.text_color(cx.paint().on_surface_muted)
                .says(cx.text(id))
        };
        let (sections, more) = match found {
            Found::Waiting => return list.child(end("flows.people.searching", cx)),
            Found::Failed => return list.child(end("flows.recipients.failed", cx)),
            Found::Ready { sections, more } => (sections, more),
        };
        if sections.is_empty() {
            return list.child(end("flows.recipients.none", cx));
        }
        let (stands, mut at) = (self.stands_at(), 0);
        let mut lines = vec![];
        for (title, all) in sections {
            let title = div()
                .pt(px(6.))
                .pb(px(4.))
                .px(px(14.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(paint.on_surface_variant)
                .says(cx.text(title));
            lines.push(title.into_any_element());
            for one in all {
                let refused = !one["unavailable"].is_null();
                let is_on = !refused && at == stands;
                let place = (!refused).then_some(at);
                at += usize::from(!refused);
                lines.push(self.found_recipient(one, place, is_on, cx));
            }
        }
        let last = match more {
            true => "flows.people.typeMore",
            false => "flows.people.noMore",
        };
        list.children(lines).child(end(last, cx))
    }
    fn found_recipient(
        &self,
        one: Value,
        // Where it stands for the keys; none for one that cannot be chosen.
        at: Option<usize>,
        is_on: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let given = one["name"].as_str().unwrap_or_default().to_owned();
        let platform = one["target"]["display"]["platform"].as_str();
        let name = match (one["kind"] == "me", platform) {
            (false, _) => given.clone().into(),
            (true, None) => cx.text("flows.recipients.me"),
            (true, Some(platform)) => {
                let words = [("platform", platform.to_owned().into())];
                cx.text_with("flows.recipients.meOn", &words)
            }
        };
        let detail = detail(&one, cx);
        let (ink, quiet) = match (is_on, at.is_none()) {
            (true, _) => (paint.on_primary, paint.on_primary),
            (_, true) => (paint.on_surface_disabled, paint.on_surface_disabled),
            _ => (paint.on_surface, paint.on_surface_variant),
        };
        let id = SharedString::from(format!("recipient {name}"));
        let who = column()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(ows_ui::MEDIUM)
                    .text_color(ink)
                    .child(ows_ui::cut::cut(name.clone())),
            )
            .children((!detail.is_empty()).then(|| {
                div()
                    .truncate()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(quiet)
                    .child(ows_ui::cut::cut(detail))
            }));
        let line = row()
            .id(id.clone())
            .role(Role::Button)
            .aria_label(id.clone())
            .relative()
            .h(px(40.))
            .gap(px(10.))
            .ps(px(14.))
            .pe(px(12.))
            .when(is_on, |line| line.bg(paint.primary))
            .child(face(&one, &name, 32., cx))
            .child(who);
        let Some(at) = at else {
            return line.named(id).into_any_element();
        };
        // Pressed, not clicked: with the press the field is left, and the list with it.
        line.cursor_pointer()
            // The pointer and the keys stand on the same one.
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.stands_at() != at {
                    this.manual.insert(AT.to_owned(), at.to_string());
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    window.prevent_default();
                    this.add_recipient(reference(&one), Some(given.clone()), cx);
                }),
            )
            .named(id)
            .into_any_element()
    }

    /// The message as each destination gets it, and the button that makes it the step's.
    fn preview_card(&mut self, preview: &Value, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let destinations = preview["destinations"].as_array().cloned();
        let destinations = destinations.unwrap_or_default();
        let ready =
            !destinations.is_empty() && destinations.iter().all(|one| one["reason"].is_null());
        let lines = destinations.iter().map(|one| {
            let text = match one["reason"].as_str() {
                Some("sharedFlow") => cx.text("flows.chatMessage.shared"),
                Some(_) => cx.text("flows.chatMessage.unavailable"),
                None => one["text"].as_str().unwrap_or_default().to_owned().into(),
            };
            let name = one["name"].as_str().unwrap_or_default().to_owned();
            column()
                .w_full()
                .gap(px(4.))
                .line_height(px(20.))
                .child(div().font_weight(ows_ui::MEDIUM).says(name))
                .child(div().says(text))
        });
        let lines = lines.enumerate().map(|(at, line)| {
            // A line between two of them.
            line.when(at > 0, |line| {
                line.pt(px(12.))
                    .border_t_1()
                    .border_color(paint.outline_variant)
            })
        });
        let lines: Vec<Div> = lines.collect();
        let apply = button("apply-message")
            .primary()
            .waits(!ready, cx)
            .label(cx.text("flows.chatMessage.apply"))
            .on_click(cx.listener(|this, _, _, cx| {
                let Some(draft) = &mut this.message else {
                    return;
                };
                let next = json!({ "recipients": draft.recipients, "text": draft.text });
                draft.saved = next.clone();
                let at = draft.at.clone();
                this.put(&at, Some(next), cx);
            }));
        column()
            .w_full()
            .gap(px(12.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .children(lines)
            .child(row().child(apply.named("apply-message")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_read_with_the_values_of_the_example() {
        let example = json!({ "input": { "who": "Ada" }, "steps": { "find": { "count": 3 } } });
        let read = |text: &str| resolved(&text.into(), &example);
        assert_eq!(read("Hello"), Some("Hello".into()));
        assert_eq!(read("${ $context.find.count }"), Some(3.into()));
        let both = "${ \"\\($workflow.input.who) found \\($context.find.count)\" }";
        assert_eq!(read(both), Some("Ada found 3".into()));
        assert_eq!(read("${ $context.other.count }"), None);
    }
}
