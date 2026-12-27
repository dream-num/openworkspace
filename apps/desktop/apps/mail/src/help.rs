//! What the assistant does with a conversation: a summary, times to meet, and answers to choose from. The panel beside
//! it answers questions.

pub mod panel;

use crate::known::{Message, Slot};
use crate::{compose::Start, reading::Reading, told};
use gpui::{
    App, Context, Div, IntoElement, Render, SharedString, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};
use ows_api::mail::{
    AiReply, AiReplyInput, AiReplyOutput, AiSummarize, AiSummarizeInput, AiSummarizeOutput,
    AiTimesSuggest, AiTimesSuggestInput, AiTimesSuggestOutput, DraftSave, DraftSaveInput,
};
use ows_ui::{
    CallError, Calls, MEDIUM, Named, Paints, Route, When, Words,
    parts::{Worded, chip, column, glyph, icon_button, quiet, row, small_button, toast},
    pieces::star,
    workspace::open,
};
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// An answer the person asked for: on its way, there, or refused.
enum Asked<T> {
    Not,
    Going,
    There(Box<T>),
    Failed(SharedString),
}
impl<T> Asked<T> {
    fn is_going(&self) -> bool {
        matches!(self, Self::Going)
    }
    fn of(answer: Result<T, CallError>, cx: &App) -> Self {
        match answer {
            Ok(answer) => Self::There(Box::new(answer)),
            Err(error) => Self::Failed(cx.problem(&error)),
        }
    }
}

pub struct Help {
    reading: WeakEntity<Reading>,
    mailbox: String,
    summary: Asked<AiSummarizeOutput>,
    times: Asked<AiTimesSuggestOutput>,
    replies: Asked<AiReplyOutput>,
    /// The time that is being put into the calendar, by its beginning, and those that are there.
    booking: Option<String>,
    booked: HashMap<String, String>,
    saved: HashSet<usize>,
    problem: Option<SharedString>,
}

impl Help {
    pub fn new(reading: WeakEntity<Reading>, mailbox: String) -> Self {
        Self {
            reading,
            mailbox,
            summary: Asked::Not,
            times: Asked::Not,
            replies: Asked::Not,
            booking: None,
            booked: HashMap::new(),
            saved: HashSet::new(),
            problem: None,
        }
    }
    /// The last message of the conversation, which is what all of it is about.
    fn message(&self, cx: &gpui::App) -> Option<Message> {
        let reading = self.reading.upgrade()?;
        reading.read(cx).thread()?.messages.last().cloned()
    }

    fn summarize(&mut self, cx: &mut Context<Self>) {
        let Some(message) = self.message(cx) else {
            return;
        };
        self.summary = Asked::Going;
        let input = AiSummarizeInput {
            mailbox: self.mailbox.clone(),
            message: message.id,
            max_bullets: None,
        };
        cx.call::<AiSummarize>(input, |this, answer, cx| {
            this.summary = Asked::of(answer, cx);
            cx.notify();
        });
        cx.notify();
    }
    fn suggest_times(&mut self, cx: &mut Context<Self>) {
        let Some(message) = self.message(cx) else {
            return;
        };
        self.times = Asked::Going;
        self.booked.clear();
        let input = AiTimesSuggestInput {
            mailbox: self.mailbox.clone(),
            message: message.id,
            time_zone: cx.clock().zone.iana_name().map(str::to_owned),
            ..Default::default()
        };
        cx.call::<AiTimesSuggest>(input, |this, answer, cx| {
            this.times = Asked::of(answer, cx);
            cx.notify();
        });
        cx.notify();
    }
    fn suggest_replies(&mut self, cx: &mut Context<Self>) {
        let Some(message) = self.message(cx) else {
            return;
        };
        self.replies = Asked::Going;
        self.saved.clear();
        let input = AiReplyInput {
            mailbox: self.mailbox.clone(),
            message: message.id,
            mode: Some("suggest".into()),
            ..Default::default()
        };
        cx.call::<AiReply>(input, |this, answer, cx| {
            this.replies = Asked::of(answer, cx);
            cx.notify();
        });
        cx.notify();
    }

