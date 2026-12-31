//! One message of the conversation: who wrote it to whom and when, what it says, and what came with it.

use super::{EDGE, FACE, INSET, Reading, delivery, files};

use crate::known::Message;
use crate::{
    compose::Start,
    list,
    told::{address, card, full_time, sender_time},
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Role, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{ActiveTheme, WindowExt, scroll::ScrollableElement};
use ows_api::mail::{MessageOriginalGet, MessageOriginalGetInput, SenderBlock, SenderBlockInput};
use ows_ui::{
    Calls, Loaded, Named, Paints, Sides, When, Words,
    cut::{self, Said},
    parts::{
        avatar, column, confirm, failed, glyph, icon_button, quiet, row, symbol, toast,
        toast_problem, waiting,
    },
    prose::Prose,
    who,
};

/// How much of an original is shown. The rest is in the file.
const SHOWN: usize = 512 * 1024;

/// The room that the names of a message have at least.
const NAME: f32 = 160.;

impl Reading {
    pub(super) fn draw_message(
        &self,
        at: usize,
        message: &Message,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let letter = self.letters.get(&message.id);
        let letter = letter.map(|(letter, _)| letter.clone());
        let key = (self.mailbox.clone(), message.id.clone());
        let shown = letter.as_ref().map(|letter| letter.read(cx));
        let attached = message.attachments.iter();
        let attached = attached.filter(|file| !shown.is_some_and(|letter| letter.draws(file)));
        let attached: Vec<_> = attached.collect();
        let known = message.protection.as_deref();
        let protection = known
            .filter(|protection| *protection == "ordinary")
            .map(|_| {
                row()
                    .pt(px(4.))
                    .gap(px(6.))
                    .items_start()
                    .text_color(paint.on_surface_muted)
                    .child(symbol("admin_panel_settings").size(px(14.)).mt(px(2.)))
                    .child(
                        quiet(cx.text("mail.read.protection.ordinary"), cx)
                            .min_w_0()
                            .text_color(paint.on_surface_muted),
                    )
                    .named(format!("protection {at}"))
            });
        column()
            .id(SharedString::from(message.id.clone()))
            .role(Role::Article)
            .aria_label(cx.text_with("mail.web.messageFrom", &[("from", (&message.from).into())]))
            .flex_none()
            .w_full()
            .px(px(EDGE))
            .pt(px(8.))
            .pb(px(16.))
            .border_b_1()
            .border_color(paint.divider_soft)
            .child(self.draw_head(at, message, cx))
            .child(
                column()
                    .when(!self.slim, |words| words.ps(px(INSET)))
                    .children(protection)
                    .children(self.draw_invite(message, cx))
                    .children(letter.map(|letter| div().w_full().pt(px(12.)).child(letter)))
                    .children(files::draw_cards(
                        message.cards.as_deref().unwrap_or_default(),
                        cx,
                    ))
                    .children(
                        self.delivery
                            .get(&message.id)
                            .map(|told| delivery::draw(told, cx)),
                    )
                    .children(files::draw(&attached, &key, cx)),
            )
            .into_any_element()
    }

    fn draw_head(&self, at: usize, message: &Message, cx: &mut Context<Self>) -> Div {
        let to: Vec<_> = message.to.iter().chain(&message.cc).cloned().collect();
        let to = if to.is_empty() {
            cx.text("mail.web.noRecipients").to_string()
        } else {
            to.join(", ")
        };
        let to = cx.text_with("mail.web.toWhom", &[("to", to.into())]);
        let sender = Said::new(&message.from).weight(FontWeight::BOLD);
        let people = column()
            .flex_1()
            .min_w(px(NAME))
            .child(
                row()
                    .gap(px(6.))
                    .child(div().min_w_0().child(cut::cut_of([sender])))
                    .children((message.draft == Some(true)).then(|| draft_mark(cx))),
            )
            .child(quiet(to, cx).line_height(px(16.)))
            .relative()
            .named(format!("to-whom {at}"));
        let sent_by = card(&message.from);
        let face = avatar(sent_by.name.clone(), None::<String>, FACE).on_card(1.);
        row()
            .items_start()
            .gap(px(16.))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(who::known(
                        SharedString::from(format!("from {at}")),
                        sent_by,
                        face,
                    ))
                    .named(format!("face {at}")),
            )
            .child(
                // Where they have no room side by side, the times and the buttons stand below the names.
                row()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_start()
                    .gap_x(px(16.))
                    .gap_y(px(4.))
                    .child(people)
                    .child(times(message, cx))
                    .child(self.draw_acts(at, message, cx)),
            )
    }

    /// What can be done with a message alone.
    fn draw_acts(&self, at: usize, message: &Message, cx: &mut Context<Self>) -> Div {
        let sends = self.sends(cx);
        let own = address(&message.from).eq_ignore_ascii_case(&self.mailbox);
        let act = |name: &'static str, icon, text: SharedString, act: Done, cx: &Context<Self>| {
            let id = message.id.clone();
            icon_button(name, icon, text)
                .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                    if let Some(message) = this.messages().iter().find(|one| one.id == id).cloned()
                    {
                        act(this, &message, window, cx);
                    }
                }))
                .named(format!("{name} {at}"))
                .into_any_element()
        };
        // A draft is written on, not answered.
        let write = (sends && message.draft == Some(true)).then(|| {
            let text = cx.text("mail.ai.reply.openDraft");
            let write: Done = |this, message, window, cx| {
                this.answer(Start::Draft(message.id.clone()), window, cx);
            };
            act("write-on", "edit", text, write, cx)
        });
        let block = (!own).then(|| {
            let given = [("sender", (&message.from).into())];
            let text = cx.text_with("mail.blocked.blockSender", &given);
            let block: Done = |this, message, window, cx| this.ask_block(&message.from, window, cx);
            act("block", "person_remove", text, block, cx)
        });
        let forward = sends.then(|| {
            let text = cx.text("mail.read.forwardAttached");
            let forward: Done = |this, message, window, cx| {
                this.answer(Start::Attached(Box::new(message.clone())), window, cx);
            };
            act("forward-attached", "attach_file", text, forward, cx)
        });
        let download = cx.text("mail.read.downloadMessage");
        let original = cx.text("mail.read.showOriginal");
        let (download, original) = (
            act("download-message", "download", download, Self::download, cx),
            act(
                "show-original",
                "code_blocks",
                original,
                Self::show_original,
                cx,
            ),
        );
        row()
            .flex_none()
            .ms_auto()
            .gap(px(8.))
            .child(self.draw_star(at, message, cx))
            .children(self.draw_offer(at, message, cx))
            .children(write)
            .children(block)
            .child(download)
            .child(original)
            .children(forward)
    }

    fn draw_star(&self, at: usize, message: &Message, cx: &mut Context<Self>) -> Div {
        let starred = message.starred == Some(true);
        let key = (self.mailbox.clone(), message.id.clone());
        let text = if starred {
            "mail.web.unstar"
        } else {
            "mail.web.star"
        };
        let turn = cx.listener(move |this: &mut Self, _: &_, window, cx| {
            let _ = this.mail.update(cx, |mail, cx| {
                mail.star(key.clone(), !starred, window, cx);
            });
            let messages = this.thread.ready_mut().map(|thread| &mut thread.messages);
            let mut messages = messages.into_iter().flatten();
            if let Some(message) = messages.find(|message| message.id == key.1) {
                message.starred = Some(!starred);
            }
            cx.notify();
        });
        list::star(starred, cx.text(text), false, cx, turn).named(format!("open star {at}"))
    }

    fn ask_block(&mut self, from: &str, window: &mut Window, cx: &mut Context<Self>) {
        let sender = address(from);
        let given = [("sender", (&sender).into())];
        let this = cx.entity().downgrade();
        let input = SenderBlockInput {
            sender: sender.clone(),
            action: Some("spam".into()),
            mailbox: Some(self.mailbox.clone()),
        };
        let blocked = cx.text_with("mail.blocked.added", &given);
        confirm(
            cx.text_with("mail.blocked.blockSender", &given),
            cx.text("mail.blocked.askBlock"),
            cx.text("mail.blocked.blockButton"),
            true,
            move |window, cx| {
                let blocked = blocked.clone();
                let _ = this.update(cx, |_, cx| {
                    cx.call_in::<SenderBlock>(
                        window,
                        input.clone(),
                        move |this, answer, window, cx| {
                            match answer {
                                Ok(_) => toast(blocked, window, cx),
                                Err(error) => toast_problem(&error, window, cx),
                            }
                            this.refresh_all(cx);
                        },
                    );
                });
            },
            window,
            cx,
        );
    }

    fn original_of(&self, message: &Message) -> MessageOriginalGetInput {
        MessageOriginalGetInput {
            mailbox: self.mailbox.clone(),
            message: message.id.clone(),
        }
    }
    fn download(&mut self, message: &Message, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.original_of(message);
        let subject = message.subject.trim();
        let name = if subject.is_empty() {
            "message"
        } else {
            subject
        };
        files::save(
            &format!("{name}.eml"),
            move |api| files::bytes(&api.call::<MessageOriginalGet>(&input)?.content),
            window,
            cx,
        );
    }

    fn show_original(&mut self, message: &Message, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.original_of(message);
        let original = cx.new(|cx| {
            let mut original = Original {
                input,
                text: Loaded::Waiting,
            };
            original.read(cx);
            original
        });
        let title = cx.text("mail.read.original");
        ows_ui::said::done(window, cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let height = f32::from(ows_ui::frame::inner(window).size.height) - 160.;
            crate::framed(dialog, title.clone(), 860.).child(
                div()
                    .h(px(height.clamp(240., 760.)))
                    .child(original.clone()),
            )
        });
    }
}

