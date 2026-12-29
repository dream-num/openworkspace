//! The panel beside the mail: questions about the conversation or the whole mailbox, with the messages an answer rests
//! on, and what a connected customer system knows of the people in it.

use super::Asked;
use gpui::{
    AppContext, ClickEvent, Context, Div, Entity, EventEmitter, IntoElement, Render, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Selectable,
    button::ButtonVariants,
    input::{InputEvent, InputState, TextareaState},
    scroll::ScrollableElement,
};
use ows_api::mail::{
    AiAsk, AiAskInput, AiAskOutput, AiCrmContext, AiCrmContextInput, AiCrmContextOutput,
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, Words, Workspace,
    parts::{
        HEAD, Off, Waits, Worded, column, failed, heading, icon_button, quiet, row, small_button,
        small_input, symbol, waiting,
    },
    pieces::star,
    workspace::open,
};
use serde_json::Value;

/// As long as a question may be.
const LONGEST: usize = 2000;

/// What questions are about: a mailbox, and the conversation of it that is open, by its message and its subject.
pub type About = (String, Option<(String, String)>);

/// The panel is closed.
pub struct Closed;

pub struct Panel {
    /// Whether it stands beside the mail under a head of its own. In the workspace's assistant that one has the head.
    alone: bool,
    mailbox: String,
    message: Option<(String, String)>,
    /// Whether the question is about the whole mailbox.
    whole: bool,
    question: Entity<TextareaState>,
    /// What the empty field says: it goes with what is asked about.
    hint: SharedString,
    answer: Asked<AiAskOutput>,
    crm: Loaded<AiCrmContextOutput>,
    /// Whether what the customer system knows is still to be read. It is asked once somebody looks at the panel.
    stale: bool,
    search: Entity<InputState>,
    turn: usize,
    _typed: Vec<gpui::Subscription>,
}
impl EventEmitter<Closed> for Panel {}