    /// Puts a time into the calendar.
    fn book(&mut self, slot: &Slot, cx: &mut Context<Self>) {
        let Some(message) = self.message(cx) else {
            return;
        };
        let Asked::There(times) = &self.times else {
            return;
        };
        let title = [times.meeting_title.clone(), message.subject.clone()];
        let title = title.into_iter().find(|title| !title.trim().is_empty());
        let title = title.unwrap_or_else(|| cx.text("mail.ai.times.defaultTitle").to_string());
        let subject = crate::list::subject(&message.subject, cx).to_string();
        let about = cx.text_with(
            "mail.ai.times.eventDescription",
            &[("subject", (&subject).into())],
        );
        let time = json!({
            "kind": "zoned", "start": slot.local_start, "end": slot.local_end, "timeZone": slot.time_zone,
        });
        let input = json!({ "title": title, "time": time, "description": about.to_string() });
        let start = slot.start.clone();
        self.booking = Some(start.clone());
        self.problem = None;
        cx.work(
            move |api| api.call_value("calendar.event.create", &input),
            move |this, answer, cx| {
                this.booking = None;
                match answer {
                    Ok(made) => {
                        let id = made["id"].as_str().unwrap_or_default().to_owned();
                        this.booked.insert(start, id);
                    }
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn write(&self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(message) = self.message(cx) else {
            return;
        };
        let start = Start::Reply {
            message: Box::new(message),
            all: false,
            to: None,
            text: Some(text),
        };
        let reading = self.reading.clone();
        // The mail may take this view away: that waits until it is done here.
        window.defer(cx, move |window, cx| {
            let _ = reading.update(cx, |reading, cx| reading.answer(start, window, cx));
        });
    }
    fn save(&mut self, at: usize, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(message) = self.message(cx) else {
            return;
        };
        let Asked::There(replies) = &self.replies else {
            return;
        };
        self.saved.insert(at);
        let input = DraftSaveInput {
            mailbox: self.mailbox.clone(),
            reply: Some(message.id),
            to: Some(replies.to.clone()),
            cc: Some(vec![]),
            bcc: Some(vec![]),
            subject: Some(replies.subject.clone()),
            text: Some(text),
            attachments: Some(vec![]),
            keep: Some(vec![]),
            ..Default::default()
        };
        cx.call_in::<DraftSave>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(_) => toast(cx.text("mail.ai.reply.savedDraft"), window, cx),
                Err(error) => {
                    this.saved.remove(&at);
                    this.problem = Some(cx.problem(&error));
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    fn draw_card(
        &self,
        name: &'static str,
        title: SharedString,
        beside: Option<Div>,
        close: fn(&mut Self),
        cx: &mut Context<Self>,
    ) -> Div {
        let away = icon_button(name, "close", cx.text("mail.read.close"))
            .on_click(cx.listener(move |this, _, _, cx| {
                close(this);
                cx.notify();
            }))
            .named(format!("close {name}"));
        let paint = cx.paint();
        column()
            .relative()
            .gap(px(8.))
            .px(px(16.))
            .py(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_tonal)
            .text_size(px(13.))
            .child(
                row()
                    .gap(px(8.))
                    .child(star(16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.))
                            .font_weight(MEDIUM)
                            .child(title),
                    )
                    .children(beside)
                    .child(away),
            )
            .named(name)
    }
    fn failed(&self, reason: &SharedString, cx: &Context<Self>) -> Div {
        div().text_color(cx.paint().error).child(reason.clone())
    }

    fn draw_summary(&self, cx: &mut Context<Self>) -> Option<Div> {
        let card = |cx: &mut Context<Self>| {
            let title = cx.text("mail.ai.summary.title");
            self.draw_card("summary", title, None, |this| this.summary = Asked::Not, cx)
        };
        match &self.summary {
            Asked::Not | Asked::Going => None,
            Asked::Failed(reason) => Some(card(cx).child(self.failed(reason, cx))),
            Asked::There(summary) => {
                let point = |words: &str| {
                    row()
                        .items_start()
                        .pl(px(5.))
                        .gap(px(8.))
                        .child(div().flex_none().child("\u{2022}"))
                        .child(div().flex_1().min_w_0().child(words.to_owned()))
                };
                let bullets = summary.bullets.iter().map(|bullet| point(bullet));
                let paint = cx.paint();
                let todo = summary.action_items.iter().map(|item| {
                    let more = [item.owner.clone(), item.due.clone()];
                    row()
                        .flex_wrap()
                        .px(px(10.))
                        .py(px(6.))
                        .gap(px(6.))
                        .rounded(px(8.))
                        .bg(paint.surface)
                        .child(div().min_w_0().child(item.text.clone()))
                        .children(more.into_iter().flatten().map(|more| meta(more, cx)))
                });
                let (bullets, todo): (Vec<_>, Vec<_>) = (bullets.collect(), todo.collect());
                let head = (!todo.is_empty())
                    .then(|| quiet(cx.text("mail.ai.summary.actionItems"), cx).font_weight(MEDIUM));
                Some(
                    card(cx)
                        .child(summary.summary.clone())
                        .children(
                            (!bullets.is_empty()).then(|| column().gap(px(4.)).children(bullets)),
                        )
                        .children(head)
                        .children((!todo.is_empty()).then(|| column().gap(px(6.)).children(todo))),
                )
            }
        }
    }

    fn draw_times(&self, sends: bool, cx: &mut Context<Self>) -> Option<Div> {
        let card = |title: SharedString, cx: &mut Context<Self>| {
            self.draw_card("times", title, None, |this| this.times = Asked::Not, cx)
        };
        let title = cx.text("mail.ai.times.title");
        match &self.times {
            Asked::Not | Asked::Going => None,
            Asked::Failed(reason) => Some(card(title, cx).child(self.failed(reason, cx))),
            Asked::There(times) => {
                let given = [
                    ("minutes", times.duration_minutes.into()),
                    ("zone", (&times.time_zone).into()),
                ];
                let checked = if times.calendar_checked {
                    Some(cx.text("mail.ai.times.calendarChecked"))
                } else {
                    times.reason.clone().map(Into::into)
                };
                let about = cx.text_with("mail.ai.times.meta", &given);
                let about = match checked {
                    Some(checked) => format!("{about} \u{b7} {checked}"),
                    None => about.to_string(),
                };
                let slots = times.slots.iter().enumerate().map(|(at, slot)| {
                    let act = match self.booked.get(&slot.start) {
                        Some(event) => {
                            let route = Route::of(["calendar", "event", event.as_str()]);
                            small_button(("booked", at))
                                .ghost()
                                .icon(glyph("check").size(px(16.)))
                                .worded(cx.text("mail.ai.times.booked"))
                                .on_click(move |_, window, cx| open(route.clone(), window, cx))
                        }
                        None => {
                            let this_one = slot.clone();
                            small_button(("book", at))
                                .loading(self.booking.as_ref() == Some(&slot.start))
                                .disabled(self.booking.is_some())
                                .worded(cx.text("mail.ai.times.book"))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.book(&this_one, cx)),
                                )
                        }
                    };
                    row()
                        .px(px(12.))
                        .py(px(8.))
                        .gap(px(8.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(cx.paint().divider_soft)
                        .bg(cx.paint().surface)
                        .child(div().flex_1().min_w_0().child(told::calendar_span(
                            &slot.start,
                            Some(&slot.end),
                            cx.clock(),
                        )))
                        .child(act.named(format!("book {}", at + 1)))
                });
                let slots: Vec<_> = slots.collect();
                let none = slots.is_empty();
                let none = none.then(|| quiet(cx.text("mail.ai.times.none"), cx));
                let snippet = times.reply_snippet.clone();
                let insert = (sends && !snippet.is_empty()).then(|| {
                    small_button("insert-times")
                        .ghost()
                        .text_color(cx.paint().primary)
                        .worded(cx.text("mail.ai.times.insertReply"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.write(snippet.clone(), window, cx);
                        }))
                        .named("insert-times")
                });
                let title = Some(times.meeting_title.clone()).filter(|title| !title.is_empty());
                let title = title.map_or(title_of(cx), Into::into);
                Some(
                    card(title, cx)
                        .child(quiet(about, cx))
                        .children((!slots.is_empty()).then(|| column().gap(px(6.)).children(slots)))
                        .children(none)
                        .children(insert.map(|insert| row().justify_end().child(insert))),
                )
            }
        }
    }

    fn draw_replies(&self, sends: bool, cx: &mut Context<Self>) -> Option<Div> {
        let card = |cx: &mut Context<Self>| {
            let title = cx.text("mail.ai.reply.title");
            let known = matches!(&self.replies, Asked::There(replies) if replies.crm_used);
            let paint = cx.paint();
            let known = known.then(|| {
                let words = cx.text("mail.ai.crm.enriched");
                chip(words, paint.primary_container, paint.on_primary_container)
            });
            let away = |this: &mut Self| this.replies = Asked::Not;
            self.draw_card("replies", title, known, away, cx)
        };
        match &self.replies {
            Asked::Not | Asked::Going => None,
            Asked::Failed(reason) => Some(card(cx).child(self.failed(reason, cx))),
            Asked::There(replies) => {
                let paint = cx.paint();
                let all = replies.suggestions.iter().enumerate().map(|(at, one)| {
                    let (opened, saved) = (one.text.clone(), one.text.clone());
                    let write = small_button(("open-reply", at))
                        .worded(cx.text("mail.ai.reply.openDraft"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.write(opened.clone(), window, cx);
                        }))
                        .named(format!("open-reply {}", at + 1));
                    let save = small_button(("save-reply", at))
                        .ghost()
                        .text_color(paint.primary)
                        .disabled(!sends || self.saved.contains(&at))
                        .worded(cx.text("mail.ai.reply.saveDraft"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.save(at, saved.clone(), window, cx);
                        }))
                        .named(format!("save-reply {}", at + 1));
                    let tones = ["professional", "friendly", "concise", "direct"];
                    let tone = tones.iter().find(|tone| **tone == one.tone);
                    let tone = tone.map(|tone| meta(cx.text(&format!("mail.ai.tone.{tone}")), cx));
                    column()
                        .gap(px(6.))
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(paint.divider_soft)
                        .bg(paint.surface)
                        .child(
                            row()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .min_w_0()
                                        .text_size(px(14.))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child(one.label.clone()),
                                )
                                .children(tone),
                        )
                        .child(one.text.clone())
                        .child(row().gap(px(6.)).child(write).child(save))
                });
                let all: Vec<_> = all.collect();
                Some(card(cx).children(all))
            }
        }
    }
}
/// A word or two beside what they are about, such as until when something is to be done.
fn meta(words: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink) = (paint.surface_container_highest, paint.on_surface_variant);
    chip(words, ground, ink)
        .h(px(18.))
        .px(px(6.))
        .rounded(px(9.))
        .text_size(px(11.))
        .font_weight(gpui::FontWeight::NORMAL)
}
fn title_of(cx: &gpui::App) -> SharedString {
    cx.text("mail.ai.times.title")
}

