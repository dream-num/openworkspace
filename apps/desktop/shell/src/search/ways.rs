//! The ways to a person right from their line: to write to them, to call them, and to send them a mail.

use super::{Search, line::Line};
use gpui::{App, Context, Window};
use gpui_component::WindowExt;
use ows_api::Value;
use ows_ui::{Calls, Route, Workspace, enter, open, parts::toast_problem};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Message,
    Call,
    Mail,
}
impl Way {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Message => "chat",
            Self::Call => "call",
            Self::Mail => "mail",
        }
    }
    /// The text id of what it does.
    pub fn name(self) -> &'static str {
        match self {
            Self::Message => "shell.find.way.message",
            Self::Call => "shell.find.way.call",
            Self::Mail => "shell.find.way.mail",
        }
    }
}

/// The ways there are to whoever a line is about. Nobody calls themselves.
pub fn ways(line: &Line, cx: &App) -> Vec<Way> {
    let Some(reach) = &line.reach else {
        return vec![];
    };
    let workspace = Workspace::of(cx);
    let me = workspace.me.user.id.as_str();
    let member = reach.member.as_deref();
    let other = member.is_some_and(|member| member != me);
    let mut ways = vec![];
    if member.is_some() && workspace.has("chat") {
        ways.push(Way::Message);
    }
    if other && workspace.has("meet") {
        ways.push(Way::Call);
    }
    if reach.email.is_some() && workspace.has("mail") {
        ways.push(Way::Mail);
    }
    ways
}

impl Search {
    pub(super) fn take(
        &mut self,
        line: &Line,
        way: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let way = ways(line, cx).get(way).copied();
        let Some((way, reach)) = way.zip(line.reach.clone()) else {
            return;
        };
        self.remember(cx);
        window.close_dialog(cx);
        let member = reach.member.unwrap_or_default();
        match way {
            Way::Mail => {
                let to = reach.email.unwrap_or_default();
                open(Route::of(["mail"]).with("composeTo", to), window, cx);
            }
            Way::Message => match self.known.with(&member) {
                Some(room) => open(Route::of(["chat", "c", room]), window, cx),
                None => {
                    let input = json!({ "kind": "direct", "people": [member] });
                    self.begin_with("chat.conversation.create", input, window, cx);
                }
            },
            Way::Call => {
                let input = json!({ "users": [member] });
                self.begin_with("meet.call.start", input, window, cx);
            }
        }
    }
    /// Begins a conversation or a call, and goes there.
    fn begin_with(&self, id: &'static str, input: Value, window: &Window, cx: &mut Context<Self>) {
        let window = window.window_handle();
        cx.work(
            move |api| api.call_value(id, &input),
            move |_, answer, cx| {
                let _ = window.update(cx, |_, window, cx| match answer {
                    Ok(made) => {
                        if let Some(call) = made["call"]["id"].as_str() {
                            return enter::join(call, window, cx);
                        }
                        let room = made["id"].as_str().unwrap_or_default();
                        open(Route::of(["chat", "c", room]), window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                });
            },
        );
    }
}
