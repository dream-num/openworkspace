//! The middle size: a row of people, each under what they said, and one of them answered in place.

use super::{
    Messages, Said,
    draw::{comes, dot, face, floating, icon_act, named_with, when},
    talk::Talk,
};
use gpui::{
    AnimationExt, AnyElement, Context, Div, IntoElement, Pixels, Role, SharedString, Window, div,
    prelude::*, relative,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    MEDIUM, Named, Words,
    desk::{note, says, u},
    parts::{column, row, symbol},
};
use std::rc::Rc;

/// How wide a text is on one line, and how wide a place of at most `most` has to be for its lines to be about as long,
/// as the page balances them. Without that many lines it is not balanced. All are pixels of the screen.
fn balanced(
    text: &SharedString,
    size: Pixels,
    most: Pixels,
    lines: usize,
    window: &Window,
) -> (Pixels, Pixels) {
    let runs = [window.text_style().to_run(text.len())];
    let system = window.text_system();
    let whole = system.shape_line(text.clone(), size, &runs, None).width;
    let count = |wide: Pixels| {
        let shaped = system.shape_text(text.clone(), size, &runs, Some(wide), None);
        shaped.map_or(0, |shaped| {
            let lines = shaped.iter().map(|line| line.wrap_boundaries().len() + 1);
            lines.sum::<usize>()
        })
    };
    let needs = count(most);
    if needs < 2 || needs > lines {
        return (whole, most);
    }
    let (mut least, mut enough) = (most * 0.4, most);
    for _ in 0..8 {
        let middle = (least + enough) / 2.;
        if count(middle) > needs {
            least = middle;
        } else {
            enough = middle;
        }
    }
    (whole, enough.ceil())
}

impl Messages {
    /// A row of people, each under what they said.
    pub fn row(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let compact = self.frame.compact;
        let talks: Vec<_> = self
            .talks
            .iter()
            .take(if compact { 3 } else { 5 })
            .collect();
        let (gap, count) = (if compact { 8. } else { 14. }, talks.len() as f32);
        let wide = (self.frame.room().0 - gap * (count - 1.)) / count;
        let talks: Vec<_> = talks
            .into_iter()
            .enumerate()
            .map(|(at, talk)| self.stand(at, talk, wide, window, cx))
            .collect();
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(u(gap))
            .children(talks)
            .into_any_element()
    }
    fn stand(
        &self,
        at: usize,
        talk: &Rc<Talk>,
        wide: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (tints, inks, compact) = (self.frame.tints(cx), self.inks(cx), self.frame.compact);
        let words = talk.words(cx);
        let (x, y, round, size, high) = match compact {
            true => (8., 6., 14., 13., 18.),
            false => (12., 8., 16., 14., 20.),
        };
        // The space at the end of a line counts here, and does not on the page.
        let (place, over) = (wide.min(260.), 4.);
        let (most, to) = (place - 2. * x + over, window.rem_size() / 16.);
        let (whole, even) = balanced(&words, to * size, to * most, 3, window);
        let whole = (whole / to + 2. * x + 1.).min(place);
        let group = SharedString::from(format!("chat-stand-{at}"));
        let words = says(words, 3, size, high)
            .w(even)
            .mx(u(-over / 2.))
            .flex_none()
            .text_center();
        // As wide as its words, but no more than its place, as it is there when they break.
        let words = row()
            .justify_center()
            .px(u(x))
            .py(u(y))
            .rounded(u(round))
            .w(u(if compact {
                whole
            } else {
                whole.max(place.min(92.))
            }))
            .child(words);
        let bubble = format!("chat-desk-bubble-{at}");
        let bubble = self.bubble(bubble, talk, words, talk.answerable, inks, cx);
        let dot = talk.waiting.then(|| {
            dot(true, &inks, &tints, cx)
                .absolute()
                .right(u(-3.))
                .top(u(-2.))
        });
        let loud = talk.waiting;
        let on = SharedString::from(format!("chat-under-{at}"));
        let name = says(talk.name.clone(), 1, 13., 18.)
            .id("name")
            .max_w_full()
            .group_hover(on.clone(), |name| name.underline())
            .when(loud, |name| name.font_weight(MEDIUM))
            .when(!loud, |name| name.text_color(tints.soft));
        let title = named_with("chat.desk.open", &talk.name, cx);
        let under = column()
            .id(("chat-desk-under", at))
            .group(on)
            .role(Role::Link)
            .aria_label(title.clone())
            .relative()
            .max_w_full()
            .min_w_0()
            .items_center()
            .gap(u(if compact { 5. } else { 6. }))
            .cursor_pointer()
            .tab_index(0)
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .on_click(self.opens(talk))
            .child(
                face(
                    talk,
                    if compact { 38. } else { 46. },
                    true,
                    &tints,
                    window,
                    cx,
                )
                .children(dot),
            )
            .child(name)
            .named(format!("chat-desk-under-{at}"));
        let tick = (talk.waiting && !compact).then(|| {
            let marks = talk.clone();
            let id = format!("chat-desk-tick-{at}");
            let focus = window.use_keyed_state(SharedString::from(id.clone()), cx, |_, cx| {
                cx.focus_handle()
            });
            let focus = focus.read(cx).clone();
            let tick = icon_act(
                id,
                symbol("mark_chat_read").size(u(18.)),
                named_with("chat.desk.markOne", &talk.name, cx),
                (32., 32.),
                self.busy,
                &tints,
                cx.listener(move |view, _, window, cx| view.mark(&marks, window, cx)),
            );
            floating(&tints)
                .absolute()
                .bottom(u(26.))
                .right(relative(0.5))
                .mr(u(-52.))
                .rounded_full()
                .when(!focus.is_focused(window), |tick| {
                    tick.opacity(0.)
                        .group_hover(group.clone(), |tick| tick.opacity(1.))
                })
                .child(tick.track_focus(&focus).text_color(tints.ink))
        });
        column()
            .group(group)
            .relative()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(u(if compact { 12. } else { 10. }))
            .child(bubble)
            .child(under)
            .children(tick)
    }

