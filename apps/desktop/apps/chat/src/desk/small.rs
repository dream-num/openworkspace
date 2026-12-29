//! The two smallest sizes: who is asking, at a glance, and the latest message with its  at the foot.

use super::{
    Messages, Said,
    draw::{comes, face, face_alone, floating, when},
    talk::Talk,
};
use crate::wire::Room;
use gpui::{
    AnimationExt, AnyElement, App, Context, Div, IntoElement, Role, SharedString, Window, div,
    prelude::*, relative,
};
use ows_ui::{
    MEDIUM, Named, Sides, Words,
    desk::{Act, act, figure_beside, note, says, u},
    parts::{column, row},
};
use std::rc::Rc;

impl Messages {
    /// Who is asking, at a glance.
    pub fn icon(&self, talk: &Rc<Talk>, window: &Window, cx: &App) -> AnyElement {
        let (tints, inks, compact) = (self.frame.tints(cx), self.inks(cx), self.frame.compact);
        let count = self.waiting();
        let faces = if compact || count == 0 { 1 } else { 3 };
        let faces = self
            .talks
            .iter()
            .filter(|talk| count == 0 || talk.waiting)
            .take(faces);
        let faces: Vec<_> = faces.collect();
        let (size, last) = (
            if compact { 48. } else { 46. },
            faces.len().saturating_sub(1),
        );
        let faces = faces.into_iter().enumerate().map(|(at, each)| {
            // The mark of a group is seen on the last face alone: the others are half covered.
            let mut each = Talk::clone(each);
            if at < last && each.by.is_some() {
                each.person = each.by.take();
                each.room = Room::default();
                each.room.0.kind = Some("direct".into());
            }
            let ring = u(-3.);
            div()
                .id(("chat-desk-face", at))
                .relative()
                .when(at > 0, |face| face.ms(u(-14.)))
                .child(
                    div()
                        .absolute()
                        .top(ring)
                        .bottom(ring)
                        .starts_at(ring)
                        .ends_at(ring)
                        .rounded(u(if each.is_group() {
                            size / 4.
                        } else {
                            size / 6.
                        } + 3.))
                        .bg(tints.tile),
                )
                .child(if compact {
                    // On the narrow desk the picture is the whole shortcut.
                    face_alone(&each, size, true, &tints, window, cx)
                } else {
                    face(&each, size, true, &tints, window, cx)
                })
        });
        let number = SharedString::from(ows_ui::money::number(count as f64, 0));
        let badge = (compact && count > 0).then(|| {
            div()
                .absolute()
                .ends_at(u(-9.))
                .top(u(-7.))
                .p(u(2.))
                .rounded_full()
                .bg(tints.tile)
                .child(
                    row()
                        .justify_center()
                        .min_w(u(22.))
                        .h(u(22.))
                        .px(u(5.))
                        .rounded_full()
                        .bg(inks.own)
                        .text_color(gpui::white())
                        .text_size(u(13.))
                        .line_height(u(18.))
                        .font_weight(MEDIUM)
                        .child(number.clone()),
                )
        });
        let words = (!compact).then(|| {
            let words = column().min_w_0().items_to_start().gap(u(4.));
            if count > 0 {
                return words
                    .child(figure_beside(number, 120., &self.frame))
                    .child(note(cx.text("chat.desk.unread"), 1, &tints));
            }
            let name = says(talk.name.clone(), 1, 14., 20.).font_weight(MEDIUM);
            words
                .child(name.max_w(u(92.)))
                .child(note(when(talk.at, cx), 1, &tints))
        });
        let label = cx.text_with(
            "chat.desk.latest",
            &[
                ("name", (&*talk.name).into()),
                ("text", (&*talk.text).into()),
                ("count", count.into()),
            ],
        );
        row()
            .id("chat-desk-open")
            .role(Role::Link)
            .aria_label(label)
            .relative()
            .flex_1()
            .min_h_0()
            .m(u(-10.))
            .rounded(u(16.))
            .justify_center()
            .gap(u(14.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(move |link| link.bg(tints.fill))
            .on_click(self.opens(talk))
            .child(row().relative().children(faces).children(badge))
            .children(words)
            .named("chat-desk-open")
            .into_any_element()
    }

    /// The latest one large, its person at the foot.
    pub fn small(
        &mut self,
        talk: &Rc<Talk>,
        said: Option<&Said>,
        held: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (tints, inks, compact) = (self.frame.tints(cx), self.inks(cx), self.frame.compact);
        let answered = said.and_then(|said| said.text.clone());
        let words = talk.words(cx);
        let long = talk.text.chars().count() > 32;
        let (lines, size, high) = match (compact, long, answered.is_some()) {
            (true, _, false) | (false, true, _) => (3, 14., 20.),
            (true, _, true) => (2, 14., 20.),
            (false, false, true) => (1, 14., 20.),
            (false, false, false) => (2, 20., 28.),
        };
        let (x, y, round, corner) = match (compact, answered.is_some()) {
            (true, _) => (13., 9., 16., 16.),
            (false, true) => (18., 8., 20., 6.),
            (false, false) => (18., 12., 20., 6.),
        };
        // The thumb hangs over the edge, and only the words are cut off.
        let shape = |words: Div| div().child(words).px(u(x)).py(u(y)).rounded(u(round));
        let bubble = shape(says(words, lines, size, high)).rounded_bs(u(corner));
        let liked = said.is_some_and(|said| said.text.is_none());
        let bubble = self
            .bubble("chat-desk-bubble".into(), talk, bubble, false, inks, cx)
            .when(liked, |bubble| bubble.child(Self::thumb(&tints)));
        let own = answered.map(|words| {
            shape(says(words, if compact { 2 } else { 1 }, 14., 20.))
                .self_to_end()
                .rounded_be(u(corner))
                .max_w_full()
                .bg(inks.own)
                .text_color(gpui::white())
                .relative()
                .with_animation("own-comes", comes(), |own, way| {
                    own.opacity(way).top(u(6. - 6. * way))
                })
        });
        let acts = (!compact && said.is_none_or(|said| said.text.is_none())).then(|| {
            let acts = self.acts(talk, (36., 32.), &tints, cx);
            // It is seen under the pointer, and with the keyboard's focus.
            let within = self.focus.contains_focused(window, cx);
            floating(&tints)
                .absolute()
                .ends_at(u(12.))
                .top(relative(1.))
                .mt(u(-16.))
                .along()
                .p(u(2.))
                .rounded_full()
                .when(!within, |pill| {
                    pill.opacity(0.)
                        .group_hover("chat-small", |pill| pill.opacity(1.))
                })
                .children(acts)
        });
        let acts = acts.filter(|_| talk.waiting && !talk.sealed);
        let writes = compact && held && said.is_none();
        let who = (!writes).then(|| {
            let name = says(talk.name.clone(), 1, if compact { 13. } else { 14. }, 20.);
            let time = (!compact).then(|| note(when(talk.at, cx), 1, &tints));
            row()
                .id("chat-desk-who")
                .role(Role::Link)
                .aria_label(talk.name.clone())
                .relative()
                .min_w_0()
                .gap(u(if compact { 7. } else { 10. }))
                .map(|who| match compact {
                    true => who.flex_1(),
                    false => who.max_w(relative(0.46)),
                })
                .cursor_pointer()
                .on_click(self.opens(talk))
                .child(face(
                    talk,
                    if compact { 36. } else { 44. },
                    true,
                    &tints,
                    window,
                    cx,
                ))
                .child(
                    column()
                        .min_w_0()
                        .child(name.font_weight(MEDIUM))
                        .children(time),
                )
                .named("chat-desk-who")
        });
        let field = if !talk.answerable {
            None
        } else if !compact || writes {
            Some(self.line_for(talk, writes, window, cx).into_any_element())
        } else {
            let room = talk.room.id.clone();
            said.is_none().then(|| {
                let reply = cx.text("chat.desk.reply");
                act("chat-desk-reply", reply, Act::Tonal, &self.frame, &tints)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if !view.frame.sample {
                            view.hold(&room, cx);
                        }
                    }))
                    .into_any_element()
            })
        };
        column()
            .group("chat-small")
            .flex_1()
            .min_h_0()
            .justify_between()
            .child(
                column()
                    .relative()
                    .min_w_0()
                    .items_to_start()
                    .gap(u(8.))
                    .child(bubble)
                    .children(own)
                    .children(acts),
            )
            .child(
                row()
                    .flex_none()
                    .min_w_0()
                    .gap(u(if compact { 6. } else { 12. }))
                    .justify_between()
                    .children(who)
                    .children(field),
            )
            .into_any_element()
    }
}
