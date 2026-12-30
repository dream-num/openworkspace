//! Which messages went to a program on the person's computer beside their own words (decision 0152). Each is read here
//! as it is now, so that one which was taken back is not shown again, and leads to where it stands. The page's
//! `GivenMessages.tsx`.

use crate::{
    place::RoomPlace,
    text::snippet,
    wire::{GetPost, Post},
};
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*,
    px,
};
use gpui_component::{button::ButtonVariants, scroll::ScrollableElement};
use ows_api::chat::MessageGetInput;
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, When, Words, open,
    parts::{Pressed, Worded, column, row, symbol, tiny_button, waiting},
};
use std::rc::Rc;

/// How high one of them is, and the list at most.
const LINE: f32 = 48.;
const MOST: f32 = 180.;

pub struct Given {
    room: String,
    ids: Vec<String>,
    open: bool,
    posts: Option<Vec<Option<Post>>>,
    /// The window that it stands in is higher or lower than before.
    grew: Rc<dyn Fn(&mut App)>,
}

impl Given {
    pub fn new(room: String, ids: Vec<String>, grew: Rc<dyn Fn(&mut App)>) -> Self {
        Self {
            room,
            ids,
            open: false,
            posts: None,
            grew,
        }
    }

    fn turn(&mut self, cx: &mut Context<Self>) {
        self.open = !self.open;
        if self.open {
            self.read(cx);
        }
        cx.notify();
        (self.grew.clone())(cx);
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let (room, ids) = (self.room.clone(), self.ids.clone());
        cx.work(
            move |api| {
                let post = |message: &String| {
                    let asked = MessageGetInput {
                        conversation: room.clone(),
                        message: message.clone(),
                        for_assistant: None,
                    };
                    api.call::<GetPost>(&asked).ok()
                };
                ids.iter().map(post).collect::<Vec<_>>()
            },
            |this, posts, cx| {
                this.posts = Some(posts);
                cx.notify();
            },
        );
    }

    fn line(&self, at: usize, post: Option<&Post>, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let line = column().h(px(LINE)).px(px(8.)).py(px(4.)).rounded(px(8.));
        let Some(post) = post.filter(|post| post.removed.is_none()) else {
            return line
                .justify_center()
                .text_color(paint.on_surface_variant)
                .child(div().truncate().says(cx.text("chat.secretary.givenGone")))
                .into_any_element();
        };
        let clock = cx.clock();
        let time = clock.time(post.sent_at);
        let time = match clock.at(post.sent_at).date() == clock.now().date() {
            true => time,
            false => clock.beside(&clock.date(post.sent_at), &time),
        };
        let words = match snippet(&post.text, 160) {
            words if words.is_empty() => cx.text("chat.files"),
            words => words.into(),
        };
        let place = RoomPlace::of(&post.conversation).thread(post.thread.as_deref());
        let place = place.message(&post.id).route();
        let name = post.sender.name.clone();
        line.id(("given", at))
            .relative()
            .pressed(paint.focus_ring)
            .aria_label(format!("{name}, {time}: {words}"))
            .hover(|line| line.bg(paint.state_hover))
            .on_click(move |_, window, cx| open(place.clone(), window, cx))
            .child(
                row()
                    .gap(px(6.))
                    .child(div().min_w_0().truncate().font_weight(MEDIUM).child(name))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(paint.on_surface_variant)
                            .says(time),
                    ),
            )
            .child(div().truncate().says(words.clone()))
            .named(format!("given {words}"))
            .into_any_element()
    }
}

impl Render for Given {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let icon = match self.open {
            true => "keyboard_arrow_up",
            false => "keyboard_arrow_down",
        };
        let count = [("count", self.ids.len().into())];
        let toggle = tiny_button("given")
            .ghost()
            .rounded(px(12.))
            .text_color(paint.on_surface_variant)
            .worded(cx.text_with("chat.secretary.given", &count))
            .child(symbol(icon).size(px(18.)))
            .on_click(cx.listener(|this, _, _, cx| this.turn(cx)))
            .named("given");
        let list = self.open.then(|| {
            let high = (self.ids.len() as f32 * LINE + 8.).min(MOST);
            let body = match &self.posts {
                Some(posts) => {
                    let posts = posts.iter().enumerate();
                    let lines = posts.map(|(at, post)| self.line(at, post.as_ref(), cx));
                    let lines = column().p(px(4.)).children(lines.collect::<Vec<_>>());
                    div()
                        .size_full()
                        .child(lines)
                        .overflow_y_scrollbar()
                        .into_any_element()
                }
                None => waiting(cx).into_any_element(),
            };
            div()
                .h(px(high))
                .w_full()
                .overflow_hidden()
                .rounded(px(8.))
                .bg(paint.surface_container)
                .child(body)
        });
        column()
            .gap(px(4.))
            .min_w_0()
            .child(row().ms(px(-8.)).child(toggle))
            .children(list)
    }
}
