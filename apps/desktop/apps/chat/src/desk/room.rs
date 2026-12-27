//! A conversation, carried on here: its latest messages, the other conversations as faces or as a list, and the files
//! that came with it.

use super::{
    Messages, Said,
    draw::{Inks, dot, face, face_alone, named_with, person_face, scale, when},
    files::{follows, shared},
    talk::{Line, Talk, whole},
};
use crate::resource;
use gpui::{
    AnyElement, App, Context, Div, IntoElement, Role, SharedString, Window, div, prelude::*,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Named, Words,
    desk::{Act, Size, Tints, act, head, note, says, u},
    open_link,
    parts::{column, row},
};
use std::rc::Rc;

/// The list of conversations beside this one, and the space between the parts.
const LIST: f32 = 284.;
const APART: f32 = 28.;
/// How much of its place a bubble takes at most.
const BUBBLE: f32 = 0.78;
const BUBBLE_COMPACT: f32 = 0.86;
/// The corner a bubble has where the one who speaks stands.
const CORNER: f32 = 6.;

impl Messages {
    pub fn room(
        &mut self,
        talk: &Rc<Talk>,
        said: Option<&Said>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.look_at(talk, cx);
        // Whom the person reads or writes to stays, whoever writes meanwhile.
        if self.front.is_none() && self.focus.contains_focused(window, cx) {
            self.front = Some(talk.room.id.clone());
        }
        let (tints, inks, compact) = (self.frame.tints(cx), self.inks(cx), self.frame.compact);
        let large = self.frame.size == Size::Large;
        let beside = !large && self.frame.columns == 6;
        let across = !large && !beside;
        let wide = self.is_wide();
        let lines = self.lines(talk, said, cx);
        let shared = if wide { shared(&lines) } else { vec![] };
        let files = wide && (!shared.is_empty() || self.frame.sample);
        let files_wide = if across { 200. } else { 186. };

        let others: Vec<_> = self.talks.to_vec();
        let faces = |faces: Vec<Rc<Talk>>,
                     size: f32,
                     view: &Self,
                     window: &Window,
                     cx: &mut Context<Self>| {
            let faces = faces.into_iter().enumerate();
            let faces = faces.map(|(at, each)| {
                let on = across && each.room.id == talk.room.id;
                view.other(at, &each, size, on, window, cx)
                    .into_any_element()
            });
            faces.collect::<Vec<_>>()
        };
        let rest = || {
            others
                .iter()
                .filter(|each| each.room.id != talk.room.id)
                .cloned()
        };
        let gap = u(if compact { 2. } else { 8. });
        let row_above = across.then(|| {
            let all = others.iter().take(if compact { 6 } else { 9 }).cloned();
            let faces = faces(
                all.collect(),
                if compact { 42. } else { 48. },
                self,
                window,
                cx,
            );
            row()
                .flex_none()
                .gap(gap)
                .when(compact, |row| row.justify_between())
                .children(faces)
        });
        let turn_to = large.then(|| {
            let rest = rest().take(if compact { 3 } else { 6 });
            let faces = faces(rest.collect(), 36., self, window, cx);
            row().flex_none().gap(gap).children(faces)
        });
        let who_face = (!across).then(|| {
            let size = if compact { 40. } else { 44. };
            face(talk, size, false, &tints, window, cx)
        });
        let top = row()
            .flex_none()
            .min_w_0()
            .justify_between()
            .gap(u(if compact { 10. } else { 16. }))
            .child(
                row()
                    .id("chat-desk-who")
                    .role(Role::Link)
                    .aria_label(named_with("chat.desk.open", &talk.name, cx))
                    .relative()
                    .min_w_0()
                    .gap(u(10.))
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |who| who.rounded(u(12.)).bg(tints.fill))
                    .on_click(self.opens(talk))
                    .children(who_face)
                    .child(
                        column()
                            .min_w_0()
                            .child(head(talk.name.clone()))
                            .child(note(when(talk.at, cx), 1, &tints)),
                    )
                    .named("chat-desk-who"),
            )
            .children(turn_to);

        // Only whole messages are shown. How high they are follows from their words.
        let acts = self.acts(talk, (40., 40.), &tints, cx);
        let (room_wide, room_high) = self.frame.room();
        let list = room_wide
            - if beside { LIST + APART } else { 0. }
            - if files { files_wide + APART } else { 0. };
        let gap = if compact { 10. } else { 14. };
        let foot_high = if talk.answerable || !acts.is_empty() {
            40.
        } else {
            36.
        };
        let face_high: f32 = if compact { 40. } else { 44. };
        let above = match (across, compact) {
            (true, false) => 38. + 56. + gap,
            (true, true) => 38. + 50. + gap,
            // The faces to turn to are 36 high, with 4 around them.
            _ if large && others.len() > 1 => face_high.max(44.),
            _ => face_high,
        };
        let high = room_high - above - foot_high - 2. * gap;
        let lines = self.exchange(talk, &lines, (list, high), (&tints, inks), window, cx);

