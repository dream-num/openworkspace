//! The workspace's assistant beside the call: what was said so far in short, and answers from it.

use super::{hosting::Hosting, who_reads};
use crate::page::{cited::Cited, parts::trouble};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Window, div, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::meet::{AssistantAsk, AssistantAskInput, assistant_ask::Reply};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, When, Words, Workspace,
    markdown::markdown,
    open,
    parts::{Waits, bare, button, card, column, glyph, icon_button, input, quiet, row, symbol},
};

/// What it does at one press. The answers are the person's alone.
const QUICK: [(&str, &str); 4] = [
    ("summary", "description"),
    ("actions", "checklist"),
    ("questions", "help"),
    ("catchup", "history"),
];
/// The longest question the server takes.
const LONGEST: usize = 4000;

pub struct Assistant {
    hosting: Entity<Hosting>,
    field: Entity<InputState>,
    public_for: Option<String>,
    /// The newest first. They are kept as long as the call: nowhere else are they written down.
    replies: Vec<Reply>,
    /// What it was asked for and has not answered yet.
    asked: Option<&'static str>,
    problem: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

/// A public answer is a choice for the current, uninterrupted appointment only.
fn active_delegation(hosting: &Hosting) -> Option<&str> {
    if !hosting.is_there() || hosting.is_held() {
        return None;
    }
    Some(&hosting.delegation()?.id)
}

impl Assistant {
    pub fn new(hosting: Entity<Hosting>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("meet.assistant.askPlaceholder");
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let subscriptions = vec![
            cx.observe(&hosting, |this, hosting, cx| {
                if this.public_for.as_deref() != active_delegation(hosting.read(cx)) {
                    this.public_for = None;
                }
                cx.notify();
            }),
            cx.subscribe_in(&field, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.ask("ask", window, cx);
                }
                cx.notify();
            }),
        ];
        Self {
            hosting,
            field,
            public_for: None,
            replies: vec![],
            asked: None,
            problem: None,
            _subscriptions: subscriptions,
        }
    }

    fn tells_everyone(&self, cx: &gpui::App) -> bool {
        self.public_for.is_some()
            && self.public_for.as_deref() == active_delegation(self.hosting.read(cx))
    }

    fn ask(&mut self, mode: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let question = self.field.read(cx).value().trim().to_owned();
        let own = mode == "ask";
        if self.asked.is_some() || (own && question.is_empty()) {
            return;
        }
        let Some(call) = self.hosting.read(cx).call(cx) else {
            return;
        };
        let tells = own && self.tells_everyone(cx);
        let input = AssistantAskInput {
            call,
            mode: Some(mode.into()),
            question: own.then(|| question.chars().take(LONGEST).collect()),
            private: Some(!tells),
            files: None,
        };
        self.asked = Some(mode);
        self.problem = None;
        cx.call_in::<AssistantAsk>(window, input, move |this, answer, window, cx| {
            this.asked = None;
            match answer {
                Ok(answer) => {
                    this.replies.insert(0, answer.reply);
                    if own {
                        this.field
                            .update(cx, |field, cx| field.set_value("", window, cx));
                    }
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
        });
        cx.notify();
    }

    fn asks(&self, cx: &mut Context<Self>) -> Div {
        let empty = self.field.read(cx).value().trim().is_empty();
        let this = cx.entity();
        let who = if let Some(id) = active_delegation(self.hosting.read(cx)) {
            let id = id.to_owned();
            let public = self.tells_everyone(cx);
            who_reads(
                public,
                None,
                move |everyone, _, cx| {
                    this.update(cx, |this, cx| {
                        this.public_for = everyone.then(|| id.clone());
                        cx.notify();
                    });
                },
                cx,
            )
            .named(if public {
                "assistant-public"
            } else {
                "assistant-private"
            })
        } else {
            row()
                .gap(px(6.))
                .child(symbol("lock").size(px(14.)))
                .child(quiet(cx.text("meet.sources.scopePrivate"), cx))
        };
        let sends = icon_button(
            "ask-assistant",
            "arrow_upward",
            cx.text("meet.sources.askSend"),
        )
        .primary()
        .size(px(36.))
        .rounded_full()
        .loading(self.asked == Some("ask"))
        .waits(empty || self.asked.is_some(), cx)
        .on_click(cx.listener(|this, _, window, cx| this.ask("ask", window, cx)))
        .named("ask-assistant");
        column()
            .flex_none()
            .p(px(16.))
            .gap(px(10.))
            .border_t_1()
            .border_color(cx.paint().soft_line())
            .child(who)
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(
                                input(&self.field, cx)
                                    .rounded(px(18.))
                                    .border_color(cx.paint().soft_line()),
                            )
                            .named("the-question"),
                    )
                    .child(div().relative().flex_none().child(sends)),
            )
    }

    fn draw(&self, reply: &Reply, cx: &mut Context<Self>) -> AnyElement {
        let tells = reply.visibility != "private";
        let who = cx.text(if tells {
            "meet.sources.scopePublic"
        } else {
            "meet.sources.scopePrivate"
        });
        let said = format!("{who} \u{b7} {}", cx.clock().time(reply.at));
        let cited: Vec<_> = reply.citations.iter().map(Cited::from).collect();
        let cited = cited.into_iter().map(|it| it.draw(cx));
        let question = reply.question.clone().filter(|it| !it.is_empty());
        card(cx)
            .id(SharedString::from(reply.id.clone()))
            .relative()
            .p(px(12.))
            .gap(px(8.))
            .child(
                row()
                    .gap(px(6.))
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .says(cx.text(&format!("meet.assistant.mode.{}", reply.mode))),
                    )
                    .child(super::mark(cx))
                    .child(div().flex_1())
                    .child(quiet(said, cx).flex_none()),
            )
            .children(question.map(|it| quiet(it, cx)))
            .child(markdown(
                SharedString::from(format!("answer {}", reply.id)),
                reply.answer.clone(),
                cx,
            ))
            .children(cited)
            .named(format!("reply {}", reply.mode))
            .into_any_element()
    }
}

