//! A glance at the newest unread conversations. Only opening one goes to the chat and can mark it read.
use crate::{
    faces::room_face,
    marks,
    place::RoomPlace,
    wire::{ListRooms, Room},
};
use gpui::{
    App, Context, FocusHandle, IntoElement, Render, Role, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::{button::ButtonVariants, scroll::ScrollableElement};
use ows_api::chat::ConversationListInput;
use ows_ui::{
    Calls, Named, Paints, Route, Words, Workspace,
    cut::cut,
    parts::{Pressed, Worded, column, glyph, quiet, row, small_button, tiny_icon_button},
};
use std::cmp::Reverse;

const ROW: f32 = 40.;
const LIMIT: usize = 6;

pub struct UnreadPanel {
    rooms: Option<Vec<Room>>,
    failed: bool,
    loading: bool,
    again: bool,
    focus: FocusHandle,
    choose: fn(Option<Route>, &Window, &mut App),
    _live: Subscription,
}

fn recent(rooms: &mut Vec<Room>) {
    rooms
        .retain(|room| !room.muted() && room.is_unread() && room.notify.as_deref() != Some("none"));
    rooms.sort_by_key(|room| Reverse(room.last_at()));
    rooms.truncate(LIMIT);
}

impl UnreadPanel {
    pub fn new(choose: fn(Option<Route>, &Window, &mut App), cx: &mut Context<Self>) -> Self {
        let mut panel = Self {
            rooms: None,
            failed: false,
            loading: false,
            again: false,
            focus: cx.focus_handle(),
            choose,
            _live: cx.follow(&["chat."], Self::refresh),
        };
        panel.refresh(cx);
        panel
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        // A busy room may change again before the first answer. Keep at most one request in flight.
        if self.loading {
            self.again = true;
            return;
        }
        self.loading = true;
        let input = ConversationListInput {
            unread: Some(true),
            limit: Some(30),
            ..Default::default()
        };
        cx.call::<ListRooms>(input, move |this, answer, cx| {
            this.loading = false;
            this.failed = answer.is_err();
            let mut rooms = answer.unwrap_or_default();
            rooms.retain(|room| room.paused_until(cx).is_none());
            recent(&mut rooms);
            this.rooms = Some(rooms);
            if std::mem::take(&mut this.again) {
                this.refresh(cx);
            }
            cx.notify();
        });
    }

    pub fn height(&self) -> Option<f32> {
        self.rooms
            .as_ref()
            .map(|rooms| 58. + ROW * rooms.len().max(1) as f32)
    }

    pub fn attach(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                (this.choose)(None, window, cx);
            }
        })
        .detach();
    }
}

impl Render for UnreadPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let choose = self.choose;
        let head = row()
            .flex_none()
            .h(px(40.))
            .px(px(4.))
            .gap(px(6.))
            .child(
                small_button("chat")
                    .ghost()
                    .icon(glyph("chat"))
                    .worded(cx.text("chat.name"))
                    .on_click(move |_, window, cx| choose(Some(Route::of(["chat"])), window, cx)),
            )
            .child(quiet(cx.text("chat.unread"), cx).flex_1())
            .child(
                tiny_icon_button("dismiss", "close", cx.text("chat.dismiss"))
                    .on_click(move |_, window, cx| choose(None, window, cx)),
            );
        let mut list = column().min_h_0().flex_1();
        if Workspace::try_of(cx).is_some() {
            if self.failed {
                list = list.child(
                    small_button("retry")
                        .ghost()
                        .worded(cx.text("chat.retry"))
                        .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                );
            } else if let Some(rooms) = &self.rooms {
                if rooms.is_empty() {
                    list = list.child(quiet(cx.text("chat.allRead"), cx).p(px(10.)));
                }
                for room in rooms {
                    let name = room.name(cx);
                    let route = RoomPlace::of(&room.id).route();
                    let (count, label) = if room.unread > 0 {
                        (room.unread, "chat.unreadMessages")
                    } else {
                        (room.thread_unread, "chat.unreadThreads")
                    };
                    let unread = cx.text_with(label, &[("count", count.into())]);
                    let badge = marks::named(&room.id, count, room.mentions, cx)
                        .or_else(|| marks::new(count, cx).map(IntoElement::into_any_element));
                    list = list.child(
                        row()
                            .id(SharedString::from(room.id.clone()))
                            .h(px(ROW))
                            .flex_none()
                            .gap(px(10.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("{name} {unread}")))
                            .pressed(paint.focus_ring)
                            .hover(|row| row.bg(paint.surface_container))
                            .child(room_face(room, 26., cx))
                            .child(div().flex_1().min_w_0().truncate().child(cut(name)))
                            .children(badge)
                            .on_click(move |_, window, cx| choose(Some(route.clone()), window, cx))
                            .relative()
                            .named(format!("unread {}", room.id)),
                    );
                }
            }
        }
        column()
            .id("unread-chats")
            .track_focus(&self.focus)
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    choose(None, window, cx);
                }
            })
            .size_full()
            .p(px(8.))
            .rounded(px(12.))
            .border_1()
            .bg(paint.surface)
            .border_color(paint.outline_variant)
            .text_color(paint.on_surface)
            .text_size(px(14.))
            .child(head)
            .child(list.overflow_y_scrollbar())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::chat::conversation_list::Conversation;

    #[test]
    fn newest_unread_first_including_threads_and_leaving_out_quiet_rooms() {
        let mut rooms: Vec<_> = (0..12)
            .map(|id| {
                Room(Conversation {
                    id: id.to_string(),
                    unread: i64::from(id <= 9),
                    thread_unread: i64::from(id == 10),
                    muted: Some(id == 9),
                    notify: (id == 7).then(|| "none".into()),
                    last_activity_at: Some(id),
                    ..Default::default()
                })
            })
            .collect();
        recent(&mut rooms);
        let ids = rooms
            .iter()
            .map(|room| room.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["10", "8", "6", "5", "4", "3"]);
    }
}
