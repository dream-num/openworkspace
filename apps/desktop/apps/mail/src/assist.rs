//! What Mail brings into the workspace's assistant beside it: its questions about the mail, as a tool that opens there,
//! and what an empty conversation begins with. Without that assistant, and in a window of its own, the questions stand
//! in a pane of Mail's. On the page it is `mailTool` and `assistantStarters` of `WebMail.tsx`.

use crate::{
    Mail, View,
    help::panel::{About, Closed, Panel},
    mailboxes::{can_read, can_send},
    search,
};
use gpui::{App, AppContext, Context, SharedString, Window};
use ows_ui::{
    Language, When, Words,
    beside::{self, Offers, Starter, Starters, Surface, Tool},
};
use serde_json::json;
use std::rc::Rc;

/// What an empty conversation begins with.
#[derive(Clone, Copy, PartialEq)]
enum Begins {
    /// With help for the mail that is being written, which has words already or none.
    Writing {
        written: bool,
    },
    /// With a narrower search. Not every mailbox can tell which mail has files.
    Search {
        files: bool,
    },
    /// With questions.
    Conversation,
    Inbox,
}
/// What was offered last. It is said again only where it changed.
#[derive(PartialEq)]
pub(crate) struct Offered {
    language: Language,
    tool: bool,
    begins: Option<Begins>,
    surface: Option<Surface>,
}

impl Mail {
    /// What questions are about now: a mailbox, and the conversation of it that is open. Whoever writes looks at the
    /// mailbox, as on the page.
    pub(crate) fn asks(&self, cx: &App) -> Option<About> {
        let assistant = self.status.ready()?.assistant.as_ref()?;
        let (mailbox, message) = match &self.reading {
            Some(reading) => {
                let reading = reading.read(cx);
                let thread = reading.thread().filter(|_| self.composer.is_none());
                let message = thread.and_then(|thread| {
                    Some((thread.messages.last()?.id.clone(), thread.subject.clone()))
                });
                (reading.mailbox(), message)
            }
            None => (self.mailbox.as_str(), None),
        };
        let reads = can_read(self.mailbox_of(mailbox)?);
        let may = assistant.state == "ready" && reads && self.problem.is_none();
        may.then(|| (mailbox.to_owned(), message))
    }
    /// Whether the questions are open, in the assistant or in Mail's own pane.
    pub(crate) fn is_asking(&self, window: &Window, cx: &App) -> bool {
        if self.within {
            beside::now(window, cx).read(cx).tool().is_some()
        } else {
            self.panel.is_some()
        }
    }

