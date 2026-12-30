//! The last words of the project's chat, with a line to answer. The conversation itself is Chat's.

use gpui::{
    App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::{
    chat::{self, message_list::Message},
    projects::project_get::Project,
};
use ows_ui::{
    Calls, Loaded, Named, Off, Paints, Route, Sides, Words, Workspace,
    look::over,
    open,
    parts::{Pressed, column, icon_button, quiet, row, small_input, symbol, waiting},
    people::Collaborators,
    who::Card,
};

use crate::{
    bits::{line, place, small, soft_card, when, whose},
    goal::{Goal, Record, me},
    groups::fresh,
    overview::side_head,
    sources::{Item, Kind, Row},
};

pub struct Talk {
    goal: Entity<Goal>,
    room: Option<String>,
    messages: Loaded<Vec<Message>>,
    draft: Entity<InputState>,
    busy: bool,
    /// What was tried and did not arrive: sent again it keeps its id, so that it never stands there twice.
    tried: Option<(String, String)>,
    error: Option<SharedString>,
    _heard: [Subscription; 3],
}

/// The chat whose last words stand beside the project: the one it shares its progress in, or the only one it has.
pub fn room_of(goal: &Project, rows: &[Row]) -> Option<Item> {
    let rooms = rows.iter().filter(|row| row.kind == Kind::Conversation);
    let rooms = rooms
        .filter_map(|row| row.item.as_ref())
        .collect::<Vec<_>>();
    // Only what is shared with several people tells who they are.
    let is_shared = |room: &&&Item| !room.people.is_empty() || room.may_post;
    let chosen = goal.progress.as_ref().and_then(|one| one.room_id.as_ref());
    let chosen = chosen.and_then(|id| rooms.iter().filter(is_shared).find(|room| room.id == *id));
    let only = rooms.first().filter(|_| rooms.len() == 1).filter(is_shared);
    chosen.or(only).map(|room| (*room).clone())
}

/// What is read here: words that stay, and nothing the chat hides or takes back.
pub fn plain(message: &Message) -> bool {
    message.removed.is_none()
        && !message.unavailable.unwrap_or(false)
        && message.notice.is_none()
        && message.ephemeral.is_none()
        && message.expires_at.is_none()
}

impl Talk {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cx.new(|cx| InputState::new(window, cx));
        let heard =
            [
                cx.observe(&goal, |this, _, cx| {
                    this.follow(cx);
                    cx.notify();
                }),
                cx.follow(&["chat."], |this, cx| this.read(cx)),
                cx.subscribe_in(&draft, window, |this, _, event: &InputEvent, window, cx| {
                    match event {
                        InputEvent::PressEnter { .. } => this.send(window, cx),
                        InputEvent::Change => cx.notify(),
                        _ => {}
                    }
                }),
            ];
        let mut talk = Self {
            goal,
            room: None,
            messages: Loaded::Waiting,
            draft,
            busy: false,
            tried: None,
            error: None,
            _heard: heard,
        };
        talk.follow(cx);
        talk
    }
    fn room(&self, cx: &App) -> Option<Item> {
        let goal = self.goal.read(cx);
        room_of(&*goal.ready()?, &goal.all())
    }
    fn follow(&mut self, cx: &mut Context<Self>) {
        let room = self.room(cx).map(|room| room.id);
        if room != self.room {
            (self.room, self.messages) = (room, Loaded::Waiting);
            self.read(cx);
        }
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(room) = self.room.clone() else {
            return;
        };
        let input = chat::MessageListInput {
            conversation: room.clone(),
            limit: Some(12),
            defer_cards: Some(true),
            ..Default::default()
        };
        cx.call::<chat::MessageList>(input, move |this, answer, _| {
            if this.room.as_ref() == Some(&room) {
                this.messages.take(answer.map(|answer| {
                    let mut all = answer.messages;
                    all.retain(plain);
                    all.split_off(all.len().saturating_sub(4))
                }));
            }
        });
    }
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.read(cx).value().trim().to_owned();
        let Some(room) = self.room.clone().filter(|_| !text.is_empty() && !self.busy) else {
            return;
        };
        if self.tried.as_ref().is_none_or(|tried| tried.0 != text) {
            self.tried = Some((text.clone(), format!("m-{}", fresh())));
        }
        self.busy = true;
        self.error = None;
        let input = chat::MessageSendInput {
            conversation: room,
            text: Some(text),
            id: self.tried.as_ref().map(|tried| tried.1.clone()),
            expected_workspace: Some(self.goal.read(cx).workspace()),
            expected_user: Some(me(cx)),
            ..Default::default()
        };
        cx.call_in::<chat::MessageSend>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    this.tried = None;
                    this.draft
                        .update(cx, |draft, cx| draft.set_value("", window, cx));
                    this.read(cx);
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }
}
impl Render for Talk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let ground = over(paint.surface_tonal, 0.68, paint.surface);
        let page = soft_card(cx).bg(ground);
        let goal = self.goal.read(cx);
        let Some(record) = goal.ready().filter(|_| Workspace::of(cx).has("chat")) else {
            return div().into_any_element();
        };
        if goal.rows.ready().is_none() {
            return div().into_any_element();
        }
        let id = record.id.clone();
        let Some(room) = self.room(cx) else {
            let rows = goal.all();
            let mut rooms = rows.iter().filter(|row| row.kind == Kind::Conversation);
            let is_closed = rooms.any(|row| row.item.is_none());
            if !is_closed && !record.editable() {
                return div().into_any_element();
            }
            let words = if is_closed {
                "projects.panel.unavailable"
            } else {
                "projects.summary.chatEmpty"
            };
            let link = record.editable().then(|| {
                line(
                    "link-chat".into(),
                    symbol("chat").size(px(18.)),
                    cx.text("projects.panel.add.conversation"),
                    None,
                    Some(symbol("chevron_right").size(px(16.)).into_any_element()),
                    Some(place(&id, "communication")),
                    cx,
                )
            });
            return page
                .child(
                    side_head(cx.text("projects.summary.chat"), div(), cx)
                        .text_color(paint.on_surface),
                )
                .child(quiet(cx.text(words), cx).text_size(px(13.)))
                .children(link)
                .named("project-chat")
                .into_any_element();
        };
        let to = Route::of(["chat", "c", room.id.as_str()]);
        let people = room
            .people
            .iter()
            .map(|one| Card::person(&one.id, &one.name).picture(one.picture.clone()))
            .collect();
        let faces = Collaborators::with_list(
            "project-chat-people",
            people,
            cx.text("projects.links.team"),
            false,
            cx,
        );
        let name = row()
            .id("open-chat")
            .role(gpui::Role::Link)
            .aria_label(room.title.clone())
            .relative()
            .min_w_0()
            .gap(px(4.))
            .rounded(px(4.))
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(|name| name.text_color(paint.primary))
            .pressed(paint.focus_ring)
            .child(div().truncate().child(ows_ui::cut::cut(room.title.clone())))
            .child(symbol("chevron_right").size(px(16.)).flex_none())
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named("open-chat");
        let title = row().justify_between().gap(px(8.)).child(name).child(faces);
        let mine = me(cx);
        let body = match &self.messages {
            Loaded::Waiting => div().h(px(3.)).child(waiting(cx)),
            Loaded::Failed(_) => quiet(cx.text("projects.panel.unavailable"), cx),
            Loaded::Ready(all) if all.is_empty() => {
                quiet(cx.text("projects.summary.noMessages"), cx)
            }
            Loaded::Ready(all) => {
                let lines = all.iter().enumerate();
                let lines = lines.map(|(at, one)| draw_message(&room.id, at, one, &mine, cx));
                column().gap(px(16.)).children(lines.collect::<Vec<_>>())
            }
        };
        let is_open = record.active() && room.may_post && self.messages.ready().is_some();
        let write = is_open.then(|| {
            let hint = cx.text_with(
                "projects.summary.reply",
                &[("name", room.title.clone().into())],
            );
            self.draft
                .update(cx, |draft, cx| draft.set_placeholder(hint, window, cx));
            let none = self.draft.read(cx).value().trim().is_empty();
            let send = icon_button(
                "send-chat",
                "arrow_upward",
                cx.text("projects.summary.send"),
            )
            .primary()
            .size(px(30.))
            .rounded(px(8.))
            .disabled(none || self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .named("send-chat");
            row()
                .mt(px(8.))
                .p(px(6.))
                .gap(px(6.))
                .rounded(px(11.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .child(
                            small_input(&self.draft, cx)
                                .appearance(false)
                                .off(self.busy, cx),
                        )
                        .named("chat-words"),
                )
                .child(send)
        });
        let error = self.error.clone();
        page.child(title)
            .child(body)
            .children(write)
            .children(error.map(|error| div().text_color(paint.error).says(error)))
            .named("project-chat")
            .into_any_element()
    }
}
/// What somebody wrote, at the right where it was the person, as in Chat.
fn draw_message(room: &str, at: usize, message: &Message, me: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let sender = &message.sender;
    let is_person = sender.kind == "person";
    let is_own = is_person && sender.id == me;
    let to = Route::of(["chat", "c", room, "m", message.id.as_str()]);
    let text: SharedString = if message.text.is_empty() {
        cx.text("projects.summary.inChat")
    } else {
        message.text.clone().into()
    };
    // An app that writes has no card.
    let id = if is_person { sender.id.as_str() } else { "" };
    let who = (id, sender.name.as_str());
    let said = row()
        .gap(px(4.))
        .child(whose(("sender", at), who, sender.picture.clone(), 20., cx))
        .child(small(format!("\u{b7} {}", when(message.sent_at, cx)), false, cx).flex_none());
    let words = div()
        .id(("message", at))
        .role(gpui::Role::Link)
        .aria_label(text.clone())
        .pressed(paint.focus_ring)
        .px(px(12.))
        .py(px(10.))
        .text_size(px(13.))
        .line_height(px(21.))
        .rounded(px(14.))
        .map(|words| {
            if is_own {
                let words = words.rounded_te(px(4.));
                words.bg(paint.primary).text_color(paint.on_primary)
            } else {
                words.rounded_ts(px(4.)).bg(paint.surface).shadow_xs()
            }
        })
        .child(div().line_clamp(4).text_ellipsis().says(text))
        .on_click(move |_, window, cx| open(to.clone(), window, cx));
    let part = column()
        .max_w(relative(0.84))
        .min_w_0()
        .gap(px(6.))
        .child(said)
        .child(words)
        .when(is_own, |part| part.items_to_end());
    row().when(is_own, |line| line.justify_to_end()).child(part)
}
