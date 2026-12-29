//! Times an agent found for a meeting, as a card in the conversation.

use crate::{
    frame::{NARROW, card_of, foot, quiet_action},
    kinds::{from_to, within},
    timeline::Timeline,
    wire::Post,
};
use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::chat;
use ows_ui::{
    Calls, Named, Paints, Sides, Words, Workspace,
    checkbox::Checkbox,
    open_link,
    parts::{Waits, Worded, chip, column, glyph, quiet, row, small_button},
    pick::choice_button,
    tip::Tip,
};

const ROLES: [&str; 3] = ["viewer", "commenter", "editor"];

/// What becomes of the minutes of a meeting that is confirmed.
#[derive(Clone)]
pub struct Minutes {
    /// Someone looks at them before the space gets them.
    reviewed: bool,
    /// What the space may do with them.
    role: String,
}

impl Timeline {
    fn minutes_of(&self, meeting: &chat::message_get::MeetingProposal) -> Minutes {
        let chosen = self.minutes.get(&meeting.id).cloned();
        chosen.unwrap_or_else(|| Minutes {
            reviewed: meeting.review_minutes_first != Some(false),
            role: meeting.minutes_share.clone().unwrap_or(ROLES[0].into()),
        })
    }

    /// What the one who asked says of the minutes before a time is confirmed.
    fn choose_minutes(
        &self,
        meeting: &chat::message_get::MeetingProposal,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.minutes_of(meeting);
        let (id, before) = (meeting.id.clone(), now.clone());
        let review = Checkbox::new(SharedString::from(format!("review {id}")))
            .checked(now.reviewed)
            .disabled(busy)
            .label(cx.text("chat.meeting.reviewMinutes"))
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                let reviewed = *on;
                let role = before.role.clone();
                this.minutes.insert(id.clone(), Minutes { reviewed, role });
                cx.notify();
            }));
        let roles = ROLES.map(|role| (role.to_owned(), cx.text(&format!("chat.shared.{role}"))));
        let (view, id, reviewed) = (cx.entity(), meeting.id.clone(), now.reviewed);
        let share = choice_button(
            format!("minutes-access {id}"),
            &now.role,
            roles.into(),
            move |role, _, cx| {
                view.update(cx, |this, cx| {
                    this.minutes.insert(id.clone(), Minutes { reviewed, role });
                    cx.notify();
                });
            },
        );
        row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(cx.paint().outline_variant)
            .child(div().relative().child(review).named("review-minutes"))
            .child(
                row()
                    .relative()
                    .gap(px(8.))
                    .child(quiet(cx.text("chat.meeting.minutesAccess"), cx))
                    .child(share)
                    .named("minutes-access"),
            )
            .into_any_element()
    }

    /// Times an agent found for a meeting: everybody says which suit, and the one who asked takes one.
    pub fn proposal(
        &self,
        post: &Post,
        meeting: &chat::message_get::MeetingProposal,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let me = &Workspace::of(cx).me.user.id;
        let runs = meeting.state == "proposed";
        let asker = meeting.asked_by == *me;
        let busy = self.busy.contains(&post.id);
        let minutes = self.minutes_of(meeting);
        let slots = meeting.slots.iter().map(|slot| {
            let voted = slot.votes.contains(me);
            let chosen = meeting.chosen_slot == Some(slot.index);
            let names: Vec<_> = slot
                .votes
                .iter()
                .map(|id| self.room.name_of_all(id, cx))
                .collect();
            let count = i64::try_from(names.len()).unwrap_or(0);
            let mut votes = cx
                .text_with("chat.meeting.votes", &[("count", count.into())])
                .to_string();
            if !names.is_empty() {
                votes = format!("{votes} \u{b7} {}", names.join(", "));
            }
            let time = from_to(Some(&slot.start), Some(&slot.end), cx).unwrap_or_default();
            let (id, slot_now, meeting_now) = (post.id.clone(), slot.index, meeting.id.clone());
            let minutes = minutes.clone();
            let vote = runs.then(|| {
                let label = if voted {
                    "chat.meeting.voted"
                } else {
                    "chat.meeting.vote"
                };
                let (id, meeting) = (id.clone(), meeting_now.clone());
                quiet_action(format!("vote {id} {slot_now}"), cx.text(label), cx)
                    .when(voted, |vote| {
                        let ground = cx.paint().surface_container;
                        vote.icon(glyph("check")).bg(ground)
                    })
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let input = chat::MeetingVoteInput {
                            conversation: this.room.id.clone(),
                            meeting: meeting.clone(),
                            slot: slot_now,
                            vote: Some(!voted),
                        };
                        let id = id.clone();
                        this.begins(&id, cx);
                        cx.call_in::<chat::MeetingVote>(
                            window,
                            input,
                            move |this, answer, window, cx| {
                                this.acted(&id, answer.map(|_| ()), window, cx);
                            },
                        );
                    }))
                    .named(format!("vote-slot {slot_now}"))
            });
            let confirm = (runs && asker).then(|| {
                small_button(SharedString::from(format!("confirm {id} {slot_now}")))
                    .primary()
                    .worded(cx.text("chat.meeting.confirm"))
                    .waits(busy, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let input = chat::MeetingConfirmInput {
                            conversation: this.room.id.clone(),
                            meeting: meeting_now.clone(),
                            slot: slot_now,
                            minutes_share: Some(minutes.role.clone()),
                            review_minutes_first: Some(minutes.reviewed),
                            ..Default::default()
                        };
                        let id = id.clone();
                        this.begins(&id, cx);
                        cx.call_in::<chat::MeetingConfirm>(
                            window,
                            input,
                            move |this, answer, window, cx| {
                                this.acted(&id, answer.map(|_| ()), window, cx);
                            },
                        );
                    }))
                    .named(format!("confirm-slot {slot_now}"))
            });
            let taken =
                chosen.then(|| chip(cx.text("chat.meeting.chosen"), paint.surface, paint.primary));
            row()
                .flex_wrap()
                .gap(px(8.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .border_1()
                .map(|slot| match chosen {
                    true => slot.border_color(paint.primary).bg(paint.primary_container),
                    false => slot
                        .border_color(paint.outline_variant)
                        .bg(paint.surface_container),
                })
                .child(
                    column()
                        .flex_1()
                        .min_w(px(160.))
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(ows_ui::MEDIUM)
                                .says(time),
                        )
                        .child(quiet(votes, cx)),
                )
                .children(vote)
                .children(confirm)
                .children(taken)
        });
        let slots: Vec<_> = slots.collect();
        let choice = (runs && asker).then(|| self.choose_minutes(meeting, busy, cx));
        let about = cx.text_with(
            "chat.meeting.durationOption",
            &[("minutes", meeting.duration_minutes.into())],
        );
        let state = cx.text(&format!("chat.meeting.state.{}", meeting.state));
        let taken = meeting.chosen_slot.filter(|_| !runs);
        let taken = taken.and_then(|at| meeting.slots.iter().find(|slot| slot.index == at));
        let end = taken.map(|slot| self.taken(post, meeting, slot, cx));
        let about = Some(quiet(about, cx).into_any_element());
        let sign = ("videocam", cx.paint().on_surface_variant);
        card_of(sign, &meeting.title, about, Some(state), cx)
            .w(px(NARROW))
            .children((!meeting.agenda.is_empty()).then(|| quiet(meeting.agenda.clone(), cx)))
            .child(column().gap(px(6.)).children(slots))
            .children(choice)
            .children(self.refusal(&post.id, cx))
            .children(end)
            .named(format!("proposal {}", meeting.title))
            .into_any_element()
    }
    /// The time that was taken, and the way into the meeting.
    fn taken(
        &self,
        post: &Post,
        meeting: &chat::message_get::MeetingProposal,
        slot: &chat::message_get::Slot,
        cx: &mut Context<Self>,
    ) -> Div {
        let time = from_to(Some(&slot.start), Some(&slot.end), cx).unwrap_or_default();
        let meets = Workspace::of(cx).has("meet");
        let join = meeting.meet_link.clone().map(|link| {
            let link = within(link);
            small_button(SharedString::from(format!("join {}", post.id)))
                .secondary()
                .icon(glyph("videocam"))
                .worded(cx.text("chat.join"))
                .disabled(!meets)
                .when(!meets, |join| join.tip(cx.text("chat.meetingWaits")))
                .on_click(move |_, window, cx| open_link(&link, window, cx))
                .named("join-meeting")
        });
        let time = div()
            .text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .says(time);
        foot(time, row().children(join), cx)
    }
}
