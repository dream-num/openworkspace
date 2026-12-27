//! Help with what is being written: a draft from a few words, corrections to take or leave one by one, and the same in
//! another tone. Nothing is put into the mail before it is taken.

use super::{Composer, Size};
use crate::help::ask;
use crate::known::Change;
use gpui::{
    App, Context, Div, Entity, FontWeight, HighlightStyle, InteractiveText, SharedString,
    StyledText, UnderlineStyle, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    button::{Button, ButtonVariants},
    input::{InputEvent, TextareaState},
    scroll::ScrollableElement,
    spinner::Spinner,
};
use ows_api::mail::{
    AiDraft, AiDraftInput, DraftProofread, DraftProofreadInput, DraftSuggest, DraftSuggestInput,
};
use ows_ui::{
    Answer, Calls, Named, Paints, Words,
    parts::{Worded, area, column, held, icon_mark, quiet, raised, row, small_button},
    pieces::star,
};
use std::{collections::BTreeSet, ops::Range};

/// As many letters as the server reads at once.
const PROOFREAD: usize = 4_000;
const TONES: [&str; 4] = ["formalize", "elaborate", "shorten", "polish"];

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Write,
    Correct,
    /// Into another tone: its place among them.
    Refine(usize),
}
/// What was proposed.
struct Proposal {
    way: Way,
    text: String,
    notices: Vec<String>,
    /// The text it is about, and what changes where in it, in bytes.
    of: String,
    changes: Vec<(Range<usize>, String)>,
}
#[derive(Default)]
pub struct Writing {
    open: bool,
    prompt: Option<Entity<TextareaState>>,
    going: Option<Way>,
    proposal: Option<Proposal>,
    /// The changes that are not taken.
    skipped: BTreeSet<usize>,
    problem: Option<SharedString>,
    /// Counts what is asked: an answer to something else is dropped.
    turn: usize,
    _typed: Option<gpui::Subscription>,
}

/// The server counts letters as JavaScript does.
fn in_bytes(text: &str, changes: &[Change]) -> Vec<(Range<usize>, String)> {
    let place = |units: i64| {
        let mut left = units.max(0) as usize;
        for (at, letter) in text.char_indices() {
            if left == 0 {
                return at;
            }
            left = left.saturating_sub(letter.len_utf16());
        }
        text.len()
    };
    let changes = changes.iter();
    changes
        .map(|one| (place(one.start)..place(one.end), one.replacement.clone()))
        .collect()
}
/// The text with the changes that are taken.
fn corrected(text: &str, changes: &[(Range<usize>, String)], skipped: &BTreeSet<usize>) -> String {
    let (mut out, mut from) = (String::new(), 0);
    for (at, (place, new)) in changes.iter().enumerate() {
        if skipped.contains(&at) || place.start < from {
            continue;
        }
        out.push_str(&text[from..place.start]);
        out.push_str(new);
        from = place.end;
    }
    out + &text[from..]
}

