//! What the person tells the workspace's administrators about the product: a fault, a wish, what is hard to use. It
//! names nobody unless they say so, and what goes along is listed before it does. The page's is `FeedbackDialog.tsx` of
//! `platform/client-core`.

mod shot;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, Render, Role, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    WindowExt,
    button::ButtonVariants,
    input::TextareaState,
    input::{InputEvent, InputState},
};
use ows_api::admin::{
    FeedbackSubmit, FeedbackSubmitInput,
    feedback_submit::{ClientInfo, Feedback as Sent},
};
use ows_ui::{
    Calls, Look, Named, Paints, Sides, Words, Workspace,
    fields::tick,
    parts::{Pressed, Waits, area, bare, button, column, framed, input, large, quiet, row, symbol},
    pick::choice_field,
};
use shot::{Shot, Told};

const CATEGORIES: [&str; 4] = ["bug", "suggestion", "usability", "other"];
/// The longest summary and the longest text, as the server has them.
const SUMMARY: usize = 200;
const DETAILS: usize = 8_000;
/// How far an address goes along with it: the app it is in, and none of what is opened there.
const LONGEST_PATH: usize = 200;

struct Feedback {
    category: &'static str,
    summary: Entity<InputState>,
    details: Entity<TextareaState>,
    /// Where the person was when they opened it.
    path: String,
    named: bool,
    /// Whether what goes along is unfolded.
    open: bool,
    sending: bool,
    failed: Option<SharedString>,
    sent: Option<Sent>,
    shot: Option<Shot>,
    /// Whether a picture is made into the one that goes along.
    reading: bool,
    trouble: Told,
    _heard: Subscription,
}

pub fn ask(window: &mut Window, cx: &mut App) {
    let at = Workspace::at(cx);
    let path = at.map_or_else(|| "#/".to_owned(), |at| path_of(&at.path));
    let summary = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(cx.text("shell.feedback.summaryPlaceholder"))
            .validate(|text, _| text.chars().count() <= SUMMARY)
    });
    let details = cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(4, 10)
            .placeholder(cx.text("shell.feedback.detailsPlaceholder"))
    });
    let view = cx.new(|cx: &mut Context<Feedback>| {
        cx.on_release(Feedback::remove).detach();
        Feedback {
            category: CATEGORIES[0],
            _heard: cx.subscribe(&summary, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            summary,
            details,
            path,
            named: false,
            open: false,
            sending: false,
            failed: None,
            sent: None,
            shot: None,
            reading: false,
            trouble: None,
        }
    });
    let changed = view.clone();
    let details = view.read(cx).details.clone();
    cx.observe(&details, move |_, cx| {
        changed.update(cx, |_, cx| cx.notify())
    })
    .detach();
    open(view, window, cx);
}

/// Shows it, also again with everything that was written.
fn open(view: Entity<Feedback>, window: &mut Window, cx: &mut App) {
    let title = cx.text("shell.feedback");
    let first = view.read(cx).summary.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        framed(dialog, title.clone(), 760.).child(view.clone())
    });
    first.update(cx, |first, cx| first.focus(window, cx));
}

/// The app that is open, by its address without the ids of what is open in it.
fn path_of(path: &[String]) -> String {
    let app = path.first().map(String::as_str).unwrap_or_default();
    let app: String = app.chars().take(LONGEST_PATH).collect();
    format!("#/{app}")
}

