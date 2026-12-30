//! The thread that is open beside the conversation: taking it as done, and hearing of its replies.

use crate::{
    arrange::{arranges, ask_meeting},
    timeline::Timeline,
};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, px};
use gpui_component::button::ButtonVariants;
use ows_api::chat;
use ows_ui::{
    Calls, Named, Paints, Words, Workspace,
    parts::{Worded, glyph, icon_button, row, small_button},
};

impl Timeline {
    /// What can be done with the open thread: taking it as done, and hearing of its replies.
    pub fn thread_tools(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let root = self.root.as_ref()?;
        let state = root.replies.as_ref()?;
        let ink = cx.paint().primary;
        let me = &Workspace::of(cx).me.user.id;
        let may = root.sender.id == *me || (self.room.is_space() && self.room.manages());
        let input = chat::ThreadResolveInput {
            conversation: self.room.id.clone(),
            thread: root.id.clone(),
        };
        let resolve = match &state.resolved {
            Some(_) => {
                let words = cx.text("chat.thread.resolved");
                let done = crate::marks::state(words, cx);
                Some(done.into_any_element())
            }
            None => may.then(|| {
                small_button("resolve-thread")
                    .ghost()
                    .text_color(ink)
                    .worded(cx.text("chat.thread.resolve"))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        let (input, id) = (input.clone(), input.thread.clone());
                        cx.call_in::<chat::ThreadResolve>(
                            window,
                            input,
                            move |this, answer, window, cx| {
                                this.acted(&id, answer.map(|_| ()), window, cx);
                            },
                        );
                    }))
                    .named("resolve-thread")
                    .into_any_element()
            }),
        };
        let (follows, id) = (state.following == Some(true), root.id.clone());
        let words = if follows {
            "chat.following"
        } else {
            "chat.follow"
        };
        let follow = small_button("follow-thread")
            .ghost()
            .text_color(ink)
            .icon(glyph(if follows { "star-fill" } else { "star" }))
            .worded(cx.text(words))
            .on_click(cx.listener(move |this, _, window, cx| {
                let input = chat::ThreadFollowInput {
                    conversation: this.room.id.clone(),
                    thread: id.clone(),
                    following: !follows,
                };
                let id = id.clone();
                cx.call_in::<chat::ThreadFollow>(window, input, move |this, answer, window, cx| {
                    this.acted(&id, answer.map(|_| ()), window, cx);
                });
            }))
            .named("follow-thread");
        // The words of three buttons have no room in the head of a thread.
        let arrange = arranges(&self.room).then(|| {
            let (room, thread) = (self.room.clone(), root.id.clone());
            let words = cx.text("chat.meeting.arrange");
            icon_button("arrange-in-thread", "calendar_month", words)
                .on_click(move |_, window, cx| {
                    ask_meeting(&room, Some(thread.clone()), window, cx);
                })
                .named("arrange-in-thread")
        });
        let tools = row().gap(px(4.));
        let tools = tools.children(arrange).children(resolve).child(follow);
        Some(tools.into_any_element())
    }
}