impl Panel {
    pub fn new(about: About, alone: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (mailbox, message) = about;
        let question = cx.new(|cx| TextareaState::new(window, cx));
        let hint = cx.text("mail.ai.crm.searchPlaceholder");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = vec![
            cx.subscribe(&question, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&search, |this, _, event, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.read_crm(cx);
                }
            }),
        ];
        Self {
            alone,
            mailbox,
            whole: message.is_none(),
            message,
            question,
            hint: SharedString::default(),
            answer: Asked::Not,
            crm: Loaded::Waiting,
            stale: true,
            search,
            turn: 0,
            _typed: typed,
        }
    }
    /// Another conversation or mailbox is open: questions are about that one now.
    pub fn look_at(&mut self, (mailbox, message): About, cx: &mut Context<Self>) {
        if self.mailbox == mailbox && self.message == message {
            return;
        }
        self.whole = message.is_none();
        self.mailbox = mailbox;
        self.message = message;
        self.answer = Asked::Not;
        self.stale = true;
        cx.notify();
    }
    /// Begins with a question that is there to be sent or changed.
    pub fn begin(&mut self, question: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.whole = self.message.is_none();
        self.answer = Asked::Not;
        self.question.update(cx, |field, cx| {
            field.set_value(question, window, cx);
            field.focus(window, cx);
        });
        cx.notify();
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let question = self.question.read(cx).value().trim().to_owned();
        if question.is_empty() || self.answer.is_going() {
            return;
        }
        self.answer = Asked::Going;
        let message = self.message.as_ref().filter(|_| !self.whole);
        let input = AiAskInput {
            include_crm_context: Some(true),
            mailbox: self.mailbox.clone(),
            message: message.map(|message| message.0.clone()),
            question: question.chars().take(LONGEST).collect(),
        };
        let about = (self.mailbox.clone(), self.message.clone());
        cx.call::<AiAsk>(input, move |this, answer, cx| {
            let same = (&about.0, &about.1) == (&this.mailbox, &this.message);
            // Another question may have been begun in the meantime.
            if same && this.answer.is_going() {
                this.answer = Asked::of(answer, cx);
                cx.notify();
            }
        });
        cx.notify();
    }
    fn read_crm(&mut self, cx: &mut Context<Self>) {
        self.stale = false;
        self.turn += 1;
        let turn = self.turn;
        let asked = self.search.read(cx).value().trim().to_owned();
        let asked = Some(asked).filter(|asked| !asked.is_empty());
        let address = asked.clone().filter(|asked| asked.contains('@'));
        let input = AiCrmContextInput {
            mailbox: Some(self.mailbox.clone()),
            message: self
                .message
                .clone()
                .map(|message| message.0)
                .filter(|_| asked.is_none()),
            query: asked.filter(|_| address.is_none()),
            email: address,
            ..Default::default()
        };
        self.crm = Loaded::Waiting;
        cx.call::<AiCrmContext>(input, move |this, answer, cx| {
            if this.turn == turn {
                this.crm.take(answer);
                cx.notify();
            }
        });
        cx.notify();
    }

    fn draw_answer(&self, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let answer = match &self.answer {
            Asked::Not => return None,
            Asked::Going => return Some(waiting(cx)),
            Asked::Failed(reason) => {
                return Some(div().text_color(paint.error).says(reason.clone()));
            }
            Asked::There(answer) => answer,
        };
        let sources = answer.citations.iter().enumerate().map(|(at, source)| {
            let route = Route::of(["mail", &source.mailbox, "all", &source.message]);
            let subject = crate::list::subject(&source.subject, cx);
            column()
                .id(("source", at))
                .relative()
                .p(px(8.))
                .rounded(px(6.))
                .bg(paint.surface)
                .cursor_pointer()
                .hover(|source| source.bg(paint.surface_hover))
                .role(gpui::Role::Link)
                .aria_label(subject.clone())
                .child(
                    div()
                        .truncate()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(ows_ui::cut::cut(subject)),
                )
                .child(quiet(source.from.clone(), cx).truncate())
                .child(
                    div()
                        .text_size(px(13.))
                        .line_clamp(3)
                        .text_ellipsis()
                        .says(source.excerpt.clone()),
                )
                .on_click(move |_, window, cx| open(route.clone(), window, cx))
                .named(format!("source {}", at + 1))
        });
        let sources: Vec<_> = sources.collect();
        let head = (!sources.is_empty()).then(|| quiet(cx.text("mail.ai.ask.citations"), cx));
        Some(
            column()
                .relative()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(paint.surface_container)
                .says(answer.answer.clone())
                .children(head)
                .children(sources)
                .named("answer"),
        )
    }

    fn draw_crm(&self, cx: &mut Context<Self>) -> Div {
        let again = icon_button("crm-refresh", "refresh", cx.text("mail.ai.crm.refresh"))
            .on_click(cx.listener(|this, _, _, cx| this.read_crm(cx)))
            .named("crm-refresh");
        let head = row()
            .justify_between()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .says(cx.text("mail.ai.crm.title")),
            )
            .child(again);
        let part = column().relative().gap(px(8.)).child(head);
        let crm = match &self.crm {
            Loaded::Waiting => return part.child(waiting(cx)),
            Loaded::Failed(error) => {
                let again = cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| this.read_crm(cx));
                return part.child(failed(error, again, cx));
            }
            Loaded::Ready(crm) => crm,
        };
        if !crm.configured {
            // Connections belong to the module of the flows, and there are none without it.
            let connects = Workspace::of(cx).has("automation");
            let reason = cx.text(if connects {
                "mail.ai.crm.unconfigured"
            } else {
                "mail.ai.crm.unavailable"
            });
            let connect = connects.then(|| {
                small_button("crm-connect")
                    .ghost()
                    .worded(cx.text("mail.ai.crm.openConnectors"))
                    .on_click(|_, window, cx| open(Route::of(["connections"]), window, cx))
                    .named("crm-connect")
            });
            return part
                .child(quiet(reason, cx))
                .children(connect.map(|connect| row().child(connect)));
        }
        let sign = symbol("search").size(px(16.));
        let sign = sign.text_color(cx.paint().on_surface_variant);
        let search = div()
            .relative()
            .child(small_input(&self.search, cx).prefix(sign))
            .named("crm-search");
        let groups = [
            (
                "contacts",
                "mail.ai.crm.contacts",
                ["title", "email", "accountName"],
            ),
            (
                "accounts",
                "mail.ai.crm.accounts",
                ["stage", "industry", ""],
            ),
            (
                "opportunities",
                "mail.ai.crm.opportunities",
                ["stage", "amount", "closeDate"],
            ),
            ("activities", "mail.ai.crm.activities", ["kind", "", ""]),
        ];
        let mut records = vec![];
        for source in &crm.results {
            for (key, title, more) in groups {
                let Some(all) = source[key].as_array().filter(|all| !all.is_empty()) else {
                    continue;
                };
                records.push(quiet(cx.text(title), cx));
                records.extend(all.iter().map(|one| {
                    let more = more.iter().filter_map(|field| words(&one[*field]));
                    let more = more.collect::<Vec<_>>().join(" \u{b7} ");
                    let name = words(&one["name"]).or_else(|| words(&one["summary"]));
                    column()
                        .child(name.unwrap_or_default())
                        .child(quiet(more, cx))
                }));
            }
        }
        let none = records
            .is_empty()
            .then(|| quiet(cx.text("mail.ai.crm.noMatches"), cx));
        part.child(search).children(records).children(none)
    }
}
fn words(value: &Value) -> Option<String> {
    match value {
        Value::String(words) => Some(words.clone()).filter(|words| !words.is_empty()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.stale {
            self.read_crm(cx);
        }
        let hint = cx.text(if self.whole {
            "mail.ai.ask.placeholder"
        } else {
            "mail.ai.ask.placeholderThread"
        });
        if self.hint != hint {
            self.hint = hint.clone();
            self.question.update(cx, |question, cx| {
                question.set_placeholder(hint, window, cx);
            });
        }
        let going = self.answer.is_going();
        let scopes = self.message.as_ref().map(|(_, subject)| {
            let scope = |name: &'static str, text: &str, whole: bool, cx: &mut Context<Self>| {
                small_button(name)
                    .selected(self.whole == whole)
                    // The one it is about still shows that while the answer is written.
                    .disabled(going && self.whole != whole)
                    .worded(cx.text(text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.whole != whole {
                            this.whole = whole;
                            this.answer = Asked::Not;
                            cx.notify();
                        }
                    }))
                    .named(name)
            };
            let subject = crate::list::subject(subject, cx).to_string();
            let about = [("subject", (&subject).into())];
            let about = (!self.whole)
                .then(|| quiet(cx.text_with("mail.ai.ask.openThread", &about), cx).truncate());
            column()
                .gap(px(6.))
                .child(
                    row()
                        .id("ask-scope")
                        .role(gpui::Role::Group)
                        .aria_label(cx.text("mail.ai.ask.scope"))
                        .gap(px(6.))
                        .child(scope("ask-thread", "mail.ai.ask.scopeThread", false, cx))
                        .child(scope("ask-mailbox", "mail.ai.ask.scopeMailbox", true, cx)),
                )
                .children(about)
        });
        let asked = !self.question.read(cx).value().trim().is_empty();
        let submit = small_button("ask")
            .primary()
            .loading(going)
            .waits(!asked || going, cx)
            .worded(cx.text(if going {
                "mail.ai.ask.working"
            } else {
                "mail.ai.ask.submit"
            }))
            .on_click(cx.listener(|this, _, _, cx| this.ask(cx)))
            .named("ask");
        let inside = column()
            .gap(px(12.))
            .p(px(16.))
            .children(scopes)
            .child(
                div()
                    .relative()
                    .child(
                        ows_ui::parts::area(&self.question, cx)
                            .h(px(72.))
                            .off(going, cx),
                    )
                    .named("question"),
            )
            .child(row().justify_to_end().child(submit))
            .children(self.draw_answer(cx))
            .child(self.draw_crm(cx))
            .children(self.alone.then(|| div().h(px(88.))));
        let head = self.alone.then(|| {
            let close = icon_button("close-panel", "close", cx.text("mail.read.close"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed)))
                .named("close-panel");
            row()
                .flex_none()
                .h(px(HEAD))
                .ps(px(14.))
                .pe(px(6.))
                .gap(px(8.))
                .child(star(18.))
                .child(heading(cx.text("mail.ai.panel.title")).flex_1())
                .child(close)
        });
        column()
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .children(head)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(inside),
            )
            .named("panel")
    }
}