impl Feedback {
    fn words(&self, cx: &App) -> (String, String) {
        let summary = self.summary.read(cx).value().trim().to_owned();
        let details = self.details.read(cx).value().trim().to_owned();
        (summary, details.chars().take(DETAILS).collect())
    }
    fn display(window: &Window, cx: &App) -> (String, &'static str, &'static str) {
        let size = window.viewport_size();
        let size = format!("{:.0}x{:.0}", f32::from(size.width), f32::from(size.height));
        let mode = if cx.global::<Look>().dark {
            "dark"
        } else {
            "light"
        };
        (size, cx.language().tag(), mode)
    }
    fn send(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (summary, details) = self.words(cx);
        if self.sending || self.reading || summary.is_empty() || details.is_empty() {
            return;
        }
        let (viewport, locale, theme) = Self::display(window, cx);
        (self.sending, self.failed) = (true, None);
        let input = FeedbackSubmitInput {
            category: self.category.into(),
            summary,
            description: details,
            page_path: self.path.clone(),
            include_reporter: Some(self.named),
            client_info: Some(ClientInfo {
                viewport: Some(viewport),
                locale: Some(locale.into()),
                theme: Some(theme.into()),
            }),
            screenshot_edited: self.shot.as_ref().map(|shot| shot.edited),
            screenshot_data_url: self.shot.as_ref().map(Shot::address),
        };
        cx.call_in::<FeedbackSubmit>(window, input, |this, answer, _, cx| {
            this.sending = false;
            match answer {
                Ok(sent) => this.sent = Some(sent),
                Err(error) => this.failed = Some(cx.problem(&error)),
            }
        });
        cx.notify();
    }

    fn field(label: &str, field: impl IntoElement, cx: &App) -> Div {
        let label = div().font_weight(ows_ui::MEDIUM).says(cx.text(label));
        column().gap(px(6.)).child(label).child(field)
    }