    /// One of them, answered in place.
    pub fn answer(
        &mut self,
        talk: &Rc<Talk>,
        said: Option<&Said>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (tints, inks, compact) = (self.frame.tints(cx), self.inks(cx), self.frame.compact);
        let answered = said.and_then(|said| said.text.clone());
        let (size, high) = if compact || answered.is_some() {
            (14., 20.)
        } else {
            (20., 28.)
        };
        let (x, y) = match (compact, answered.is_some()) {
            (true, _) => (14., 9.),
            (false, true) => (18., 8.),
            (false, false) => (18., 12.),
        };
        let shape = |words: Div| {
            let place = div().child(words).px(u(x)).py(u(y));
            place.rounded(u(20.)).max_w_full()
        };
        let lines = if answered.is_some() { 1 } else { 2 };
        let bubble = shape(says(talk.words(cx), lines, size, high)).rounded_tl(u(6.));
        let liked = said.is_some_and(|said| said.text.is_none());
        let bubble = self
            .bubble("chat-desk-bubble".into(), talk, bubble, false, inks, cx)
            .when(liked, |bubble| bubble.child(Self::thumb(&tints)));
        let own = answered.map(|words| {
            shape(says(words, 1, 14., 20.))
                .self_end()
                .rounded_br(u(6.))
                .bg(inks.own)
                .text_color(gpui::white())
                .relative()
                .with_animation("own-comes", comes(), |own, way| {
                    own.opacity(way).top(u(6. - 6. * way))
                })
        });
        let name = says(
            talk.name.clone(),
            1,
            if compact { 13. } else { 14. },
            if compact { 18. } else { 20. },
        );
        let with = column()
            .id("chat-desk-who")
            .role(Role::Link)
            .aria_label(named_with("chat.desk.open", &talk.name, cx))
            .relative()
            .flex_none()
            .w(u(if compact { 64. } else { 116. }))
            .items_center()
            .justify_center()
            .gap(u(if compact { 0. } else { 2. }))
            .cursor_pointer()
            .on_click(self.opens(talk))
            .child(
                face(
                    talk,
                    if compact { 40. } else { 64. },
                    true,
                    &tints,
                    window,
                    cx,
                )
                .mb(u(if compact { 4. } else { 8. })),
            )
            .child(
                name.max_w_full()
                    .when(!compact, |name| name.font_weight(MEDIUM)),
            )
            .child(note(when(talk.at, cx), 1, &tints))
            .named("chat-desk-who");
        let top = column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .items_start()
            .justify_center()
            .gap(u(8.))
            .child(bubble)
            .children(own);
        let room = talk.room.id.clone();
        let line = self.line_for(talk, true, window, cx);
        let acts = if said.is_none() {
            self.acts(talk, (40., 40.), &tints, cx)
        } else {
            vec![]
        };
        let back = icon_act(
            "chat-desk-back",
            symbol("close").size(u(18.)),
            cx.text("chat.desk.back"),
            (40., 40.),
            false,
            &tints,
            cx.listener(move |view, _, window, cx| view.leave(Some(&room), window, cx)),
        );
        let foot = row()
            .flex_none()
            .min_w_0()
            .gap(u(4.))
            .child(line)
            .children(acts)
            .child(back);
        if compact {
            let above = div().flex().flex_1().min_h_0().gap(u(14.));
            return column()
                .flex_1()
                .min_h_0()
                .gap(u(8.))
                .child(above.child(with).child(top))
                .child(foot)
                .into_any_element();
        }
        let right = column()
            .flex_1()
            .min_w_0()
            .gap(u(10.))
            .child(top)
            .child(foot);
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(u(20.))
            .child(with)
            .child(right)
            .into_any_element()
    }
}
