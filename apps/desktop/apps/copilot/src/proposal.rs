//! An answer that is meant for one place: a reply for the draft of a conversation, a summary for the top of a
//! document. It is shown as it will read there, and goes there only when the person says so. The page's are the review
//! cards of `TurnView` in `modules/copilot/client/Conversation.tsx`.

use crate::{
    composer::{Action, Message},
    highlight::draft_in_chat,
    notices::head,
    on_screen::OnScreen,
    shown::framed,
    talk::Talk,
};
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*,
    px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::{
    copilot::{FeedbackSignal, FeedbackSignalInput},
    office::{DocWrite, DocWriteInput, VersionCurrent, VersionCurrentInput},
};
use ows_client::CallError;
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{button, row, toast_note, toast_problem},
};
use serde_json::json;

/// The shortcut that writes one.
const SUMMARY: &str = "inlineDocumentSummary";

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Reply {
        room: String,
        thread: Option<String>,
    },
    /// The document, and the version of it that was read for the summary.
    Summary { file: String, revision: i64 },
}
impl What {
    /// What the answer to a question will be meant for.
    pub fn of(message: &Message) -> Option<Self> {
        let about = message.about.as_ref()?;
        match message.action? {
            Action::Chat("draftChatReply") => {
                let (room, thread) = about.conversation()?;
                Some(Self::Reply {
                    room: room.to_owned(),
                    thread: thread.map(str::to_owned),
                })
            }
            Action::Doc(SUMMARY) => {
                let place = about.context.view_state.as_ref()?;
                Some(Self::Summary {
                    file: about.context.resources.first()?.id.clone(),
                    revision: place["inlineSummary"]["revision"].as_i64()?,
                })
            }
            _ => None,
        }
    }
}

pub struct Proposal {
    what: What,
    stands: Stands,
}
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    Offered,
    /// It is on its way to its place.
    Goes,
    Taken,
    /// What kept it from its place, as a text.
    Failed(&'static str),
    Dropped,
}
impl Proposal {
    pub fn new(what: What) -> Self {
        Self {
            what,
            stands: Stands::Offered,
        }
    }
    pub fn is_dropped(&self) -> bool {
        self.stands == Stands::Dropped
    }
}

/// Tells the workspace what became of something its assistant made. Nobody waits for it, and nobody hears if it fails.
pub fn signal<T: 'static>(
    output: &str,
    kind: &'static str,
    what: &'static str,
    cx: &mut Context<T>,
) {
    let input = FeedbackSignalInput {
        output_id: output.to_owned(),
        signal: what.into(),
        output_kind: Some(kind.into()),
        channel: Some("desktop".into()),
        ..Default::default()
    };
    cx.call::<FeedbackSignal>(input, |_, _, _| {});
}

impl Talk {
    /// A summary belongs to the version of the document that was read for it: which one that is, is asked first.
    pub fn suggest_summary(
        &mut self,
        prompt: String,
        about: OnScreen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(file) = about.context.resources.first() else {
            return;
        };
        let input = VersionCurrentInput {
            id: file.id.clone(),
        };
        cx.call_in::<VersionCurrent>(window, input, move |this, answer, window, cx| {
            let revision = match answer {
                Ok(version) => version.native_revision,
                Err(error) => return toast_problem(&error, window, cx),
            };
            let Some(revision) = revision else {
                return toast_note(cx.text("copilot.docDraft.blocked.standalone"), window, cx);
            };
            let mut about = about;
            let place = json!({ "inlineSummary": { "revision": revision } });
            about.context.view_state = Some(place);
            this.suggest(prompt, Some(about), Some(Action::Doc(SUMMARY)), window, cx);
        });
    }

    /// Whether the person can still see where a reply would go. On the assistant's own page they go there themselves.
    fn is_there(&self, room: &str, thread: Option<&str>, cx: &gpui::App) -> bool {
        let composer = self.composer.read(cx);
        let Some(now) = &composer.beside else {
            return true;
        };
        let at = now.read(cx).at.as_ref();
        at.is_some_and(|at| {
            (at.part(0), at.part(1), at.part(2)) == (Some("chat"), Some("c"), Some(room))
                && at.part(3).and(at.part(4)) == thread
        })
    }