    /// Everything that goes along, before it does.
    fn goes_along(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (viewport, locale, theme) = Self::display(window, cx);
        let who = if self.named {
            "shell.feedback.personalOptIn"
        } else {
            "shell.feedback.personalNone"
        };
        let lines = [
            ("labels", format!("feedback, {}", self.category).into()),
            ("route", self.path.clone().into()),
            ("screenshot", cx.text(self.picture_goes())),
            (
                "display",
                format!("{viewport} \u{b7} {locale} \u{b7} {theme}").into(),
            ),
            ("personal", cx.text(who)),
        ];
        let lines = lines.map(|(id, value): (&str, SharedString)| {
            let label = cx.text(&format!("shell.feedback.{id}"));
            row()
                .items_start()
                .gap(px(12.))
                .child(quiet(label, cx).flex_none().w(px(120.)))
                .child(div().flex_1().min_w_0().says(value))
        });
        let mark = if self.open {
            "keyboard_arrow_down"
        } else {
            "chevron_right"
        };
        let head = row()
            .id("goes-along")
            .role(Role::Button)
            .aria_label(cx.text("shell.feedback.whatWillBeSent"))
            .aria_expanded(self.open)
            .relative()
            .gap(px(8.))
            .pressed(paint.focus_ring)
            .child(symbol("lock").size(px(16.)))
            .child(
                div()
                    .flex_1()
                    .font_weight(ows_ui::MEDIUM)
                    .says(cx.text("shell.feedback.whatWillBeSent")),
            )
            .child(symbol(mark).size(px(18.)))
            .named("goes-along")
            .on_click(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                cx.notify();
            }));
        let lines = self.open.then(|| {
            column()
                .pt(px(10.))
                .gap(px(6.))
                .text_size(px(13.))
                .children(lines)
        });
        column()
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .child(head)
            .children(lines)
    }

    fn form(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let this = cx.entity().downgrade();
        let pastes = |cx: &Context<Self>| {
            let this = cx.weak_entity();
            move |item: &ClipboardItem, _: &mut Window, cx: &mut App| {
                let pasted = this.update(cx, |this, cx| this.paste(item, cx));
                pasted.unwrap_or(false)
            }
        };
        let offers = CATEGORIES.map(|id| (id, cx.text(&format!("shell.feedback.category.{id}"))));
        let category = choice_field(
            "category",
            &self.category,
            offers.into(),
            move |chosen, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    // What is on its way keeps what it says.
                    if !this.sending {
                        this.category = chosen;
                    }
                    cx.notify();
                });
            },
        );
        let category = Self::field("shell.feedback.category", category, cx).w(px(180.));
        let summary = div()
            .relative()
            .child(
                input(&self.summary, cx)
                    .disabled(self.sending)
                    .on_paste(pastes(cx)),
            )
            .named("summary");
        let summary = Self::field("shell.feedback.summary", summary, cx)
            .flex_1()
            .min_w_0();
        let details = div()
            .relative()
            .child(
                area(&self.details, cx)
                    .disabled(self.sending)
                    .on_paste(pastes(cx)),
            )
            .named("details");
        let this = cx.entity().downgrade();
        let named = tick(
            "with-name",
            cx.text("shell.feedback.includeReporter"),
            self.named,
            self.sending,
            move |on, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.named = on;
                    cx.notify();
                });
            },
        );
        let (first, second) = self.words(cx);
        let waits = self.sending || self.reading || first.is_empty() || second.is_empty();
        let failed = self.failed.clone();
        let failed = failed.map(|text| ows_ui::fields::problem(text, cx).into_any_element());
        let label = if self.sending {
            "shell.feedback.sending"
        } else {
            "shell.feedback"
        };
        let buttons = row()
            .justify_to_end()
            .gap(px(8.))
            .child(
                bare(button("cancel"), cx)
                    .label(cx.text("ui.cancel"))
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .named("feedback-cancel"),
            )
            .child(
                button("send")
                    .primary()
                    .label(cx.text(label))
                    .loading(self.sending)
                    .waits(waits, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .named("feedback-send"),
            );
        let mut parts = vec![
            quiet(cx.text("shell.feedback.lead"), cx).into_any_element(),
            row()
                .items_start()
                .gap(px(12.))
                .child(category)
                .child(summary)
                .into_any_element(),
            Self::field("shell.feedback.details", details, cx).into_any_element(),
            self.draw_shot(cx).into_any_element(),
            named.into_any_element(),
            self.goes_along(window, cx).into_any_element(),
        ];
        parts.extend(failed);
        parts.push(buttons.into_any_element());
        parts
    }

    fn thanks(sent: &Sent, cx: &App) -> Vec<AnyElement> {
        let paint = cx.paint();
        let badge = |text: &String| {
            div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(paint.surface_container)
                .text_size(px(12.))
                .line_height(px(16.))
                .says(text.clone())
        };
        let who = if sent.reporter_included {
            "shell.feedback.sentWithReporter"
        } else {
            "shell.feedback.sentAnonymous"
        };
        let head = row()
            .gap(px(8.))
            .child(
                large("check_circle")
                    .size(px(24.))
                    .text_color(paint.success),
            )
            .child(
                div()
                    .font_weight(ows_ui::MEDIUM)
                    .says(cx.text("shell.feedback.sentTitle")),
            );
        let close = button("close")
            .primary()
            .label(cx.text("ui.close"))
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("feedback-close");
        vec![
            head.into_any_element(),
            quiet(cx.text("shell.feedback.sentLead"), cx).into_any_element(),
            row()
                .flex_wrap()
                .gap(px(6.))
                .child(badge(&sent.id))
                .children(sent.labels.iter().map(badge))
                .into_any_element(),
            quiet(cx.text(who), cx).into_any_element(),
            row().justify_to_end().child(close).into_any_element(),
        ]
    }
}

impl Render for Feedback {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = match self.sent.clone() {
            Some(sent) => Self::thanks(&sent, cx),
            None => self.form(window, cx),
        };
        column().gap(px(16.)).children(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_tells_the_app_alone() {
        let path = |parts: &[&str]| {
            let parts: Vec<_> = parts.iter().map(|part| (*part).to_owned()).collect();
            path_of(&parts)
        };
        assert_eq!(path(&["chat", "room", "4711"]), "#/chat");
        assert_eq!(path(&[]), "#/");
    }
}
