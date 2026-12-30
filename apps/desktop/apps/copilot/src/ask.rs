//! What a run wants to do and may not without the person: what, and what it means (`cp-ask` in
//! `modules/copilot/client/Conversation.tsx`). No button has the focus beforehand and Enter agrees to nothing.

use crate::{
    acted::code,
    asked::broken,
    computer::act_of,
    drawn::capability_title,
    notices::head,
    panel::{self, fold},
    talk::{Says, Talk},
    turn,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Role, Styled, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::copilot::run_read::Ask;
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words, open_link,
    parts::{button, column, quiet, row},
};
use serde_json::Value;

/// What a call is given, as lines to read: the words of the workspace's own ids say nothing to a person, so only what
/// is written for people is here. Lists and what is inside others is joined.
pub fn lines(input: &Value) -> Vec<(String, String)> {
    fn text(value: &Value) -> Option<String> {
        match value {
            Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(value) => Some(value.to_string()),
            Value::Array(all) => {
                let all: Vec<_> = all.iter().filter_map(text).collect();
                (!all.is_empty()).then(|| all.join(", "))
            }
            Value::Object(fields) => {
                let fields: Vec<_> = fields.values().filter_map(text).collect();
                (!fields.is_empty()).then(|| fields.join(" \u{b7} "))
            }
            _ => None,
        }
    }
    let Value::Object(fields) = input else {
        return vec![];
    };
    let words = |name: &str| {
        let mut out = String::new();
        for letter in name.chars() {
            if letter.is_uppercase() {
                out.push(' ');
                out.extend(letter.to_lowercase());
            } else {
                out.push(if letter == '_' { ' ' } else { letter });
            }
        }
        out
    };
    let mut lines: Vec<_> = (fields.iter())
        .filter_map(|(name, value)| Some((words(name), text(value)?)))
        .filter(|(_, value)| !is_id(value))
        .collect();
    for (_, text) in &mut lines {
        if text.chars().count() > 600 {
            *text = text.chars().take(600).chain(['\u{2026}']).collect();
        }
    }
    lines.truncate(12);
    lines
}

