//! A page of the organization's administration an answer leads to, or the request to another administrator that the
//! person sends themselves (`AdminReview` in `modules/copilot/client/Conversation.tsx`). Nothing is changed from here.

use crate::{notices::head, panel::dated, said::chip};
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Render, Role, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::{
    copilot::{
        AdminreviewSend, AdminreviewSendInput, RunRead, RunReadInput, run_read::AdminReview,
        session_read::Turn as Run,
    },
    workspace::{RequestGet, RequestGetInput},
};
use ows_client::CallError;
use ows_ui::{
    Calls, Language, Named, Paints, Route, When, Words,
    markdown::markdown,
    open_link,
    parts::{Waits, bare, button, column, row},
    workspace::{Workspace, open_in_browser},
};
use std::time::Duration;

/// `ADMIN_REVIEW` and `APPLY_ON_APPROVAL` of platform/core/src/request.ts, and the pages a request can be about.
const ASKS: &str = "copilot.adminreview.send";
const APPLIES: &str = "applyOnApproval";
const PAGES: [&str; 5] = ["notice", "service", "suite", "domains", "transport"];
const REQUESTS: [&str; 6] = [
    "workspace.request.created",
    "workspace.request.escalated",
    "workspace.request.approved",
    "workspace.request.declined",
    "workspace.request.lapsed",
    "workspace.request.cancelled",
];

#[derive(Clone, Copy, PartialEq)]
enum State {
    Ready,
    /// What another administrator would be sent is shown first.
    Preview,
    Opening,
    Cancelled,
    Unavailable,
}

pub struct Review {
    run: Run,
    card: AdminReview,
    state: State,
    /// The request that was sent, and how it stands.
    request: Option<String>,
    stands: Option<SharedString>,
    /// How the page was when the person went there, to say whether something is different when they are back.
    left: Option<Option<String>>,
    outcome: Option<&'static str>,
    _watched: Vec<Subscription>,
}

/// A time to the second, as the page's `displayDateTime` writes it.
pub fn exactly(at: i64, cx: &App) -> String {
    let clock = cx.clock();
    let at = clock.at(at);
    let day = dated(&at.date().to_string(), cx);
    let time = match clock.twelve_hours {
        true => at.strftime("%-I:%M:%S %p").to_string(),
        false => at.strftime("%H:%M:%S").to_string(),
    };
    match cx.language() {
        Language::English => format!("{day}, {time}"),
        Language::Chinese => format!("{day} {time}"),
    }
}

