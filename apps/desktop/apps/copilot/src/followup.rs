//! A mail that waits for an answer, with the answer the agent drafted. It becomes a request: nothing is sent from here.
//! The page's is `modules/copilot/client/Followup.tsx`.

use crate::notices::{head, task};
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, TextareaState},
};
use ows_api::copilot::{
    AgentFollowupReply, AgentFollowupReplyInput, agent_conversation_get::Followup,
};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Words, open,
    parts::{area, button, column, glyph, row},
};

/// The most an answer holds.
const MOST: usize = 4000;

pub struct Reply {
    notice: String,
    mail: Followup,
    text: Entity<TextareaState>,
    doing: bool,
    /// The request the answer became, while nothing was changed in it.
    request: Option<String>,
    wrong: Option<SharedString>,
}

impl Reply {
    pub fn new(
        notice: String,
        mail: Followup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 16)
                .default_value(mail.reply.clone().unwrap_or_default())
        });
        cx.subscribe(&text, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                (this.request, this.wrong) = (None, None);
                cx.notify();
            }
        })
        .detach();
        Self {
            notice,
            mail,
            text,
            doing: false,
            request: None,
            wrong: None,
        }
    }

    fn propose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = AgentFollowupReplyInput {
            notice: self.notice.clone(),
            text: self.text.read(cx).value().to_string(),
            recipients: self.mail.recipients.clone(),
        };
        (self.doing, self.wrong) = (true, None);
        cx.notify();
        cx.call_in::<AgentFollowupReply>(window, input, |this, answer, _, cx| {
            this.doing = false;
            match answer {
                Ok(made) => this.request = Some(made.request),
                Err(error) => this.wrong = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
}

impl Render for Reply {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let mail = &self.mail;
        let subject = match mail.subject.as_str() {
            "" => cx.text("copilot.followup.thread"),
            subject => subject.to_owned().into(),
        };
        let to = Route::of(["mail", &mail.mailbox, "all", &mail.message]);
        let subject = div()
            .id("mail")
            .relative()
            .role(gpui::Role::Link)
            .aria_label(subject.clone())
            .tab_index(0)
            .cursor_pointer()
            .text_color(paint.primary)
            .hover(|subject| subject.underline())
            .child(head("mail", subject, cx))
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named("followup-mail");
        let quote = div()
            .px(px(14.))
            .py(px(10.))
            .bg(paint.surface_container_low)
            .border_l(px(3.))
            .border_color(paint.primary)
            .rounded_l(px(4.))
            .rounded_r(px(12.))
            .child(SharedString::from(&mail.excerpt));
        let answers = !mail.recipients.is_empty();
        let reply = answers.then(|| {
            let given = [("recipients", mail.recipients.join(", ").into())];
            let variant = |words: SharedString| {
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface_variant)
                    .child(words)
            };
            let field = area(&self.text, cx)
                .disabled(self.doing)
                .w_full()
                .px(px(2.))
                .py(px(2.))
                .line_height(px(24.))
                .bg(paint.surface)
                .border_color(paint.outline_variant)
                .rounded(px(12.));
            let wrong = self.wrong.clone();
            column()
                .gap(px(12.))
                .child(variant(cx.text_with("copilot.followup.to", &given)))
                .child(
                    column()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(MEDIUM)
                                .child(cx.text("copilot.followup.reply")),
                        )
                        .child(div().relative().child(field).named("reply"))
                        .children(wrong.map(|why| crate::panel::wrong(why, cx))),
                )
        });
        let item = task(&mail.item);
        let follow = button("follow-task")
            .ghost()
            .px(px(8.))
            .icon(glyph("checklist"))
            .label(cx.text("copilot.followup.task"))
            .text_color(paint.primary)
            .on_click(move |_, window, cx| open(item.clone(), window, cx));
        let next = answers.then(|| match &self.request {
            Some(request) => {
                let to = Route::of(["requests", request]);
                button("open-request")
                    .primary()
                    .icon(glyph("open_in_new"))
                    .label(cx.text("copilot.work.openRequest"))
                    .on_click(move |_, window, cx| open(to.clone(), window, cx))
                    .named("open-request")
            }
            None => {
                let written = self.text.read(cx).value();
                let fits = !written.trim().is_empty() && written.encode_utf16().count() <= MOST;
                button("review-reply")
                    .primary()
                    .label(cx.text("copilot.followup.review"))
                    .loading(self.doing)
                    .disabled(self.doing || !fits)
                    .on_click(cx.listener(|this, _, window, cx| this.propose(window, cx)))
                    .named("review-reply")
            }
        });
        let actions = row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(follow.named("follow-task"))
            .children(next);
        column()
            .w_full()
            .gap(px(12.))
            .child(subject)
            .child(quote)
            .children(reply)
            .child(actions)
    }
}