        let foot = row().flex_none().min_w_0().gap(u(4.));
        let foot = if talk.answerable {
            foot.child(self.line_for(talk, false, window, cx))
        } else {
            let words = cx.text("chat.desk.openChat");
            let opens = act("chat-desk-open", words, Act::Tonal, &self.frame, &tints);
            foot.child(opens.on_click(self.opens(talk)))
        };
        let foot = foot.children(acts);

        let main = column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(u(gap))
            .child(top)
            .child(lines)
            .child(foot);
        let files = files.then(|| self.files(&shared, files_wide, inks, &tints, window, cx));
        let main = div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(u(APART))
            .children(beside.then(|| self.list(talk, (&tints, inks), window, cx)))
            .child(main)
            .children(files);
        let room = talk.room.id.clone();
        column()
            .id("chat-desk-room")
            .flex_1()
            .min_h_0()
            .gap(u(gap))
            .on_hover(cx.listener(move |view, inside: &bool, _, _| {
                if *inside && view.front.is_none() {
                    view.front = Some(room.clone());
                }
            }))
            .children(row_above)
            .child(main)
            .into_any_element()
    }

    /// Another conversation, as a face to turn to.
    fn other(
        &self,
        at: usize,
        talk: &Rc<Talk>,
        size: f32,
        on: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (tints, inks) = (self.frame.tints(cx), self.inks(cx));
        let label = if talk.waiting {
            "chat.desk.showNew"
        } else {
            "chat.desk.show"
        };
        let (name, room) = (talk.name.clone(), talk.room.id.clone());
        let dot = talk
            .waiting
            .then(|| dot(true, &inks, &tints, cx).absolute().right_0().top_0());
        div()
            .id(("chat-desk-other", at))
            .role(Role::Button)
            .aria_label(named_with(label, &talk.name, cx))
            .aria_selected(on)
            .relative()
            .flex_none()
            .p(u(4.))
            .rounded(u(16.))
            .when(on, |face| face.bg(tints.press))
            .cursor_pointer()
            .tab_index(0)
            .hover(move |face| face.bg(tints.fill))
            .focus_visible(move |face| face.bg(tints.press))
            // One person is told by their card, a room by its name.
            .when(talk.is_group() || talk.person.is_none(), |face| {
                face.tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            })
            .on_click(cx.listener(move |view, _, _, cx| view.turn_to(&room, cx)))
            .child(face_alone(talk, size, false, &tints, window, cx))
            .children(dot)
            .named(format!("chat-desk-other-{at}"))
    }
    fn turn_to(&mut self, room: &str, cx: &mut Context<Self>) {
        self.hold(room, cx);
    }
    /// The conversations as a list, on the widest desk.
    fn list(
        &self,
        talk: &Talk,
        (tints, inks): (&Tints, Inks),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = self.talks.iter().take(6).enumerate().map(|(at, each)| {
            let (on, room) = (each.room.id == talk.room.id, each.room.id.clone());
            let tints = *tints;
            let words = column()
                .flex_1()
                .min_w_0()
                .child(head(each.name.clone()))
                .child(note(each.words(cx), 1, &tints));
            let end = if each.waiting {
                dot(false, &inks, &tints, cx).into_any_element()
            } else {
                let time = note(when(each.at, cx), 1, &tints);
                time.flex_none().into_any_element()
            };
            row()
                .id(("chat-desk-list", at))
                .role(Role::Button)
                .aria_label(each.name.clone())
                .aria_selected(on)
                .relative()
                .h(u(60.))
                .min_h_0()
                .flex_shrink(1.)
                .gap(u(12.))
                .pl(u(10.))
                .pr(u(12.))
                .rounded(u(16.))
                .when(on, |row| row.bg(tints.fill))
                .cursor_pointer()
                .tab_index(0)
                .hover(move |row| row.bg(tints.fill))
                .focus_visible(move |row| row.bg(tints.press))
                .on_click(cx.listener(move |view, _, _, cx| view.turn_to(&room, cx)))
                .child(face(each, 40., false, &tints, window, cx))
                .child(words)
                .child(end)
                .named(format!("chat-desk-list-{at}"))
        });
        let rows: Vec<_> = rows.collect();
        column()
            .flex_none()
            .w(u(LIST))
            .min_h_0()
            .gap(u(2.))
            .children(rows)
    }

    /// The latest messages from the foot upwards, as many as there is room for. `place` is how large that is.
    fn exchange(
        &self,
        talk: &Talk,
        lines: &[Line],
        place: (f32, f32),
        (tints, inks): (&Tints, Inks),
        window: &Window,
        cx: &App,
    ) -> Div {
        let (compact, wide) = (self.frame.compact, self.is_wide());
        let (x, y) = if compact { (13., 7.) } else { (16., 8.) };
        let most = place.0 * if compact { BUBBLE_COMPACT } else { BUBBLE };
        let group = talk.is_group();
        let files = |line: &Line| {
            // Beside the messages the files have a place of their own.
            if wide && !line.text.is_empty() {
                0
            } else {
                line.files.len().min(2)
            }
        };
        let heights: Vec<_> = lines
            .iter()
            .rev()
            .map(|line| {
                let words = match line.text.is_empty() {
                    true => 0.,
                    false => {
                        rows_of(&line.text, most - 2. * x, window).min(4) as f32 * 20. + 2. * y
                    }
                };
                let parts = files(line) + usize::from(words > 0.);
                let gaps = 4. * parts.saturating_sub(1) as f32;
                5. + words + files(line) as f32 * 36. + gaps
            })
            .collect();
        let from = lines.len() - whole(&heights, place.1);
        let shown = lines.iter().enumerate().skip(from).map(|(at, line)| {
            let next = lines.get(at + 1);
            let who = |line: &Line| line.by.as_ref().map(|by| by.id.clone());
            let ends = next.is_none_or(|next| next.mine != line.mine || who(next) != who(line));
            let count = files(line);
            let corner = |part: Div, last: bool| match (ends && last, line.mine) {
                (false, _) => part,
                (true, true) => part.rounded_br(u(CORNER)),
                (true, false) => part.rounded_bl(u(CORNER)),
            };
            let words = (!line.text.is_empty()).then(|| {
                // What is cut off is the text alone: the reactions hang over the edge.
                let words = div().child(says(line.text.clone(), 4, 14., 20.));
                let words = words.px(u(x)).py(u(y)).rounded(u(20.)).max_w_full();
                let words = corner(words, count == 0)
                    .relative()
                    .map(|words| match line.mine {
                        true => words.bg(inks.own).text_color(gpui::white()),
                        false => words.bg(inks.quiet),
                    });
                let emojis = (!line.emojis.is_empty()).then(|| {
                    div()
                        .absolute()
                        .bottom(u(-7.))
                        .right(u(-14.))
                        .px(u(6.))
                        .py(u(2.))
                        .rounded_full()
                        .bg(tints.tile)
                        .border_1()
                        .border_color(tints.line)
                        .text_color(tints.on)
                        .text_size(u(13.))
                        .line_height(u(18.))
                        .child(line.emojis.clone())
                });
                let id = ("chat-desk-said", at);
                let leads = line.leads.clone();
                words
                    .children(emojis)
                    .id(id)
                    .when_some(leads, |words, leads| {
                        words
                            .role(Role::Link)
                            .cursor_pointer()
                            .hover(|words| words.bg(inks.hover))
                            .on_click(move |_, window, cx| {
                                open_link(&format!("/{leads}"), window, cx)
                            })
                    })
            });
            let cards = line
                .files
                .iter()
                .take(count)
                .enumerate()
                .map(|(nth, card)| {
                    let name = SharedString::from(card.name.clone().unwrap_or_default());
                    let file = row()
                        .max_w_full()
                        .min_w_0()
                        .gap(u(8.))
                        .px(u(14.))
                        .py(u(8.))
                        .rounded(u(20.))
                        .bg(inks.quiet);
                    corner(file, nth + 1 == count)
                        .id(("chat-desk-file", at * 2 + nth))
                        .role(Role::Link)
                        .aria_label(name.clone())
                        .cursor_pointer()
                        .hover(|file| file.bg(inks.hover))
                        .on_click(follows(card))
                        .child(resource::icon(card, 18. * scale(window), cx))
                        .child(head(name))
                });
            let by = (group && !line.mine).then(|| {
                let by = line.by.as_ref().filter(|_| ends);
                let by = by.map(|by| person_face(by, 26., false, tints, window, cx));
                let place = div().id(("chat-desk-by", at)).flex_none();
                place.size(u(26.)).children(by)
            });
            let said = column()
                .min_w_0()
                .max_w(u(most))
                .gap(u(4.))
                .map(|said| match line.mine {
                    true => said.items_end(),
                    false => said.items_start(),
                })
                .children(words)
                .children(cards);
            div()
                .flex()
                .flex_none()
                .w_full()
                .items_end()
                .gap(u(8.))
                .pt(u(5.))
                .when(line.mine, |row| row.justify_end())
                .children(by)
                .child(said)
        });
        let shown: Vec<_> = shown.collect();
        column()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .justify_end()
            .children(shown)
    }
}

/// How many lines a text needs in a place so wide, in the size of the messages.
fn rows_of(text: &SharedString, wide: f32, window: &Window) -> usize {
    let to = window.rem_size() / 16.;
    let run = window.text_style().to_run(text.len());
    let shaped =
        window
            .text_system()
            .shape_text(text.clone(), to * 14., &[run], Some(to * wide), None);
    shaped.map_or(1, |shaped| {
        let lines = shaped.iter().map(|line| line.wrap_boundaries().len() + 1);
        lines.sum()
    })
}