/// Whether a value is an id of the workspace: a few letters, and a UUID.
fn is_id(value: &str) -> bool {
    let mut parts = value.rsplitn(6, '-').take(5);
    let lengths = [12, 4, 4, 4, 8];
    !value.contains(' ')
        && lengths.iter().all(|length| {
            let part = parts.next().unwrap_or_default();
            part.len() == *length && part.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

/// What the call means for others, in a sentence.
pub fn meaning(capability: &str, effect: &str) -> &'static str {
    match (capability, effect) {
        (_, "destructive") => "copilot.ask.destructive",
        ("organization.invitation.create", _) => "copilot.ask.invitation",
        (_, "write") => "copilot.ask.write",
        _ => "copilot.ask.external",
    }
}

/// A sentence that ends in the way to the request's own page. The link goes on in the line of the words, so that they
/// are put together from parts.
pub fn and_request(words: &str, link: Option<&String>, id: &str, cx: &App) -> Div {
    let link = link.cloned().unwrap_or_else(|| format!("#/requests/{id}"));
    let mut words: Vec<_> = broken(words).into_iter().map(str::to_owned).collect();
    if let Some(last) = words.last_mut() {
        last.push(' ');
    }
    let open = panel::link("ask-open", None, cx.text("copilot.ask.open"), cx)
        .font_weight(gpui::FontWeight::NORMAL)
        .underline()
        .on_click(move |_, window, cx| open_link(&link, window, cx))
        .named("ask-open");
    row()
        .flex_wrap()
        .text_color(cx.paint().on_surface_variant)
        .children(words.into_iter().map(|part| div().says(part)))
        .child(open)
}

/// The lines of what a call is given. Where there is little room a value stands under its name.
pub fn given(input: &Value, cx: &App) -> Option<AnyElement> {
    let lines = lines(input);
    let paint = cx.paint();
    (!lines.is_empty()).then(|| {
        column()
            .gap(px(6.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(6.))
            .bg(paint.surface_container_low)
            .text_size(px(13.))
            .children(lines.into_iter().map(|(name, value)| {
                row()
                    .items_start()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .child(quiet(name, cx).w(px(112.)).flex_none().pt(px(1.)))
                    .child(div().flex_1().min_w(px(180.)).says(value))
            }))
            .into_any_element()
    })
}

/// The name of the folder a run wants to make, which says more than that it makes one.
fn folder(ask: &Ask) -> Option<&str> {
    let input = ask.input.as_ref()?;
    let named = ask.capability == "drive.folder.create";
    input.get("name").filter(|_| named)?.as_str()
}

/// What an answer is called.
pub fn answer(name: &str) -> String {
    match name {
        "hold" => "copilot.device.act.hold".into(),
        _ => format!("copilot.ask.{name}"),
    }
}

impl Talk {
    pub fn ask(&self, run: &str, ask: &Ask, title: &str, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let input = ask.input.clone().unwrap_or_default();
        let what = capability_title(
            &ask.capability,
            turn::variant(&ask.capability, &input),
            title,
            cx,
        );
        // A program on the person's own computer asks for something there.
        let act = act_of(&ask.capability, &input);
        let what = match folder(ask) {
            _ if act.is_some() => act.as_ref().map(|act| act.asks(cx)).unwrap_or_default(),
            Some(name) => format!("{what} \u{b7} {name}").into(),
            None => what,
        };
        let holds = act.as_ref().is_some_and(|act| act.holds);
        let holds = holds.then(|| Says::Holds(run.to_owned()));
        let going = self.deciding.contains(&ask.id);
        let choice = |id: &'static str, says: Says, cx: &mut Context<Self>| {
            let ask = ask.id.clone();
            let is_yes = says == Says::Yes;
            let press = cx.listener(move |this, _, window, cx| {
                this.decide(ask.clone(), says.clone(), window, cx);
            });
            button(id)
                .label(cx.text(&answer(id)))
                .disabled(going)
                .when(is_yes, |button| button.primary())
                .on_click(press)
                .named(id)
        };
        let open = self.open.contains(&ask.id);
        let id = ask.id.clone();
        let details = fold("ask-details", cx.text("copilot.source.details"), open, cx)
            .text_size(px(13.))
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&id) {
                    this.open.insert(id.clone());
                }
                cx.notify();
            }))
            .named("ask-details");
        let words = cx.text("copilot.ask.elsewhere");
        let elsewhere = and_request(&words, ask.link.as_ref(), &ask.id, cx)
            .pt(px(8.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .text_size(px(12.))
            .line_height(px(22.));
        column()
            .id("ask")
            .relative()
            .role(Role::AlertDialog)
            .aria_label(cx.text("copilot.ask.title"))
            .gap(px(12.))
            .p(px(16.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(16.))
            .line_height(px(22.))
            .child(head(
                "admin_panel_settings",
                cx.text("copilot.ask.title"),
                cx,
            ))
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(MEDIUM)
                    .says(what),
            )
            .child(match &act {
                Some(act) => act.draw(cx),
                None => div()
                    .text_color(paint.on_surface_variant)
                    .says(cx.text(meaning(&ask.capability, &ask.effect))),
            })
            .child(
                column()
                    .gap(px(4.))
                    .child(details)
                    .children(open.then(|| code(ask.capability.clone(), cx)))
                    .children((open && act.is_none()).then(|| given(&input, cx)).flatten()),
            )
            .child(
                row()
                    .flex_wrap()
                    .justify_to_end()
                    .gap(px(8.))
                    .child(choice("deny", Says::No, cx))
                    .children(holds.map(|says| choice("hold", says, cx)))
                    .child(choice("allow", Says::Yes, cx)),
            )
            .child(elsewhere)
            .named("ask")
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::lines;
    use serde_json::json;

    #[test]
    fn what_a_call_is_given_is_read_as_lines() {
        let given = json!({"to": ["ada@example.com", "lin@example.com"], "sendAt": 5, "note": "", "body": {"text": "Hi"}});
        assert!(super::is_id("l-e31977e8-1ca8-4776-8526-c8889b650440"));
        assert!(!super::is_id("Plans 2026-04-05"));
        let mut lines = lines(&given);
        lines.sort();
        let expected = [
            ("body", "Hi"),
            ("send at", "5"),
            ("to", "ada@example.com, lin@example.com"),
        ];
        assert_eq!(
            lines,
            expected.map(|(name, value)| (name.into(), value.into()))
        );
    }
}