/// What the assistant is asked about a conversation with one press.
pub fn ask(name: &'static str, open: bool, cx: &App) -> Button {
    let paint = cx.paint();
    let lit = (paint.primary_container, paint.on_primary_container);
    let (ground, ink, line) = if open {
        (lit.0, lit.1, paint.primary)
    } else {
        (paint.surface_tonal, paint.on_surface, paint.outline_variant)
    };
    let own = ButtonCustomVariant::new(cx)
        .color(ground)
        .foreground(ink)
        .hover(lit.0)
        .active(lit.0);
    small_button(name)
        .h(px(32.))
        .px(px(12.))
        .rounded(px(16.))
        .custom(own)
        .bg(ground)
        .border_1()
        .border_color(line)
}

impl Render for Help {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        type Do = fn(&mut Help, &mut Context<Help>);
        let reading = self.reading.upgrade();
        let (sends, inset) = reading.map_or((false, 0.), |reading| {
            let reading = reading.read(cx);
            (reading.sends(cx), reading.inset())
        });
        let asks: [(&'static str, bool, bool, &str, Do); 3] = [
            (
                "summarize",
                self.summary.is_going(),
                false,
                "mail.ai.summary.action",
                Self::summarize,
            ),
            (
                "suggest-times",
                self.times.is_going(),
                false,
                "mail.ai.times.action",
                Self::suggest_times,
            ),
            (
                "suggest-replies",
                self.replies.is_going(),
                !sends,
                "mail.ai.reply.action",
                Self::suggest_replies,
            ),
        ];
        let asks = asks.map(|(name, going, off, text, act)| {
            ask(name, false, cx)
                .loading(going)
                .disabled(going || off)
                // While it works, what turns takes the place of the star.
                .children((!going).then(|| star(16.)))
                .worded(cx.text(text))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.problem = None;
                    act(this, cx);
                }))
                .named(name)
        });
        let mail = self.reading.upgrade();
        let mail = mail.map(|reading| reading.read(cx).mail());
        let open = mail
            .as_ref()
            .and_then(|mail| Some(mail.upgrade()?.read(cx).is_asking(window, cx)));
        let panel = ask("ask-mail", open == Some(true), cx)
            .child(star(16.))
            .worded(cx.text("mail.ai.ask.title"))
            .on_click(move |_, window, cx| {
                if let Some(mail) = &mail {
                    let _ = mail.update(cx, |mail, cx| mail.turn_panel(window, cx));
                }
            })
            .named("ask-mail");
        column()
            .relative()
            .gap(px(10.))
            .flex_none()
            .pl(px(inset))
            .pr(px(16.))
            .pb(px(12.))
            .child(row().flex_wrap().gap(px(8.)).children(asks).child(panel))
            .children(
                self.problem
                    .as_ref()
                    .map(|problem| self.failed(problem, cx)),
            )
            .children(self.draw_summary(cx))
            .children(self.draw_times(sends, cx))
            .children(self.draw_replies(sends, cx))
            .named("assistant")
    }
}