impl Composer {
    /// Whether a model can help: asked of the server, which says why not.
    fn helps(&self) -> Option<Result<(), SharedString>> {
        let writing = self.status.as_ref()?.writing.as_ref()?;
        Some(match writing.state.as_str() {
            "ready" => Ok(()),
            _ => Err(writing.reason.clone().unwrap_or_default().into()),
        })
    }
    pub(super) fn draw_help_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        // As the page does, what cannot help is not shown.
        self.helps()?.ok()?;
        let button = icon_mark("writing-help", star(20.), cx.text("mail.writing.title"));
        let button = held(button, self.writing.open, cx)
            .size(px(32.))
            .on_click(cx.listener(|this, _, window, cx| this.turn_writing(window, cx)));
        Some(button.named("writing-help"))
    }
    fn turn_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let turn = self.writing.turn + 1;
        let open = !self.writing.open;
        self.writing = Writing {
            open,
            turn,
            ..Writing::default()
        };
        if open {
            let prompt = cx.new(|cx| TextareaState::new(window, cx));
            prompt.update(cx, |prompt, cx| prompt.focus(window, cx));
            self.writing._typed = Some(cx.subscribe(&prompt, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }));
            self.writing.prompt = Some(prompt);
        }
        cx.notify();
    }

    /// Whether the mail that is written has words, where a model can help with it now.
    pub(crate) fn asks_for_help(&self, cx: &gpui::App) -> Option<bool> {
        self.helps()?.ok()?;
        Some(!self.editor.read(cx).rich().text.trim().is_empty())
    }
    /// Opens the help for the workspace's assistant: to write from a few words, or in another tone at once.
    pub(crate) fn open_writing(&mut self, way: &str, window: &mut Window, cx: &mut Context<Self>) {
        let busy = self.sending || self.done || self.opening || self.writing.going.is_some();
        if busy || !matches!(self.helps(), Some(Ok(()))) {
            return;
        }
        if self.size == Size::Small {
            self.size = Size::Docked;
        }
        if !self.writing.open {
            self.turn_writing(window, cx);
        }
        if let Some(tone) = TONES.iter().position(|tone| *tone == way) {
            self.ask_writing(Way::Refine(tone), cx);
        }
    }

    fn ask_writing(&mut self, way: Way, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).rich().text.clone();
        let prompt = self.writing.prompt.as_ref();
        let prompt = prompt.map(|prompt| prompt.read(cx).value().trim().to_owned());
        let prompt = prompt.unwrap_or_default();
        if self.writing.going.is_some() || way == Way::Write && prompt.is_empty() {
            return;
        }
        self.writing.turn += 1;
        self.writing.going = Some(way);
        self.writing.proposal = None;
        self.writing.problem = None;
        self.writing.skipped.clear();
        let turn = self.writing.turn;
        let mailbox = self.mailbox.clone();
        let subject = self.subject.read(cx).value().trim().to_owned();
        let recipients = self.everyone(cx);
        let ask = move |api: ows_client::Api| -> Answer<Proposal> {
            let (text_of, of) = (text.clone(), text);
            Ok(match way {
                Way::Write => {
                    let got = api.call::<DraftSuggest>(&DraftSuggestInput { mailbox, prompt })?;
                    Proposal {
                        way,
                        text: got.text,
                        notices: got.notices,
                        of,
                        changes: vec![],
                    }
                }
                Way::Correct => {
                    let input = DraftProofreadInput {
                        body: text_of,
                        mailbox,
                    };
                    let got = api.call::<DraftProofread>(&input)?;
                    Proposal {
                        way,
                        changes: in_bytes(&of, &got.changes),
                        text: got.text,
                        notices: got.notices,
                        of,
                    }
                }
                Way::Refine(tone) => {
                    let got = api.call::<AiDraft>(&AiDraftInput {
                        action: Some(TONES[tone].to_owned()),
                        body: Some(text_of),
                        mailbox,
                        recipients: Some(recipients).filter(|all| !all.is_empty()),
                        subject: Some(subject).filter(|subject| !subject.is_empty()),
                        ..Default::default()
                    })?;
                    Proposal {
                        way,
                        text: got.text,
                        notices: got.notices,
                        of,
                        changes: vec![],
                    }
                }
            })
        };
        cx.work(ask, move |this, answer, cx| {
            if this.writing.turn != turn {
                return;
            }
            this.writing.going = None;
            match answer {
                Ok(proposal) => this.writing.proposal = Some(proposal),
                Err(error) => this.writing.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Puts the proposal into the mail: over the text, or in place of it.
    fn take_writing(&mut self, over: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposal) = self.writing.proposal.take() else {
            return;
        };
        let text = match proposal.way {
            Way::Correct => corrected(&proposal.of, &proposal.changes, &self.writing.skipped),
            _ => proposal.text,
        };
        self.editor.update(cx, |editor, cx| {
            if over {
                let gap = match editor.rich().text.as_str() {
                    "" => "",
                    text if text.starts_with('\n') => "",
                    _ => "\n\n",
                };
                editor.put_first(&format!("{text}{gap}"), window, cx);
            } else {
                editor.write_anew(&text, window, cx);
            }
        });
        self.turn_writing(window, cx);
    }

    /// The help over the mail: what is to be written, or a proposal in place of it.
    pub(super) fn draw_writing(&self, cx: &mut Context<Self>) -> Option<Div> {
        let writing = &self.writing;
        let prompt = writing.prompt.as_ref().filter(|_| writing.open)?;
        let paint = cx.paint();
        let text = &self.editor.read(cx).rich().text;
        let (written, long) = (!text.trim().is_empty(), text.chars().count() > PROOFREAD);
        let busy = writing.going.is_some();
        let proposal = writing.proposal.as_ref();
        let way = proposal.map_or(Way::Write, |proposal| proposal.way);
        let head = |text: &str, cx: &App| div().font_weight(FontWeight::BOLD).child(cx.text(text));
        let begins = match way {
            Way::Write => column()
                .gap(px(8.))
                .child(cx.text("mail.writing.prompt"))
                .child(
                    div()
                        .relative()
                        .child(area(prompt, cx).h(px(64.)))
                        .named("writing-prompt"),
                ),
            Way::Refine(tone) => head(&format!("mail.ai.refine.{}", TONES[tone]), cx),
            Way::Correct => head("mail.writing.original", cx),
        };
        let works = writing.going.map(|way| match way {
            Way::Correct => "mail.writing.checking",
            _ => "mail.writing.working",
        });
        let works = works.map(|works| {
            row()
                .gap(px(8.))
                .child(Spinner::new().small())
                .child(quiet(cx.text(works), cx))
        });
        let too_long = (long && way == Way::Write).then(|| {
            let most = [("count", (PROOFREAD as i64).into())];
            quiet(cx.text_with("mail.writing.tooLong", &most), cx)
        });
        let problem = writing.problem.clone();
        let tones = TONES.iter().enumerate().map(|(at, tone)| {
            ask(tone, writing.going == Some(Way::Refine(at)), cx)
                .disabled(busy)
                .worded(cx.text(&format!("mail.ai.refine.{tone}")))
                .on_click(cx.listener(move |this, _, _, cx| this.ask_writing(Way::Refine(at), cx)))
                .named(format!("refine {tone}"))
        });
        let tones: Vec<_> = tones.collect();
        let tones =
            (written && way == Way::Write).then(|| row().flex_wrap().gap(px(8.)).children(tones));
        // It scrolls by itself, and what is done with a proposal stays under it, however long that is.
        let inside = column()
            .gap(px(8.))
            .p(px(16.))
            .pb(px(8.))
            .child(begins)
            .children(proposal.map(|proposal| self.draw_proposal(proposal, cx)))
            .children(works)
            .children(problem.map(|problem| div().text_color(paint.error).child(problem)))
            .children(too_long)
            .children(tones);
        Some(
            column()
                .relative()
                .occlude()
                .w_full()
                .max_h_full()
                .rounded(px(16.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .shadow(raised())
                .child(
                    div()
                        .flex_shrink(1.)
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .child(inside),
                )
                .child(
                    row()
                        .flex_none()
                        .flex_wrap()
                        .gap(px(4.))
                        .px(px(8.))
                        .pb(px(8.))
                        .children(self.writing_acts(way, busy, written && !long, cx)),
                )
                .named("writing"),
        )
    }

    /// What is done with the help: to ask for it, to take what it proposes, and to close it.
    fn writing_acts(
        &self,
        way: Way,
        busy: bool,
        corrects: bool,
        cx: &mut Context<Self>,
    ) -> Vec<Button> {
        type Do = fn(&mut Composer, &mut Window, &mut Context<Composer>);
        let act = |name: &'static str, text: &str, off: bool, act: Do| {
            small_button(name)
                .ghost()
                .text_color(cx.paint().primary)
                .disabled(off)
                .worded(cx.text(text))
                .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
                .named(name)
        };
        let writing = &self.writing;
        let proposal = writing.proposal.as_ref();
        let asked = writing.prompt.as_ref();
        let asked = asked.is_some_and(|prompt| !prompt.read(cx).value().trim().is_empty());
        let written = !self.editor.read(cx).rich().text.trim().is_empty();
        let mut all = vec![];
        if way == Way::Write {
            let off = busy || !asked;
            all.push(act("write", "mail.writing.generate", off, |this, _, cx| {
                this.ask_writing(Way::Write, cx);
            }));
            if written {
                let off = busy || !corrects;
                all.push(act(
                    "proofread",
                    "mail.writing.proofread",
                    off,
                    |this, _, cx| {
                        this.ask_writing(Way::Correct, cx);
                    },
                ));
            }
        }
        let replace: Do = |this, window, cx| this.take_writing(false, window, cx);
        let insert: Do = |this, window, cx| this.take_writing(true, window, cx);
        match proposal {
            Some(_) if way == Way::Write => {
                all.push(act("take-writing", "mail.writing.insert", false, insert));
            }
            Some(proposal) if way == Way::Correct => {
                let none = writing.skipped.len() >= proposal.changes.len();
                if !proposal.changes.is_empty() {
                    all.push(act("replace-writing", "mail.writing.apply", none, replace));
                }
            }
            Some(_) => {
                all.push(act(
                    "replace-writing",
                    "mail.ai.refine.replace",
                    false,
                    replace,
                ));
                all.push(act("take-writing", "mail.writing.insert", false, insert));
            }
            None => {}
        }
        all.push(act(
            "close-writing",
            "mail.read.close",
            false,
            Self::turn_writing,
        ));
        all
    }

    fn draw_proposal(&self, proposal: &Proposal, cx: &mut Context<Self>) -> Div {
        let notices = proposal.notices.iter();
        let notices: Vec<_> = notices.map(|notice| div().child(notice.clone())).collect();
        let shown = column().relative().gap(px(8.));
        let shown = if proposal.way == Way::Correct {
            let same = proposal.changes.is_empty();
            let result = if same {
                "mail.writing.unchanged"
            } else {
                "mail.writing.corrected"
            };
            let choose = (!same).then(|| cx.text("mail.writing.chooseCorrections"));
            let text = corrected(&proposal.of, &proposal.changes, &self.writing.skipped);
            shown
                .children(choose)
                .child(div().child(self.draw_changes(proposal, cx)))
                .child(div().font_weight(FontWeight::BOLD).child(cx.text(result)))
                .children((!same).then_some(text))
        } else {
            shown.child(proposal.text.clone())
        };
        shown.children(notices).named("proposal")
    }
    /// The text as it was, with what would change marked in it. A click takes a change or leaves it.
    fn draw_changes(&self, proposal: &Proposal, cx: &mut Context<Self>) -> InteractiveText {
        let paint = cx.paint();
        let (mut text, mut looks, mut places) = (String::new(), vec![], vec![]);
        let mut from = 0;
        for (at, (place, new)) in proposal.changes.iter().enumerate() {
            text.push_str(&proposal.of[from..place.start]);
            let taken = !self.writing.skipped.contains(&at);
            let start = text.len();
            // What only adds something has no word of its own to stand at.
            match place.is_empty() {
                true if !new.is_empty() => text.push('+'),
                _ => text.push_str(&proposal.of[place.clone()]),
            }
            let look = HighlightStyle {
                color: taken.then_some(paint.primary),
                underline: Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(if taken {
                        paint.primary
                    } else {
                        paint.on_surface_muted
                    }),
                    wavy: !taken,
                }),
                ..Default::default()
            };
            looks.push((start..text.len(), look));
            places.push(start..text.len());
            from = place.end;
        }
        text.push_str(&proposal.of[from..]);
        looks.retain(|(place, _)| !place.is_empty());
        let view = cx.entity();
        InteractiveText::new("changes", StyledText::new(text).with_highlights(looks)).on_click(
            places,
            move |at, _, cx| {
                view.update(cx, |this, cx| {
                    if !this.writing.skipped.remove(&at) {
                        this.writing.skipped.insert(at);
                    }
                    cx.notify();
                });
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrections_are_taken_one_by_one() {
        let change = |start, end, new: &str| Change {
            start,
            end,
            replacement: new.into(),
        };
        // The smile counts as two, as JavaScript counts it.
        let text = "\u{1f600} teh plan are ready";
        let changes = in_bytes(text, &[change(3, 6, "the"), change(12, 15, "is")]);
        assert_eq!(
            corrected(text, &changes, &BTreeSet::new()),
            "\u{1f600} the plan is ready"
        );
        assert_eq!(
            corrected(text, &changes, &BTreeSet::from([0])),
            "\u{1f600} teh plan is ready"
        );
    }
}
