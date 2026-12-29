//! What stands where an address leads to something the person cannot open: it does not say whether there is something,
//! and lets them ask for it. The page's `AskForAccess.tsx`.

use gpui::{
    App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString, Window,
    div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, input::InputState};
use ows_api::drive::{AccessRequest, AccessRequestInput, access_request::Access as Request};
use ows_ui::{
    Calls, MEDIUM, Named, Off, Paints, Route, Sides, Words, open,
    parts::{Waits, bare, button, column, input, quiet, row, wide},
    pick::choice_field,
    who::{Card, chip},
};

/// How wide the form is.
const WIDE: f32 = 400.;
/// The longest message the workspace takes.
const LONGEST: usize = 500;

pub struct Asking {
    pub id: String,
    role: String,
    message: Entity<InputState>,
    busy: bool,
    asked: Option<Request>,
    problem: Option<SharedString>,
}

impl Asking {
    pub fn new(id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            id,
            role: "viewer".to_owned(),
            message: cx.new(|cx| InputState::new(window, cx)),
            busy: false,
            asked: None,
            problem: None,
        }
    }
    fn ask(&mut self, cx: &mut Context<Self>) {
        let message = self.message.read(cx).value();
        let message: String = message.trim().chars().take(LONGEST).collect();
        let input = AccessRequestInput {
            id: self.id.clone(),
            role: Some(self.role.clone()),
            message: (!message.is_empty()).then_some(message),
            target_workspace: None,
        };
        (self.busy, self.problem) = (true, None);
        cx.call::<AccessRequest>(input, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(asked) => this.asked = Some(asked),
                Err(error) => {
                    this.problem = Some(cx.text(match error.code() {
                        "not_found" => "drive.askAccess.nothing",
                        "conflict" => "drive.askAccess.already",
                        _ => "drive.askAccess.failed",
                    }));
                }
            }
        });
        cx.notify();
    }
}

/// A text that needs two lines has them of one length, as the page balances it.
fn balanced(text: SharedString, cx: &App) -> Div {
    let whole = wide(&text, 14., FontWeight::NORMAL, cx);
    let line = if whole > WIDE { whole / 2. + 24. } else { WIDE };
    quiet(text, cx)
        .text_size(px(14.))
        .line_height(px(21.))
        .text_center()
        .max_w(px(line))
}
fn labeled(label: SharedString, field: impl IntoElement) -> Div {
    let label = div()
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(MEDIUM)
        .says(label);
    column().gap(px(4.)).child(label).child(field)
}

impl Asking {
    /// That it was asked, how many of those who decide have said yes, and the way to the request.
    fn draw_asked(&self, asked: &Request, cx: &App) -> Div {
        let paint = cx.paint();
        let required = asked.required_approvals.unwrap_or(1);
        let votes = asked.approvals.clone().unwrap_or_default();
        let quorum = (required > 1).then(|| {
            let progress = [
                ("approved", votes.len().into()),
                ("required", required.into()),
            ];
            let voters = votes.into_iter().map(|vote| {
                let id = SharedString::from(format!("vote {}", vote.id));
                chip(id, Card::person(vote.id, vote.name), 20., cx)
            });
            let progress = cx.text_with("drive.askAccess.quorumProgress", &progress);
            let progress = div().text_size(px(13.)).font_weight(MEDIUM).child(progress);
            column()
                .gap(px(8.))
                .py(px(10.))
                .px(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface_container_low)
                .child(progress)
                .child(row().flex_wrap().gap(px(6.)).children(voters))
        });
        let id = asked.id.clone();
        let follow = bare(button("see-request"), cx)
            .label(cx.text("drive.askAccess.follow"))
            .on_click(move |_, window, cx| open(Route::of(["requests", &id]), window, cx));
        column()
            .items_center()
            .gap(px(12.))
            .child(
                balanced(cx.text("drive.askAccess.asked"), cx)
                    .relative()
                    .named("asked"),
            )
            .children(quorum)
            .child(follow.named("see-request"))
    }
    fn draw_form(&self, cx: &mut Context<Self>) -> Div {
        let view = cx.entity();
        let offers = ["viewer", "commenter", "editor"].map(|role| {
            let label = cx.text(&format!("drive.askAccess.role.{role}"));
            (role.to_owned(), label)
        });
        let role = choice_field("ask-role", &self.role, offers.into(), move |role, _, cx| {
            view.update(cx, |this, cx| {
                this.role = role;
                cx.notify();
            });
        });
        let message = div()
            .relative()
            .child(input(&self.message, cx).off(self.busy, cx))
            .named("ask-message");
        let ask = button("ask")
            .primary()
            .w_full()
            .label(cx.text("drive.askAccess.ask"))
            .waits(self.busy, cx)
            .on_click(cx.listener(|this, _, _, cx| this.ask(cx)))
            .named("ask");
        let hint = balanced(cx.text("drive.askAccess.hint"), cx);
        column()
            .gap(px(16.))
            .child(row().justify_center().child(hint))
            .child(labeled(cx.text("drive.askAccess.role"), role))
            .child(labeled(cx.text("drive.askAccess.message"), message))
            .child(ask)
            .children(self.problem.clone().map(|text| {
                let text = div().text_color(cx.paint().error).says(text);
                row()
                    .relative()
                    .justify_center()
                    .child(text)
                    .named("ask-problem")
            }))
    }
}
impl Render for Asking {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = div()
            .relative()
            .text_size(px(22.))
            .line_height(px(28.))
            .font_weight(FontWeight::BOLD)
            .says(cx.text("drive.askAccess.unavailable"))
            .named("unavailable");
        let content = match &self.asked {
            Some(asked) => self.draw_asked(asked, cx),
            None => self.draw_form(cx),
        };
        let back = bare(button("back-to-files"), cx)
            .h(px(20.))
            .label(cx.text("drive.backToFiles"))
            .on_click(|_, window, cx| open(Route::of(["files"]), window, cx));
        column()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .py(px(28.))
            .px(px(18.))
            .child(title)
            .child(content.w(px(WIDE)).max_w_full())
            .child(back.named("back-to-files"))
    }
}
