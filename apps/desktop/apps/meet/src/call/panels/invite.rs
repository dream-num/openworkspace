//! Ring a member into this call, mail a visitor, or send the ordinary meeting link to Chat.
use super::{
    Room,
    info::{copy_link, meeting_link},
};
use crate::{
    meeting::{External, after::name_of},
    page::parts::trouble,
};
use gpui::{AppContext, Context, Div, Entity, Render, Window, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_api::chat::{
    ConversationList, ConversationListInput, MessageSend, MessageSendInput,
    conversation_list::Conversation,
};
use ows_api::rtc::{CallInvite, CallInviteInput};
use ows_client::new_id;
use ows_ui::{
    Calls, Loaded, Named, Sides, Words, Workspace,
    parts::{Waits, button, column, glyph, quiet, row, toast, toast_problem, waiting},
    pick::{People, choice_button},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Choose,
    Call,
    Email,
    Chat,
}

pub struct Invite {
    room: Entity<Room>,
    outside: Option<Entity<External>>,
    way: Way,
    member: Entity<People>,
    conversations: Loaded<Vec<Conversation>>,
    chosen: Option<String>,
    retry: Option<(String, String)>,
    busy: bool,
}

impl Invite {
    pub fn new(room: Entity<Room>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("meet.invite.member");
        let member = cx.new(|cx| People::new(hint, window, cx).members_only().one());
        cx.observe(&member, |_, _, cx| cx.notify()).detach();
        cx.observe_in(&room, window, |this, _, window, cx| {
            this.refresh(window, cx)
        })
        .detach();
        let mut invite = Self {
            room,
            member,
            outside: None,
            way: Way::Choose,
            conversations: Loaded::Waiting,
            chosen: None,
            retry: None,
            busy: false,
        };
        invite.refresh(window, cx);
        invite
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.room.read(cx);
        let Some(meeting) = room.meeting.ready().cloned() else {
            return;
        };
        let excluded = room
            .roster
            .iter()
            .flat_map(|it| &it.participants)
            .filter(|person| !matches!(person.admission.as_str(), "left" | "invited"))
            .map(|person| person.user.id.clone())
            .collect::<Vec<_>>();
        self.member
            .update(cx, |member, _| member.leave_out(excluded));
        if let Some(outside) = &self.outside {
            outside.update(cx, |outside, cx| outside.take(&meeting, cx));
        } else {
            let outside = cx.new(|cx| External::new(&meeting, window, cx));
            // The next roster or clock tick must not restore the pre-invitation guest list.
            cx.subscribe(&outside, |this, _, meeting, cx| {
                this.room
                    .update(cx, |room, cx| room.set_meeting(meeting.clone(), cx));
            })
            .detach();
            self.outside = Some(outside);
        }
        cx.notify();
    }

    fn select(&mut self, way: Way, cx: &mut Context<Self>) {
        if way == self.way || self.busy {
            return;
        }
        self.way = way;
        self.chosen = None;
        if way == Way::Chat {
            self.conversations = Loaded::Waiting;
            cx.read::<ConversationList>(
                "",
                ConversationListInput::default(),
                |this, answer, cx| {
                    this.conversations.take(answer.map(|items| {
                        items
                            .into_iter()
                            .filter_map(ows_api::OrId::whole)
                            .filter(|one| one.encrypted != Some(true))
                            .collect()
                    }));
                    cx.notify();
                },
            );
        }
        cx.notify();
    }

    fn ring(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(call) = self.room.read(cx).id().map(str::to_owned) else {
            return;
        };
        let Some(user) = self.member.read(cx).ids().pop().filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        cx.call_in::<CallInvite>(
            window,
            CallInviteInput { call, user },
            |this, answer, window, cx| {
                this.busy = false;
                match answer {
                    Ok(_) => {
                        this.member
                            .update(cx, |member, cx| member.clear(window, cx));
                        this.room.update(cx, Room::read);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(conversation) = self.chosen.clone().filter(|_| !self.busy) else {
            return;
        };
        let Some(meeting) = self.room.read(cx).meeting.ready() else {
            return;
        };
        let workspace = Workspace::of(cx);
        let link = meeting_link(&meeting.link, cx);
        if self
            .retry
            .as_ref()
            .is_none_or(|(last, _)| *last != conversation)
        {
            self.retry = Some((conversation.clone(), format!("m-{}", new_id())));
        }
        let input = MessageSendInput {
            conversation,
            text: Some(link),
            id: self.retry.as_ref().map(|(_, id)| id.clone()),
            expected_user: Some(workspace.me.user.id.clone()),
            expected_workspace: workspace.me.workspace.as_ref().map(|one| one.id.clone()),
            ..Default::default()
        };
        self.busy = true;
        cx.call_in::<MessageSend>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    this.retry = None;
                    this.chosen = None;
                    toast(cx.text("meet.invite.sent"), window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
        cx.notify();
    }

    fn chat(&self, cx: &mut Context<Self>) -> Div {
        let rooms = match &self.conversations {
            Loaded::Waiting => return waiting(cx),
            Loaded::Failed(error) => return column().child(trouble(cx.problem(error), cx)),
            Loaded::Ready(rooms) => rooms,
        };
        if rooms.is_empty() {
            return quiet(cx.text("meet.invite.empty"), cx);
        }
        let mut choices = vec![(None, cx.text("meet.invite.destination"))];
        choices.extend(
            rooms
                .iter()
                .map(|one| (Some(one.id.clone()), name_of(one, cx))),
        );
        let entity = cx.entity();
        let destination = choice_button(
            "invite-destination",
            &self.chosen,
            choices,
            move |id, _, cx| {
                entity.update(cx, |this, cx| {
                    this.chosen = id;
                    cx.notify();
                });
            },
        );
        column().gap(px(8.)).child(destination).child(
            row().relative().justify_to_end().child(
                button("send-link")
                    .primary()
                    .rounded_full()
                    .loading(self.busy)
                    .label(cx.text("meet.invite.sendLink"))
                    .waits(self.busy || self.chosen.is_none(), cx)
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .named("send-link"),
            ),
        )
    }
}

impl Render for Invite {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.way == Way::Choose {
            let ways = [
                (Way::Call, "invite-call", "call", "meet.invite.call", true),
                (
                    Way::Chat,
                    "invite-chat",
                    "comment",
                    "meet.invite.chat",
                    Workspace::of(cx).has("chat"),
                ),
                (
                    Way::Email,
                    "invite-email",
                    "mail",
                    "meet.invite.email",
                    self.outside.is_some(),
                ),
            ];
            let buttons = ways
                .into_iter()
                .filter(|(_, _, _, _, available)| *available)
                .map(|(way, id, icon, label, _)| {
                    button(id)
                        .ghost()
                        .w_full()
                        .justify_start()
                        .icon(glyph(icon).size(px(18.)))
                        .label(cx.text(label))
                        .on_click(cx.listener(move |this, _, _, cx| this.select(way, cx)))
                        .named(id)
                });
            let link = self.room.read(cx).meeting.ready().map(|meeting| {
                copy_link(meeting_link(&meeting.link, cx), cx)
                    .ghost()
                    .w_full()
                    .justify_start()
            });
            return column().gap(px(4.)).children(buttons).children(link);
        }
        let back = button("invite-back")
            .ghost()
            .justify_start()
            .icon(glyph("chevron_left").size(px(18.)))
            .label(cx.text("meet.recordingFile.back"))
            .waits(self.busy, cx)
            .on_click(cx.listener(|this, _, _, cx| this.select(Way::Choose, cx)))
            .named("invite-back");
        let body = match self.way {
            Way::Choose => unreachable!(),
            Way::Call => column().gap(px(8.)).child(self.member.clone()).child(
                row().relative().justify_to_end().child(
                    button("ring")
                        .primary()
                        .rounded_full()
                        .loading(self.busy)
                        .label(cx.text("meet.invite.ring"))
                        .waits(self.busy || self.member.read(cx).chosen().is_empty(), cx)
                        .on_click(cx.listener(|this, _, window, cx| this.ring(window, cx)))
                        .named("ring"),
                ),
            ),
            Way::Email => column().children(self.outside.clone()),
            Way::Chat => self.chat(cx),
        };
        column().gap(px(12.)).child(back).child(body)
    }
}