type Done = fn(&mut Reading, &Message, &mut Window, &mut Context<Reading>);

/// When a message arrived, and below it when it says it was sent, where that is another time or another clock.
fn times(message: &Message, cx: &App) -> Div {
    let sent = message.sent.as_ref().and_then(|sent| {
        let there = sender_time(sent.at, sent.offset.as_deref(), cx.clock());
        let time = full_time(sent.at, cx.clock());
        let time = ("time", time.into());
        match there {
            Some(there) => {
                let given = [time, ("sender", there.into())];
                Some(cx.text_with("mail.web.sentAtSender", &given))
            }
            None if (sent.at - message.received_at).abs() < 60_000 => None,
            None => Some(cx.text_with("mail.web.sentAt", &[time])),
        }
    });
    let line = |said: SharedString| {
        quiet(said, cx)
            .line_height(px(16.))
            .text_color(cx.paint().on_surface_muted)
    };
    // In the narrowest conversation the line breaks: nothing is left of it otherwise.
    column()
        .max_w_full()
        .ms_auto()
        .items_to_end()
        .text_end()
        .child(line(full_time(message.received_at, cx.clock()).into()))
        .children(sent.map(line))
}

/// A message as it was sent, with everything mail servers wrote on it.
struct Original {
    input: MessageOriginalGetInput,
    text: Loaded<SharedString>,
}
impl Original {
    fn read(&mut self, cx: &mut Context<Self>) {
        self.text = Loaded::Waiting;
        let input = self.input.clone();
        cx.work(
            move |api| {
                let bytes = files::bytes(&api.call::<MessageOriginalGet>(&input)?.content)?;
                let text = String::from_utf8_lossy(&bytes[..bytes.len().min(SHOWN)]);
                Ok(SharedString::from(text.into_owned()))
            },
            |this, answer, cx| {
                this.text.take(answer);
                cx.notify();
            },
        );
    }
}
impl gpui::Render for Original {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inside = match &self.text {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(text) => div()
                .id("original")
                .size_full()
                .overflow_y_scrollbar()
                .child(
                    div()
                        .p(px(12.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(12.))
                        .child(Prose::new("original-text", text.clone())),
                )
                .into_any_element(),
        };
        let input = self.input.clone();
        column()
            .size_full()
            .gap(px(12.))
            .child(div().flex_1().min_h_0().w_full().child(inside))
            .child(
                row().child(
                    gpui_component::button::Button::new("download-original")
                        .icon(glyph("download").size(px(16.)))
                        .label(cx.text("mail.read.downloadOriginal"))
                        .on_click(move |_, window, cx| {
                            let input = input.clone();
                            files::save(
                                "message.eml",
                                move |api| {
                                    files::bytes(&api.call::<MessageOriginalGet>(&input)?.content)
                                },
                                window,
                                cx,
                            );
                        })
                        .named("download-original"),
                ),
            )
            .named("original")
    }
}

/// Says that a message is not sent yet.
fn draft_mark(cx: &App) -> Div {
    div()
        .flex_none()
        .text_color(cx.paint().error)
        .says(cx.text("mail.web.draftMark"))
}
