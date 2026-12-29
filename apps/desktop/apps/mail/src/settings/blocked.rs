//! Senders whose mail goes to spam or to the trash by itself.

use super::wrong;
use crate::known::Blocked;
use gpui::{
    AppContext, Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::mail::{
    SenderBlock, SenderBlockInput, SenderList, SenderListInput, SenderUnblock, SenderUnblockInput,
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Sides, Words,
    cut::{Said, cut_of},
    parts::{
        Waits, Worded, button, column, failed, field, input, quiet, row, small_button, waiting,
    },
    pick::choice_field,
};

pub struct Blocks {
    mailbox: String,
    senders: Loaded<Vec<Blocked>>,
    entry: Entity<InputState>,
    action: &'static str,
    busy: bool,
    said: Option<SharedString>,
    problem: Option<SharedString>,
    _typed: gpui::Subscription,
}
impl Blocks {
    pub fn new(mailbox: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("mail.blocked.placeholder");
        let entry = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = cx.subscribe_in(&entry, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.block(window, cx),
            _ => cx.notify(),
        });
        let this = Self {
            mailbox,
            senders: Loaded::Waiting,
            entry,
            action: "spam",
            busy: false,
            said: None,
            problem: None,
            _typed: typed,
        };
        this.read(cx);
        this
    }
    fn read(&self, cx: &mut Context<Self>) {
        cx.call::<SenderList>(SenderListInput {}, |this, answer, cx| {
            this.senders.take(answer.map(|answer| answer.senders));
            cx.notify();
        });
    }
    fn begin(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.said = None;
        self.problem = None;
        cx.notify();
    }
    fn block(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sender = self.entry.read(cx).value().trim().to_owned();
        if sender.is_empty() || self.busy {
            return;
        }
        self.begin(cx);
        let input = SenderBlockInput {
            action: Some(self.action.to_owned()),
            mailbox: Some(self.mailbox.clone()),
            sender,
        };
        cx.call_in::<SenderBlock>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    this.entry
                        .update(cx, |entry, cx| entry.set_value("", window, cx));
                    let sender = [("sender", answer.blocked.sender.into())];
                    this.said = Some(cx.text_with("mail.blocked.added", &sender));
                    this.read(cx);
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    fn unblock(&mut self, sender: String, cx: &mut Context<Self>) {
        self.begin(cx);
        cx.call::<SenderUnblock>(SenderUnblockInput { sender }, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    let sender = [("sender", answer.sender.into())];
                    this.said = Some(cx.text_with("mail.blocked.removed", &sender));
                    this.read(cx);
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
}
impl Render for Blocks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let actions =
            ["spam", "trash"].map(|to| (to, cx.text(&format!("mail.blocked.action.{to}"))));
        let action = choice_field(
            "blocked-action",
            &self.action,
            actions.into(),
            move |to, _, cx| {
                view.update(cx, |this, cx| {
                    this.action = to;
                    cx.notify();
                });
            },
        );
        let empty = self.entry.read(cx).value().trim().is_empty();
        let block = button("block-sender")
            .primary()
            .waits(self.busy || empty, cx)
            .label(cx.text("mail.blocked.blockButton"))
            .on_click(cx.listener(|this, _, window, cx| this.block(window, cx)))
            .named("block-sender");
        let list = match &self.senders {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(all) if all.is_empty() => {
                quiet(cx.text("mail.blocked.empty"), cx).into_any_element()
            }
            Loaded::Ready(all) => {
                let line = cx.paint().outline_variant;
                let rows = all.iter().enumerate().map(|(at, one)| {
                    let sender = one.sender.clone();
                    let how = cx.text(match one.action.as_str() {
                        "trash" => "mail.blocked.action.trash",
                        _ => "mail.blocked.action.spam",
                    });
                    let away = small_button(SharedString::from(format!("unblock {sender}")))
                        .ghost()
                        .disabled(self.busy)
                        .worded(cx.text("mail.blocked.unblock"))
                        .on_click(cx.listener({
                            let sender = sender.clone();
                            move |this, _, _, cx| this.unblock(sender.clone(), cx)
                        }));
                    let name = Said::new(&sender).weight(gpui::FontWeight::BOLD);
                    let how =
                        Said::new(&format!(" \u{b7} {how}")).ink(cx.paint().on_surface_variant);
                    row()
                        .gap(px(8.))
                        .h(px(41.))
                        .when(at == 0, |row| row.border_t_1())
                        .border_b_1()
                        .border_color(line)
                        .child(div().min_w_0().truncate().child(cut_of([name, how])))
                        .child(div().flex_1())
                        .child(away.named(format!("unblock {sender}")))
                });
                let rows: Vec<_> = rows.collect();
                column()
                    .max_h(px(240.))
                    .overflow_y_scrollbar()
                    .children(rows)
                    .into_any_element()
            }
        };
        let entry = div()
            .relative()
            .child(input(&self.entry, cx))
            .named("blocked-entry");
        column()
            .gap(px(12.))
            .says(cx.text("mail.blocked.help"))
            .child(field(cx.text("mail.blocked.senderLabel"), entry, cx))
            .child(field(cx.text("mail.blocked.actionLabel"), action, cx))
            .child(row().child(block))
            .children(
                self.said
                    .clone()
                    .map(|said| div().relative().says(said).named("blocked-said")),
            )
            .children(wrong(self.problem.clone(), cx))
            .child(list)
    }
}