impl Render for Assistant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quick = QUICK.map(|(mode, icon)| {
            div().relative().child(
                button(mode)
                    .ghost()
                    .w_full()
                    .h(px(44.))
                    .rounded(px(12.))
                    .justify_start()
                    .icon(glyph(icon).size(px(16.)))
                    .label(cx.text(&format!("meet.assistant.mode.{mode}")))
                    .child(div().flex_1())
                    .child(
                        symbol("chevron_right")
                            .size(px(16.))
                            .text_color(cx.paint().on_surface_variant),
                    )
                    .loading(self.asked == Some(mode))
                    .disabled(self.asked.is_some())
                    .on_click(cx.listener(move |this, _, window, cx| this.ask(mode, window, cx)))
                    .named(format!("assist {mode}")),
            )
        });
        let replies: Vec<_> = self.replies.iter().map(|it| self.draw(it, cx)).collect();
        let problem = self.problem.clone();
        let hosting = self.hosting.read(cx);
        let member = hosting
            .room
            .read(cx)
            .yourself()
            .is_some_and(|own| own.role != "guest");
        let search = (member && Workspace::of(cx).has("copilot")).then(|| {
            bare(button("private-search"), cx)
                .rounded_full()
                .icon(glyph("search").size(px(18.)))
                .label(cx.text("meet.assistant.search"))
                .on_click(|_, window, cx| open(Route::of(["copilot", "search"]), window, cx))
                .named("private-search")
        });
        let hearing = hosting
            .delegation()
            .filter(|_| hosting.listens() && !hosting.is_held());
        let (icon, intro) = match hearing {
            Some(given) => (
                "mic",
                cx.text_with(
                    "meet.agent.roomActive",
                    &[("name", (&given.agent.name).into())],
                ),
            ),
            None => ("info", cx.text("meet.assistant.intro")),
        };
        let paint = cx.paint();
        let hint = row()
            .items_start()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(14.))
            .bg(paint.surface_container)
            .child(symbol(icon).size(px(18.)).text_color(paint.primary))
            .child(quiet(intro, cx).flex_1().min_w_0());
        let body = column()
            .px(px(16.))
            .pb(px(16.))
            .gap(px(12.))
            .child(hint)
            .children(problem.map(|problem| trouble(problem, cx)))
            .children(replies)
            .child(column().children(quick))
            .children(search.map(|button| {
                row()
                    .relative()
                    .border_t_1()
                    .border_color(paint.soft_line())
                    .pt(px(8.))
                    .child(button)
            }));
        column()
            .size_full()
            .text_color(paint.on_surface)
            .child(div().flex_1().min_h_0().overflow_y_scrollbar().child(body))
            .child(self.asks(cx))
    }
}
