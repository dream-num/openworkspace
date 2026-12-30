//! The pieces the widget is drawn with. The measures are those of the page's
//! `messages-widget.css`.

use super::{
    Messages,
    talk::{LIKE, Talk},
};
use crate::{faces::room_face, place::RoomPlace, wire::Person};
use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, ClickEvent, Context, Div, ElementId, Hsla,
    IntoElement, Role, SharedString, Stateful, Window, div, ease_out_quint, prelude::*, px,
};
use ows_ui::{
    Look, Named, Paints, Sides, When, Words,
    desk::{self, Tints, turned, u},
    open,
    parts::{row, symbol},
    people::person,
    tip::Tip,
    who::{self, Card},
};
use std::{rc::Rc, time::Duration};

/// What is said to the person is quiet, whether it waits or not; what they say is in the app's color.
#[derive(Clone, Copy)]
pub struct Inks {
    pub quiet: Hsla,
    pub hover: Hsla,
    pub own: Hsla,
    pub mark: Hsla,
}
impl Messages {
    pub fn inks(&self, cx: &App) -> Inks {
        let on = cx.paint().on_surface;
        let (quiet, hover) = if cx.global::<Look>().dark {
            (0.13, 0.19)
        } else {
            (0.06, 0.11)
        };
        let app = self.frame.color;
        Inks {
            quiet: on.opacity(quiet),
            hover: on.opacity(hover),
            own: turned(app, 9., |light, chroma| (light.min(0.5), chroma.min(0.105))),
            mark: turned(app, 7., |light, chroma| {
                (light.clamp(0.58, 0.64), chroma.min(0.14))
            }),
        }
    }
    /// Opens a conversation. The samples lead nowhere.
    pub fn opens(&self, talk: &Talk) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let room = (!self.frame.sample).then(|| talk.room.id.clone());
        move |_, window, cx| {
            if let Some(room) = &room {
                cx.stop_propagation();
                open(RoomPlace::of(room).route(), window, cx);
            }
        }
    }
}

/// How much smaller than usual the desk shows it now.
pub fn scale(window: &Window) -> f32 {
    window.rem_size() / px(16.)
}
/// The time today, and the date otherwise.
pub fn when(at: i64, cx: &App) -> SharedString {
    let clock = cx.clock();
    if clock.at(at).date() == clock.now().date() {
        clock.time(at).into()
    } else {
        clock.date(at).into()
    }
}
pub fn named_with(id: &str, name: &str, cx: &App) -> SharedString {
    cx.text_with(id, &[("name", name.into())])
}
fn shadow(down: f32, blur: f32, strong: f32) -> Vec<BoxShadow> {
    vec![desk::shade(down, blur, gpui::black().opacity(strong))]
}
/// What lies over a bubble: on the card's ground, with a fine line and a shadow.
pub fn floating(tints: &Tints) -> Div {
    div()
        .bg(tints.tile)
        .border_1()
        .border_color(tints.line)
        .shadow(shadow(3., 10., 0.18))
}

/// That something waits. `ring` sets it off from what it lies on.
pub fn dot(ring: bool, inks: &Inks, tints: &Tints, cx: &App) -> Div {
    let dot = div()
        .size(u(10.))
        .rounded_full()
        .bg(inks.mark)
        .id("dot")
        .role(Role::Image)
        .aria_label(cx.text("chat.desk.unread"));
    div()
        .flex_none()
        .when(ring, |place| place.p(u(2.)).rounded_full().bg(tints.tile))
        .child(dot)
}
/// Someone's face, square as everywhere in Chat. A press opens their card. Where the face is all of a shortcut,
/// `leads` leaves the press to that, and the card comes under the pointer alone. Nobody is behind a sample.
pub fn person_face(
    who: &Person,
    size: f32,
    leads: bool,
    tints: &Tints,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let (scale, picture) = (scale(window), who.picture.clone());
    let face = person(&who.id, who.name.clone(), picture, size * scale, cx).on_card(scale);
    if tints.sample {
        return face.plain().into_any_element();
    }
    if leads {
        return face.into_any_element();
    }
    let card = Card::person(&who.id, &who.name).picture(who.picture.clone());
    who::known("face", card, face.plain()).into_any_element()
}
/// Whom a conversation is with. Beside something said in a group, with `speaker`, it is the one who said it.
pub fn face(
    talk: &Talk,
    size: f32,
    speaker: bool,
    tints: &Tints,
    window: &Window,
    cx: &App,
) -> Div {
    whose(talk, size, (speaker, false), tints, window, cx)
}
/// The same where the face is all there is to press.
pub fn face_alone(
    talk: &Talk,
    size: f32,
    speaker: bool,
    tints: &Tints,
    window: &Window,
    cx: &App,
) -> Div {
    whose(talk, size, (speaker, true), tints, window, cx)
}
fn whose(
    talk: &Talk,
    size: f32,
    (speaker, leads): (bool, bool),
    tints: &Tints,
    window: &Window,
    cx: &App,
) -> Div {
    let group = talk.is_group();
    let one = if !group {
        talk.person.as_ref()
    } else {
        talk.by.as_ref().filter(|_| speaker)
    };
    let shown = match one {
        Some(one) => person_face(one, size, leads, tints, window, cx),
        None => room_face(&talk.room, size * scale(window), cx),
    };
    let mark = (one.is_some() && group).then(|| {
        row()
            .absolute()
            .ends_at(u(-4.))
            .bottom(u(-3.))
            .justify_center()
            .size(u(20.))
            .rounded_full()
            .bg(tints.tile)
            .text_color(tints.soft)
            .shadow(shadow(1., 4., 0.22))
            .child(symbol("group").size(u(14.)))
    });
    div()
        .relative()
        .flex_none()
        .size(u(size))
        .child(shown)
        .children(mark)
        .named(format!("chat-desk-face {}", talk.room.id))
}

