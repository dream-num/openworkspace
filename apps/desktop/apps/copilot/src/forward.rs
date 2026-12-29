//! Takes a file along into a conversation: the person chooses which one, and finds the file in what they write there.
//! Nothing is sent.

use crate::attach::File;
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{
    WindowExt,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::chat::{RecipientSearch, RecipientSearchInput, recipient_search::Result as Found};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Words, Workspace, drafts, open,
    parts::{
        Pressed, column, empty, failed, framed, input, quiet, row, toast_problem, waiting_rows,
    },
    people::person,
    pieces::soft_tile,
    written::seeks,
};
use serde_json::{Value, json};
use std::time::Duration;

struct Forward {
    file: File,
    query: Entity<InputState>,
    found: Loaded<Vec<Found>>,
    /// Raised by each letter: an answer to an older one is out of date.
    turn: usize,
    opening: bool,
    _typed: Subscription,
}

pub fn ask(file: File, window: &mut Window, cx: &mut gpui::App) {
    let title = cx.text("copilot.forward.title");
    let forward = cx.new(|cx| Forward::new(file, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        framed(dialog, title.clone(), 480.).child(forward.clone())
    });
}

/// Puts a file into what the person writes in a conversation, beside what is there.
fn put(room: &str, file: &File, cx: &mut gpui::App) {
    let adds = |draft: &mut Value| {
        if !draft["files"].is_array() {
            draft["files"] = json!([]);
        }
        let files = draft["files"].as_array_mut();
        let missing = |files: &&mut Vec<Value>| !files.iter().any(|one| one["id"] == *file.id);
        let files = files.filter(missing);
        let add = |files: &mut Vec<Value>| {
            files.push(json!({ "id": file.id, "name": file.name, "kind": file.kind }));
        };
        files.map(add).is_some()
    };
    drafts::change(&format!("chat.draft/{room}/"), adds, cx);
}

impl Forward {
    fn new(file: File, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("copilot.forward.hint");
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        query.update(cx, |query, cx| query.focus(window, cx));
        let typed = cx.subscribe_in(&query, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.read(cx),
            InputEvent::PressEnter { .. } => this.take(0, window, cx),
            _ => {}
        });
        let mut this = Self {
            file,
            query,
            found: Loaded::Waiting,
            turn: 0,
            opening: false,
            _typed: typed,
        };
        this.read(cx);
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        let wait = Duration::from_millis(if turn == 1 { 0 } else { 200 });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            _ = this.update(cx, |this, cx| {
                if this.turn == turn {
                    this.find(cx);
                }
            });
        })
        .detach();
    }

    fn find(&mut self, cx: &mut Context<Self>) {
        let turn = self.turn;
        let kinds = ["me", "member", "conversation"];
        let input = RecipientSearchInput {
            query: Some(self.query.read(cx).value().trim().to_owned()),
            kinds: Some(kinds.map(str::to_owned).to_vec()),
            me_name: Some(Workspace::of(cx).me.user.name.clone()),
            limit: Some(20),
            ..Default::default()
        };
        cx.call::<RecipientSearch>(input, move |this, answer, cx| {
            if this.turn == turn {
                this.found.take(answer.map(|answer| answer.results));
                cx.notify();
            }
        });
    }

    fn take(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.found.ready().and_then(|found| found.get(at));
        let found = found.filter(|found| found.unavailable.is_none()).cloned();
        let Some(found) = found.filter(|_| !self.opening) else {
            return;
        };
        self.opening = true;
        cx.notify();
        cx.work_in(
            window,
            move |api| {
                let id = found.id.clone().unwrap_or_default();
                let room = match found.kind.as_str() {
                    "conversation" => return Ok(id),
                    "me" => api.call_value("chat.conversation.self", &json!({}))?,
                    _ => {
                        let input = json!({ "kind": "direct", "people": [id] });
                        api.call_value("chat.conversation.create", &input)?
                    }
                };
                Ok(room["id"].as_str().unwrap_or_default().to_owned())
            },
            |this, room: ows_ui::Answer<String>, window, cx| {
                this.opening = false;
                cx.notify();
                match room {
                    Ok(room) => {
                        put(&room, &this.file, cx);
                        window.close_dialog(cx);
                        open(Route::of(["chat", "c", &room]), window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                }
            },
        );
    }

    fn rows(&self, found: &[Found], cx: &mut Context<Self>) -> gpui::Div {
        let paint = cx.paint();
        let rows = found.iter().enumerate().map(|(at, found)| {
            let closed = found.unavailable.is_some() || self.opening;
            let face = match found.kind.as_str() {
                "conversation" => soft_tile("group", paint.primary, 28., cx).into_any_element(),
                _ => {
                    let id = found.account.as_deref().or(found.id.as_deref());
                    let picture = found.picture.clone();
                    person(id.unwrap_or_default(), found.name.clone(), picture, 28., cx)
                        .into_any_element()
                }
            };
            let lead = found.detail.clone();
            row()
                .id(("found", at))
                .relative()
                .h(px(44.))
                .gap(px(10.))
                .px(px(8.))
                .rounded(px(6.))
                .when(closed, |line| line.opacity(0.5))
                .when(!closed, |line| {
                    line.aria_label(found.name.clone())
                        .pressed(paint.focus_ring)
                        .hover(|line| line.bg(paint.surface_hover))
                })
                .child(face)
                .child(
                    column()
                        .min_w_0()
                        .child(div().truncate().child(ows_ui::cut::cut(found.name.clone())))
                        .children(lead.map(|lead| quiet(lead, cx).truncate())),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.take(at, window, cx)))
                .named(format!("found {}", found.name))
        });
        let rows: Vec<_> = rows.collect();
        column().children(rows)
    }
}

impl Render for Forward {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = match &self.found {
            Loaded::Waiting => waiting_rows(5).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.find(cx)), cx).into_any_element()
            }
            Loaded::Ready(found) if found.is_empty() => {
                empty("search", cx.text("copilot.forward.nobody"), None, cx).into_any_element()
            }
            Loaded::Ready(found) => {
                let found = found.clone();
                self.rows(&found, cx).into_any_element()
            }
        };
        column()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .child(input(seeks(&self.query, cx), cx))
                    .named("find-chat"),
            )
            .child(div().h(px(320.)).overflow_y_scrollbar().child(list))
    }
}