    /// The answer as it will read in its place, and what can be done with it.
    pub fn proposed(&self, at: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let run = &self.rows[at].turn.run;
        let proposal = self.proposals.get(&run.id)?;
        if proposal.is_dropped() || run.answer.trim().is_empty() {
            return None;
        }
        let (stands, done) = (proposal.stands, run.state == "done");
        let (icon, title) = match proposal.what {
            What::Reply { .. } => ("comment", "copilot.review.reply"),
            What::Summary { .. } => ("description", "copilot.review.summary"),
        };
        let goes = stands == Stands::Goes;
        let offered = done && stands != Stands::Taken;
        let takes = |words: &str, id: &'static str, cx: &mut Context<Self>| {
            let run = run.id.clone();
            button(id)
                .primary()
                .label(cx.text(words))
                .loading(goes)
                .disabled(goes)
                .on_click(cx.listener(move |this, _, window, cx| this.take(&run, window, cx)))
                .named(id)
                .flex_auto()
        };
        let actions = match &proposal.what {
            What::Reply { room, thread } if offered => {
                let there = self.is_there(room, thread.as_deref(), cx);
                there.then(|| row().child(takes("copilot.chat.insertReply", "use-reply", cx)))
            }
            What::Summary { .. } if offered => {
                let dropped = run.id.clone();
                let drops = button("drop-summary")
                    .label(cx.text("copilot.doc.discardSummary"))
                    .disabled(goes)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.stands(&dropped, Stands::Dropped, cx);
                    }))
                    .named("drop-summary")
                    .flex_auto();
                let takes = takes("copilot.doc.acceptSummary", "take-summary", cx);
                Some(row().flex_wrap().gap(px(8.)).child(takes).child(drops))
            }
            _ => None,
        };
        let said = match (stands, &proposal.what) {
            (Stands::Taken, What::Reply { .. }) => Some("copilot.chat.insertedReply"),
            (Stands::Taken, What::Summary { .. }) => Some("copilot.doc.summarySaved"),
            (Stands::Failed(why), _) => Some(why),
            _ => None,
        };
        let said = said.map(|words| {
            div()
                .id("proposal-stands")
                .relative()
                .role(gpui::Role::Status)
                .text_color(cx.paint().on_surface_variant)
                .says(cx.text(words))
                .named("proposal-stands")
        });
        // It is shown as the words that go there. Only what is said in the conversation is Markdown.
        let words = div()
            .px(px(4.))
            .line_height(px(22.))
            .child(SharedString::from(run.answer.trim()));
        let card = framed(cx)
            .relative()
            .gap(px(12.))
            .child(head(icon, cx.text(title), cx))
            .child(words)
            .children(actions)
            .children(said);
        Some(card.named("proposal").into_any_element())
    }

    fn stands(&mut self, run: &str, stands: Stands, cx: &mut Context<Self>) {
        if let Some(proposal) = self.proposals.get_mut(run) {
            proposal.stands = stands;
        }
        self.remeasure(run);
        cx.notify();
    }

    fn take(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.rows.iter().find(|row| row.turn.run.id == id);
        let words = row.map(|row| row.turn.run.answer.trim().to_owned());
        let what = self.proposals.get(id).map(|one| one.what.clone());
        let (Some(words), Some(what)) = (words, what) else {
            return;
        };
        let run = id.to_owned();
        match what {
            What::Reply { room, thread } => {
                let fits = draft_in_chat(&room, thread.as_deref(), &words, Some(&run), cx);
                if fits {
                    signal(&run, "copilot_answer", "inserted", cx);
                }
                let stands = match fits {
                    true => Stands::Taken,
                    false => Stands::Failed("copilot.chat.replyTooLong"),
                };
                self.stands(&run, stands, cx);
            }
            What::Summary { file, revision } => {
                self.stands(&run, Stands::Goes, cx);
                let input = DocWriteInput {
                    id: file,
                    text: words,
                    mode: Some("summary".into()),
                    summary_revision: Some(revision),
                    ..Default::default()
                };
                let once = format!("copilot-inline-summary:{run}");
                cx.work_in(
                    window,
                    move |api| api.call_once::<DocWrite>(&input, &once),
                    move |this, answer, _, cx| {
                        let stands = match answer {
                            Ok(_) => Stands::Taken,
                            Err(CallError::Refused(refused))
                                if ["conflict", "precondition_failed"]
                                    .contains(&refused.code.as_str()) =>
                            {
                                Stands::Failed("copilot.doc.summaryChanged")
                            }
                            Err(_) => Stands::Failed("copilot.doc.summaryFailed"),
                        };
                        if stands == Stands::Taken {
                            signal(&run, "copilot_answer", "inserted", cx);
                        }
                        this.stands(&run, stands, cx);
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::copilot::run_start::{ContentRef, Context as About, Resource};

    #[test]
    fn a_reply_and_a_summary_know_where_they_go() {
        let read = |input| {
            Some(vec![ContentRef {
                input,
                ..Default::default()
            }])
        };
        let about = |provider: &str, input, shows| OnScreen {
            name: Ok("A".into()),
            part: None,
            kind: None,
            edits: true,
            protected: false,
            context: About {
                provider_id: provider.into(),
                content_refs: read(input),
                view_state: shows,
                resources: vec![Resource {
                    id: "file".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        };
        let of = |action, about| {
            What::of(&Message {
                action: Some(action),
                about: Some(about),
                ..Default::default()
            })
        };
        let thread = json!({ "conversation": "room", "thread": "root" });
        let reply = of(
            Action::Chat("draftChatReply"),
            about("chat.conversation", thread.clone(), None),
        );
        let expected = What::Reply {
            room: "room".into(),
            thread: Some("root".into()),
        };
        assert_eq!(reply, Some(expected));
        // A summary of the same conversation is only read.
        let summary = about("chat.conversation", thread, None);
        assert_eq!(of(Action::Chat("summarizeChat"), summary), None);
        let shows = json!({ "inlineSummary": { "revision": 7 } });
        let short = of(
            Action::Doc(SUMMARY),
            about("office.doc", json!({ "id": "file" }), Some(shows)),
        );
        let expected = What::Summary {
            file: "file".into(),
            revision: 7,
        };
        assert_eq!(short, Some(expected));
        let unknown = about("office.doc", json!({ "id": "file" }), None);
        assert_eq!(of(Action::Doc(SUMMARY), unknown), None);
    }
}