impl Review {
    pub fn new(run: Run, card: AdminReview, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let now = cx.clock().now().timestamp().as_millisecond();
        let left = Duration::from_millis((card.expires_at as i64 - now).max(0) as u64);
        // The card says that it is over when it is, and not only the next time it is drawn.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left).await;
            _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        let back = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.look(cx);
                this.compare(cx);
            }
        });
        let request = card.forward.as_ref();
        let request = request.and_then(|forward| forward.request.clone());
        let mut this = Self {
            run,
            card,
            state: State::Ready,
            request,
            stands: None,
            left: None,
            outcome: None,
            _watched: vec![back, cx.follow(&REQUESTS, Self::look)],
        };
        this.look(cx);
        this
    }

    fn expired(&self, cx: &App) -> bool {
        self.card.expires_at <= cx.clock().now().timestamp().as_millisecond() as f64
    }

    /// How the request that was sent stands now.
    fn look(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.request.clone() else {
            return;
        };
        let input = RequestGetInput { id: id.clone() };
        cx.call::<RequestGet>(input, move |this, answer, cx| {
            let me = Workspace::of(cx).me.user.id.clone();
            let known = answer.ok().filter(|request| {
                let about = request.resource.as_ref();
                request.id == id
                    && request.asker.id == me
                    && request.capability.as_deref() == Some(ASKS)
                    && request.kind == "confirmation"
                    && request.action.as_deref() == Some(APPLIES)
                    && about.is_some_and(|about| PAGES.contains(&about.id.as_str()))
            });
            this.stands = known.map(|request| request.state.into());
            if this.stands.is_none() {
                this.state = State::Unavailable;
            }
            cx.notify();
        });
    }

    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let forward = self.card.forward.clone();
        if forward.is_some() && self.state == State::Ready {
            self.state = State::Preview;
            return cx.notify();
        }
        self.state = State::Opening;
        cx.notify();
        let run = self.run.id.clone();
        if let Some(forward) = forward {
            let input = AdminreviewSendInput {
                id: run,
                r#ref: forward.r#ref.clone(),
            };
            return cx.work_in(
                window,
                move |api| api.call_once::<AdminreviewSend>(&input, &forward.r#ref),
                |this, answer, _, cx| {
                    match answer {
                        Ok(sent) => {
                            this.request = Some(sent.id);
                            this.state = State::Ready;
                            this.look(cx);
                        }
                        Err(_) => this.state = State::Unavailable,
                    }
                    cx.notify();
                },
            );
        }
        // What the person may see there can have changed since the answer: it is asked for anew.
        self.fresh(cx, |this, card, cx| {
            let page = card.as_ref().and_then(|card| card.page.as_deref());
            let page = page.filter(|page| page.starts_with("#/admin/"));
            let page = page.and_then(|page| Route::parse(page, ""));
            match page {
                Some(page) => {
                    this.state = State::Ready;
                    this.left = Some(card.and_then(|card| card.revision));
                    this.outcome = None;
                    open_in_browser(&page, cx);
                }
                None => this.state = State::Unavailable,
            }
            cx.notify();
        });
    }

    /// Whether something is different since the person went to the page.
    fn compare(&mut self, cx: &mut Context<Self>) {
        let Some(before) = self.left.take().filter(|_| !self.expired(cx)) else {
            return;
        };
        self.fresh(cx, move |this, card, cx| {
            let now = card.filter(|card| card.page.is_some());
            let now = now.and_then(|card| card.revision);
            this.outcome = Some(match (before, now) {
                (Some(before), Some(now)) if before == now => "copilot.review.unchanged",
                (Some(_), Some(_)) => "copilot.review.changed",
                _ => "copilot.adminControls.outcome.unavailable",
            });
            cx.notify();
        });
    }

    /// The card as the workspace has it now, unless it is over or another one.
    fn fresh(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Option<AdminReview>, &mut Context<Self>) + 'static,
    ) {
        let input = RunReadInput {
            id: self.run.id.clone(),
            check_review: Some(true),
            ..Default::default()
        };
        cx.call::<RunRead>(input, move |this, answer: Result<_, CallError>, cx| {
            let run = answer.ok().map(|answer| answer.run);
            let run = run.filter(|run| run.id == this.run.id && run.state == "done");
            let card = run.and_then(|run| run.admin_review);
            let card = card.filter(|card| card.expires_at == this.card.expires_at);
            then(this, card, cx);
        });
    }

    /// What was sent to another administrator, and what they said.
    fn receipt(&self, request: &str, cx: &App) -> Vec<AnyElement> {
        let stands = self.stands.as_ref();
        let words = stands.map(|state| cx.text(&format!("copilot.handoff.{state}")));
        let words = words.map(|words| said(words).into_any_element());
        let link = format!("#/requests/{request}");
        let look = chip("review-request", cx)
            .role(Role::Link)
            .aria_label(cx.text("copilot.ask.open"))
            .child(cx.text("copilot.ask.open"))
            .on_click(move |_, window, cx| open_link(&link, window, cx));
        let look = look.named("review-request").into_any_element();
        words.into_iter().chain([look]).collect()
    }
}

fn said(words: SharedString) -> impl IntoElement {
    div()
        .id("review-state")
        .relative()
        .role(Role::Status)
        .child(words)
        .named("review-state")
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let organization = Workspace::of(cx).me.workspace.as_ref();
        let organization = organization.map_or("", |workspace| &workspace.name);
        let began = exactly(self.run.started_at as i64, cx);
        let title = format!("{organization} \u{b7} {began}");
        let preview = self.card.forward.as_ref();
        let preview = preview.filter(|_| self.state == State::Preview);
        let text = preview.map_or(&self.run.answer, |forward| &forward.preview);
        let key = SharedString::from(format!("review-{}", self.run.id));
        let text = markdown(key, text.clone(), cx).into_any_element();
        let status = match self.state {
            State::Cancelled => Some("copilot.cancelled"),
            _ if self.expired(cx) => Some("copilot.daily.expired"),
            State::Unavailable => Some("copilot.adminControls.outcome.unavailable"),
            _ => None,
        };
        let outcome = self.outcome.filter(|_| status.is_none());
        let outcome = outcome.map(|outcome| said(cx.text(outcome)).into_any_element());
        let foot = match (&self.request, status) {
            (Some(_), _) if self.state == State::Unavailable => {
                let words = cx.text("copilot.adminControls.outcome.unavailable");
                vec![said(words).into_any_element()]
            }
            (Some(request), _) => self.receipt(request, cx),
            (None, Some(status)) => vec![said(cx.text(status)).into_any_element()],
            (None, None) => {
                let opening = self.state == State::Opening;
                let label = match self.state {
                    State::Preview => cx.text("copilot.reminder.send"),
                    _ => self.card.action.clone().into(),
                };
                let go = button("admin-review")
                    .primary()
                    .flex_grow(1.)
                    .label(label)
                    .loading(opening)
                    .waits(opening, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.go(window, cx)));
                let cancel = bare(button("review-cancel"), cx)
                    .flex_grow(1.)
                    .label(cx.text("copilot.daily.cancel"))
                    .disabled(opening)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state = State::Cancelled;
                        cx.notify();
                    }));
                let actions = row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(go.named("admin-review"))
                    .child(cancel.named("review-cancel"));
                vec![actions.into_any_element()]
            }
        };
        column()
            .w_full()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(16.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .child(head("admin_panel_settings", title, cx))
            .child(text)
            .children(outcome)
            .children(foot)
    }
}