/// A round button with an icon alone, as wide and as high as `size` says.
pub fn icon_act(
    id: impl Into<SharedString>,
    icon: impl IntoElement,
    label: SharedString,
    size: (f32, f32),
    off: bool,
    tints: &Tints,
    pressed: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let inks = (tints.soft, tints.fill, tints.on);
    desk::icon_act(id, icon, (label.clone(), label), off, inks, pressed)
        .w(u(size.0))
        .h(u(size.1))
        .rounded(u(size.1 / 2.))
}

/// What the person just said or gave comes in softly.
pub fn comes() -> Animation {
    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint())
}

impl Messages {
    /// What can be done with a message at once.
    pub fn acts(
        &self,
        talk: &Rc<Talk>,
        size: (f32, f32),
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !talk.waiting || talk.sealed {
            return vec![];
        }
        let (likes, marks) = (talk.clone(), talk.clone());
        let like = icon_act(
            "chat-desk-like",
            // The Mac draws it larger here than a browser does its 20.
            div().text_size(u(18.)).line_height(u(24.)).child(LIKE),
            cx.text("chat.desk.like"),
            size,
            self.busy,
            tints,
            cx.listener(move |view, _, window, cx| view.like(&likes, window, cx)),
        );
        let mark = icon_act(
            "chat-desk-mark",
            symbol("mark_chat_read").size(u(18.)),
            cx.text("chat.markAsRead"),
            size,
            self.busy,
            tints,
            cx.listener(move |view, _, window, cx| view.mark(&marks, window, cx)),
        );
        let like = (!self.frame.compact).then(|| like.into_any_element());
        like.into_iter().chain([mark.into_any_element()]).collect()
    }

    /// The words of a conversation. They lead there, or to a line to answer in where the bubble `answers`.
    pub fn bubble(
        &self,
        id: String,
        talk: &Talk,
        words: Div,
        answers: bool,
        inks: Inks,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let title = if answers {
            "chat.desk.replyTo"
        } else {
            "chat.desk.open"
        };
        let title = named_with(title, &talk.name, cx);
        let said = title.clone();
        let bubble = words
            .id(ElementId::Name(id.clone().into()))
            .aria_label(title)
            .relative()
            .max_w_full()
            .min_w_0()
            .bg(inks.quiet)
            .cursor_pointer()
            .tab_index(0)
            .hover(move |bubble| bubble.bg(inks.hover))
            .focus_visible(move |bubble| bubble.bg(inks.hover))
            .tip(said)
            .named(id);
        if !answers {
            // Its name: `words` has it.
            return bubble.role(Role::Link).on_click(self.opens(talk));
        }
        let room = talk.room.id.clone();
        let returns = self.left.1.as_ref() == Some(&room);
        bubble
            // Its name: `words` has it.
            .role(Role::Button)
            .when(returns, |bubble| bubble.track_focus(&self.left.0))
            .on_click(cx.listener(move |view, _, _, cx| {
                if !view.frame.sample {
                    view.hold(&room, cx);
                }
            }))
    }
    /// The person's thumb on the message, which was just given.
    pub fn thumb(tints: &Tints) -> impl IntoElement + use<> {
        row()
            .absolute()
            .ends_at(u(14.))
            .bottom(u(-13.))
            .justify_center()
            .w(u(30.))
            .h(u(26.))
            .rounded_full()
            .bg(tints.tile)
            .shadow(shadow(1., 5., 0.24))
            .child(LIKE)
            .with_animation("thumb-comes", comes(), |thumb, way| {
                thumb.opacity(way).bottom(u(6. * way - 19.))
            })
    }
}