    /// Opens the questions, or closes them.
    pub(crate) fn turn_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.within {
            let open = !self.is_asking(window, cx);
            return beside::use_tool(open, window, cx);
        }
        if self.panel.take().is_none() {
            let Some(about) = self.asks(cx) else { return };
            let panel = cx.new(|cx| Panel::new(about, true, window, cx));
            let closed = cx.subscribe(&panel, |this, _, _: &Closed, cx| {
                this.panel = None;
                cx.notify();
            });
            self.panel = Some((panel, closed));
        }
        cx.notify();
    }

    /// Tells the questions what is open, and the workspace's assistant what Mail brings, where that changed.
    pub(crate) fn tell_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.within = self.from.is_none() && beside::assistant(window, cx);
        let about = self.asks(cx);
        if !self.within {
            (self.tool, self.offered) = (None, None);
            match (&self.panel, about) {
                (Some((panel, _)), Some(about)) => {
                    panel.update(cx, |panel, cx| panel.look_at(about, cx));
                }
                _ => self.panel = None,
            }
            return;
        }
        self.panel = None;
        match (&self.tool, about) {
            (Some(tool), Some(about)) => tool.update(cx, |tool, cx| tool.look_at(about, cx)),
            (None, Some(about)) => {
                self.tool = Some(cx.new(|cx| Panel::new(about, false, window, cx)));
            }
            (_, None) => self.tool = None,
        }
        let offered = self.offers(cx);
        let now = beside::now(window, cx);
        let now = now.read(cx);
        // Another app may have offered something of its own since.
        let here = now.at.as_ref().and_then(|at| at.part(0)) == Some("mail");
        let heard = !here || now.offered().is_some();
        if heard && self.offered.as_ref() == Some(&offered) {
            return;
        }
        let offers = Offers {
            of: "mail",
            tool: self.tool.clone().map(|tool| Tool {
                label: cx.text("mail.ai.ask.title"),
                content: tool.into(),
            }),
            starters: offered.begins.map(|begins| Self::starters(begins, cx)),
            surface: offered.surface.clone(),
        };
        self.offered = Some(offered);
        window.defer(cx, move |window, cx| beside::offer(offers, window, cx));
    }
    /// Draws again where what is written or read changes what the assistant is told.
    pub(crate) fn heed(&self, cx: &mut Context<Self>) {
        if self.offered.is_some() && self.offered != Some(self.offers(cx)) {
            cx.notify();
        }
    }

    fn offers(&self, cx: &App) -> Offered {
        Offered {
            language: cx.language(),
            tool: self.asks(cx).is_some(),
            begins: self.begins(cx),
            surface: self.surface(),
        }
    }
    /// Where the person is in their mail. "My inbox" is the one that is open, where it is their own.
    fn surface(&self) -> Option<Surface> {
        let mailbox = self.current().filter(|mailbox| can_read(mailbox))?;
        let is_own = mailbox.kind == "personal" && self.view == View::Inbox;
        Some(Surface {
            id: if is_own { "mail:inbox" } else { "mail:mailbox" },
            shows: is_own.then(|| json!({ "mailbox": mailbox.address })),
        })
    }
    fn begins(&self, cx: &App) -> Option<Begins> {
        if let Some(composer) = &self.composer {
            let composer = composer.read(cx);
            let sends = can_send(self.mailbox_of(composer.mailbox())?);
            let written = composer.asks_for_help(cx).filter(|_| sends)?;
            return Some(Begins::Writing { written });
        }
        if let (View::Search(text), None) = (&self.view, &self.reading) {
            let mailbox = self.current()?;
            let mut conditions = mailbox.conditions.iter().flatten();
            let refused = conditions.any(|one| one.condition == "hasAttachment" && !one.available);
            let asked = search::parse(text, &cx.clock().zone).has_attachment;
            let may = can_read(mailbox) && self.problem.is_none();
            return may.then_some(Begins::Search {
                files: !refused && asked.is_none(),
            });
        }
        let (_, message) = self.asks(cx)?;
        match (&self.reading, message) {
            (None, _) => Some(Begins::Inbox),
            (Some(_), Some(_)) => Some(Begins::Conversation),
            // It is still being read.
            (Some(_), None) => None,
        }
    }

    fn starters(begins: Begins, cx: &Context<Self>) -> Starters {
        const OPTIONS: (&str, &str) = ("options", "mail.web.searchOptions");
        const FILES: (&str, &str) = ("attachments", "mail.starters.attachments");
        let (intro, actions): (&str, &[(&'static str, &str)]) = match begins {
            Begins::Writing { written: false } => {
                ("mail.writing.prompt", &[("write", "mail.writing.title")])
            }
            Begins::Writing { written: true } => (
                "mail.starters.compose",
                &[
                    ("polish", "mail.ai.refine.polish"),
                    ("formalize", "mail.ai.refine.formalize"),
                    ("shorten", "mail.ai.refine.shorten"),
                ],
            ),
            Begins::Search { files: true } => ("mail.starters.search", &[OPTIONS, FILES]),
            Begins::Search { files: false } => ("mail.starters.search", &[OPTIONS]),
            Begins::Conversation => (
                "mail.starters.thread",
                &[("actions", "mail.starters.actions")],
            ),
            Begins::Inbox => (
                "mail.starters.inbox",
                &[
                    ("recent", "mail.starters.recent"),
                    ("replies", "mail.starters.replies"),
                    ("deadlines", "mail.starters.deadlines"),
                ],
            ),
        };
        let actions = actions.iter().map(|&(name, text)| {
            let (mail, label) = (cx.entity().downgrade(), cx.text(text));
            let asked = label.clone();
            Starter {
                name,
                label,
                run: Rc::new(move |window, cx| {
                    let _ = mail.update(cx, |mail, cx| {
                        mail.start(begins, name, asked.clone(), window, cx);
                    });
                }),
            }
        });
        Starters {
            intro: Some(cx.text(intro)),
            actions: actions.collect(),
        }
    }
    fn start(
        &mut self,
        begins: Begins,
        name: &'static str,
        question: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(begins, Begins::Conversation | Begins::Inbox) {
            if let Some(tool) = &self.tool {
                tool.update(cx, |tool, cx| tool.begin(question, window, cx));
                beside::use_tool(true, window, cx);
            }
            return;
        }
        beside::close(window, cx);
        // Where the panel closes, the focus goes back to the app: what is opened now takes it after that.
        let this = cx.entity();
        window.defer(cx, move |window, cx| {
            this.update(cx, |this, cx| match &this.view {
                _ if matches!(begins, Begins::Writing { .. }) => {
                    if let Some(composer) = &this.composer {
                        composer.update(cx, |composer, cx| composer.open_writing(name, window, cx));
                    }
                }
                View::Search(text) if name == "attachments" => {
                    let zone = &cx.clock().zone;
                    let mut query = search::parse(text, zone);
                    query.has_attachment = Some(true);
                    let text = search::text(&query, zone);
                    this.search_for(&text, window, cx);
                }
                View::Search(_) if this.options.is_none() => this.turn_options(window, cx),
                _ => {}
            });
        });
    }
}
