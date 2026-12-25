//! The mails on one side, the open one on the other: in full, with what can be done about it under it.

use super::{
    Inbox,
    draw::{face, mark, opens, subject_with, when},
    letter::{Letter, Prepared, answered, others, paragraphs, said},
};
use crate::act::Act as Put;
use gpui::{
    AnyElement, Context, Div, IntoElement, KeyDownEvent, Role, SharedString, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_component::{Sizable, input::Textarea, tooltip::Tooltip};
use ows_ui::{
    MEDIUM, Named, Off, Paints, Words,
    desk::{Act, Tints, act, head, note, says, title, u},
    parts::{column, row},
};
use std::rc::Rc;

/// How high the field of an answer is under a mail.
const FIELD: f32 = 82.;
const FIELD_COMPACT: f32 = 62.;

impl Inbox {
    pub fn beside(
        &mut self,
        letter: &Rc<Letter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.look_at(letter, cx);
        let compact = self.frame.compact;
        // On a phone the open mail takes the room, and only the next one waits above it.
        let writes = self.writing.as_ref();
        let writes = writes.is_some_and(|writing| writing.draft.is_none());
        let rows: Vec<_> = if compact {
            let rest = self.in_line().into_iter();
            rest.filter(|each| each.key != letter.key).take(1).collect()
        } else {
            self.letters().iter().take(6).cloned().collect()
        };
        let rows: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(at, each)| self.waits(at, each, letter, cx))
            .collect();
        let list = column().min_w_0().gap(u(2.)).children(rows);
        let sheet = self.open_mail(letter, window, cx);
        if compact {
            return column()
                .flex_1()
                .min_h_0()
                .gap(u(8.))
                .children((!writes).then_some(list.flex_none()))
                .child(sheet)
                .into_any_element();
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(u(24.))
            .child(list.w(u(300.)).flex_none())
            .child(sheet)
            .into_any_element()
    }
    /// A mail of the list.
    fn waits(
        &self,
        at: usize,
        letter: &Rc<Letter>,
        open: &Rc<Letter>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (tints, compact) = (self.frame.tints(cx), self.frame.compact);
        let on = !compact && letter.key == open.key;
        let (key, sample) = (letter.key.clone(), self.frame.sample);
        let dot =
            div()
                .id("dot")
                .flex_none()
                .size(u(8.))
                .rounded_full()
                .when(letter.unread, |dot| {
                    dot.role(Role::Image)
                        .aria_label(cx.text("mail.desk.new"))
                        .bg(mark(self.frame.color))
                });
        let subject = says(letter.subject.clone(), 1, 14., 20.)
            .when(letter.unread, |subject| subject.font_weight(MEDIUM));
        let words =
            column()
                .flex_1()
                .min_w_0()
                .child(subject)
                .child(note(letter.from.clone(), 1, &tints));
        row()
            .id(("mail-desk-row", at))
            .role(Role::Button)
            .aria_label(letter.subject.clone())
            .aria_selected(on)
            .relative()
            .h(u(if compact { 48. } else { 61. }))
            .min_h_0()
            .gap(u(12.))
            .px(u(12.))
            .rounded(u(12.))
            .when(on, |row| row.bg(tints.fill))
            .cursor_pointer()
            .tab_index(0)
            .hover(move |row| row.bg(tints.fill))
            .focus_visible(move |row| row.bg(tints.press))
            .on_click(cx.listener(move |view, _, _, cx| {
                if !sample {
                    view.turn_to(&key, cx);
                }
            }))
            .child(dot)
            .child(words)
            .child(note(when(letter.at, cx), 1, &tints).flex_none())
            .named(format!("mail-desk-row-{at}"))
    }

    /// The chosen mail in full, and under it what can be done about it.
    fn open_mail(
        &mut self,
        letter: &Rc<Letter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (tints, compact) = (self.frame.tints(cx), self.frame.compact);
        let (mail, draft) = self.sheet(letter);
        let words = mail.map_or_else(|| letter.preview.clone(), |mail| said(&mail.text));
        let to = mail.and_then(|mail| self.goes(letter, mail));
        let draft = draft.or_else(|| {
            // An invented one, for the dialogs.
            let text = || cx.text("mail.desk.sample.draft").to_string();
            self.frame.sample.then(|| Prepared {
                to: vec![letter.from.clone()],
                text: text(),
                ..Default::default()
            })
        });
        let time = when(letter.at, cx);
        let time = if letter.mine && !compact {
            cx.text_with("mail.desk.toMe", &[("time", time.into())])
        } else {
            time
        };
        let who = if compact {
            row()
                .flex_none()
                .min_w_0()
                .items_baseline()
                .justify_between()
                .gap(u(12.))
                .child(note(letter.from.clone(), 1, &tints))
                .child(note(time, 1, &tints).flex_none())
        } else {
            let names = column()
                .min_w_0()
                .child(head(letter.from.clone()))
                .child(note(time, 1, &tints));
            row()
                .flex_none()
                .min_w_0()
                .gap(u(12.))
                .child(face(letter, 40., window))
                .child(names)
        };
        let hint = subject_with("mail.desk.open", letter, cx);
        let subject = title(letter.subject.clone(), 1, &self.frame)
            .id("mail-desk-open")
            .role(Role::Link)
            .aria_label(hint.clone())
            .relative()
            .flex_none()
            .cursor_pointer()
            .tab_index(0)
            .hover(|subject| subject.underline())
            .focus_visible(move |subject| subject.rounded(u(4.)).bg(tints.fill))
            .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
            .on_click(opens(letter.route()))
            .named("mail-desk-open");
        let paragraphs = paragraphs(&words).into_iter().enumerate();
        let paragraphs = paragraphs.map(|(at, part)| {
            let part = div().child(SharedString::from(part));
            part.when(at > 0, |part| part.mt(u(7.)))
        });
        // What is cut off below goes out softly.
        let fades = linear_gradient(
            0.,
            linear_color_stop(tints.tile, 0.),
            linear_color_stop(tints.tile.opacity(0.), 1.),
        );
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id(SharedString::from(format!("mail-desk-text {}", letter.key)))
                    .role(Role::Group)
                    .aria_label(cx.text("mail.desk.text"))
                    .size_full()
                    .overflow_y_scroll()
                    .child(column().pb(u(18.)).children(paragraphs)),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(u(26.))
                    .bg(fades),
            );
        let ready = draft.is_some().then(|| {
            let words = cx.text("mail.desk.drafted");
            note(words, 1, &tints)
                .flex_none()
                .mb(u(-4.))
                .font_weight(MEDIUM)
        });
        let acts = self.about(letter, to, draft, window, cx);
        column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .border_color(tints.line)
            .map(|sheet| match compact {
                true => sheet.gap(u(5.)).pt(u(10.)).border_t_1(),
                false => sheet.gap(u(10.)).pl(u(28.)).border_l_1(),
            })
            .child(who)
            .child(subject)
            .child(body)
            .children(ready)
            .children(acts)
    }
    /// Whom an answer to this mail goes to, where that is not only the sender above it.
    fn goes(&self, letter: &Letter, mail: &crate::known::Message) -> Option<String> {
        let mailbox = letter.mailbox.as_ref()?;
        others(&answered(mail, &mailbox.address), &letter.from)
    }
    /// What can be done about the open mail: the answer that is written or ready, or the buttons that begin it.
    fn about(
        &mut self,
        letter: &Rc<Letter>,
        to: Option<String>,
        draft: Option<Prepared>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let tints = self.frame.tints(cx);
        let written = self.writing.clone();
        let written = written.filter(|writing| writing.letter.key == letter.key);
        if written.is_none() && !(draft.is_some() && letter.answerable()) {
            return vec![self.begins_with(letter, &tints, cx).into_any_element()];
        }
        let kept = match &written {
            Some(written) => written.draft.clone(),
            None => draft,
        };
        let to = match &kept {
            Some(kept) => kept.others(&letter.from),
            None => {
                let read = self.full.get(&letter.key);
                to.or_else(|| read.and_then(|mail| self.goes(letter, mail)))
            }
        };
        let named = to.clone().map(|name| {
            div()
                .id("mail-desk-to")
                .flex_none()
                .max_h(u(60.))
                .overflow_y_scroll()
                .child(note(
                    cx.text_with("mail.desk.to", &[("name", name.into())]),
                    9,
                    &tints,
                ))
                .into_any_element()
        });
        let start = written.as_ref().and_then(|written| written.text.clone());
        let start = start.or_else(|| kept.as_ref().map(|kept| said(&kept.text)));
        let high = if self.frame.compact {
            FIELD_COMPACT
        } else {
            FIELD
        };
        let to = to.unwrap_or_else(|| letter.from.clone());
        let answer = self.answer(
            letter,
            (kept, &start.unwrap_or_default(), &to),
            written.is_some(),
            Some(high),
            window,
            cx,
        );
        named
            .into_iter()
            .chain([answer.into_any_element()])
            .collect()
    }
    fn begins_with(&self, letter: &Rc<Letter>, tints: &Tints, cx: &mut Context<Self>) -> Div {
        let begun = letter.clone();
        let reply = letter.answerable().then(|| {
            let words = cx.text("mail.web.reply");
            act("mail-desk-reply", words, Act::Filled, &self.frame, tints)
                .on_click(cx.listener(move |view, _, _, cx| view.begin(&begun, cx)))
        });
        let rest = super::ACTS.into_iter().filter(|(act, ..)| letter.may(*act));
        let rest: Vec<_> = rest
            .map(|(put, id, _, words, _)| {
                let letter = letter.clone();
                act(id, cx.text(words), Act::Tonal, &self.frame, tints)
                    .off(self.busy.is_some())
                    .on_click(
                        cx.listener(move |view, _, window, cx| view.put(put, &letter, window, cx)),
                    )
            })
            .collect();
        row()
            .flex_none()
            .flex_wrap()
            .gap(u(8.))
            .children(reply)
            .children(rest)
    }
    pub(super) fn put(
        &mut self,
        put: Put,
        letter: &Rc<Letter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match put {
            Put::Read => self.mark(letter, window, cx),
            _ => self.archive(letter, window, cx),
        }
    }

    /// Writing takes the card where that is small.
    pub fn reply_alone(
        &mut self,
        letter: &Rc<Letter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tints = self.frame.tints(cx);
        let writing = self.writing.clone();
        let (text, draft) = writing.map_or((None, None), |writing| (writing.text, writing.draft));
        let to = match &draft {
            Some(draft) => draft.others(&letter.from),
            None => {
                let mail = self.full.get(&letter.key);
                mail.and_then(|mail| self.goes(letter, mail))
            }
        };
        let to = to.unwrap_or_else(|| letter.from.clone());
        let named = cx.text_with("mail.desk.to", &[("name", (&to).into())]);
        let hint = SharedString::from(to.clone());
        let named = note(named, 1, &tints)
            .id("mail-desk-to")
            .flex_none()
            .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx));
        let start = text.or_else(|| draft.as_ref().map(|draft| said(&draft.text)));
        let what = (draft, &*start.unwrap_or_default(), &*to);
        let answer = self.answer(letter, what, true, None, window, cx);
        column()
            .flex_1()
            .min_h_0()
            .gap(u(4.))
            .child(named)
            .child(answer)
            .into_any_element()
    }
    /// The field an answer is written in, with its buttons. `high` is how high it is; without it, it takes the room
    /// there is. `written` can be given up.
    fn answer(
        &mut self,
        letter: &Rc<Letter>,
        (draft, start, to): (Option<Prepared>, &str, &str),
        written: bool,
        high: Option<f32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (tints, focus) = (self.frame.tints(cx), cx.paint().focus_ring);
        let field = self.field(letter, draft.as_ref(), start, window, cx);
        let (there, writes) = {
            let field = field.read(cx);
            let there = !field.value().trim().is_empty();
            (
                there,
                gpui::Focusable::focus_handle(field, cx).is_focused(window),
            )
        };
        let sends = self.busy == Some("send");
        let label = cx.text_with("mail.desk.to", &[("name", to.into())]);
        // The smallest has a padding of its own of 4 at both sides, and none above.
        let text = Textarea::new(&field)
            .xsmall()
            .appearance(false)
            .aria_label(label)
            .p(px(0.))
            .text_size(u(14.))
            .off(sends, cx)
            .bg(gpui::transparent_black())
            .h_full();
        let given = letter.key.clone();
        let place = div()
            .id("mail-desk-field")
            .relative()
            .map(|place| match high {
                Some(high) => place.flex_none().h(u(high)),
                None => place.flex_1().min_h_0(),
            })
            .px(u(7.))
            .py(u(7.))
            .rounded(u(12.))
            .border_1()
            .border_color(if writes {
                focus
            } else {
                gpui::transparent_black()
            })
            .bg(if writes { tints.tile } else { tints.fill })
            .when(!writes, |place| place.hover(|place| place.bg(tints.press)))
            .capture_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                if written && event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    view.drop_answer(&given, cx);
                }
            }))
            .child(text)
            .named("mail-desk-field");
        let (sent, given) = (letter.clone(), letter.key.clone());
        let send = act(
            "mail-desk-send",
            cx.text("mail.desk.send"),
            Act::Filled,
            &self.frame,
            &tints,
        )
        .off(!there && !sends)
        .busy(sends)
        .on_click(cx.listener(move |view, _, window, cx| {
            view.reply(&sent, draft.clone(), window, cx);
        }));
        let cancel = written.then(|| {
            let words = cx.text("ui.cancel");
            act("mail-desk-cancel", words, Act::Text, &self.frame, &tints)
                .on_click(cx.listener(move |view, _, _, cx| view.drop_answer(&given, cx)))
        });
        let more = (!written).then(|| self.icons(letter, 0, false, cx).ml_auto());
        let does = row()
            .flex_none()
            .flex_wrap()
            .gap(u(8.))
            .child(send)
            .children(cancel)
            .children(more);
        column()
            .min_h_0()
            .map(|answer| match high {
                Some(_) => answer.flex_none().gap(u(10.)),
                None => answer.flex_1().gap(u(8.)),
            })
            .child(place)
            .child(does)
    }
}
