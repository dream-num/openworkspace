//! A document out of words, its corrections, and a shorter version of it. The page's are `DocDraft.tsx`,
//! `DocProofread.tsx` and `DocCondense.tsx`.

use super::{
    DOCUMENTS, Desk, Work, act, acts, asks, asks_at_length, ids, line, lines, notices, one_of,
    preview, run, said, small, some, sources, taken, tells, title, told, version,
};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    checkbox::Checkbox,
    input::{InputState, TextareaState},
};
use ows_api::{
    drive::file_search::File,
    office::{
        DocCondense, DocCondenseInput, DocCondenseOutput, DocDraft, DocDraftInput, DocDraftOutput,
        DocPlace, DocPlaceInput, DocProofread, DocProofreadInput, DocProofreadOutput,
        doc_condense::{Block, Block2},
        doc_proofread::{AcceptedItem, Suggestion},
    },
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    board::{press, press_first, press_said},
    drive::ask_files,
    parts::{Parts, column, glyph, row},
};
use std::collections::HashSet;

/// The blocks of a document, as they are put into one.
fn blocks(made: &[Block2]) -> Vec<Block> {
    let blocks = made.iter().map(|block| Block {
        kind: block.kind.clone(),
        level: block.level,
        text: block.text.clone(),
    });
    blocks.collect()
}
/// The same as they are read.
fn read(blocks: &[Block2]) -> Vec<AnyElement> {
    let blocks = blocks.iter().map(|block| {
        let words = SharedString::from(&block.text);
        match (block.kind.as_str(), block.level.unwrap_or(2)) {
            ("heading", ..=1) => title(words).into_any_element(),
            ("heading", _) => div()
                .mt(px(4.))
                .font_weight(MEDIUM)
                .says(words)
                .into_any_element(),
            _ => div().says(words).into_any_element(),
        }
    });
    blocks.collect()
}

/// Puts what was made into the document, or in its place.
fn put_buttons<W: Work>(
    desk: &Desk<W>,
    put: fn(&mut Desk<W>, &'static str, &mut Window, &mut Context<Desk<W>>),
    cx: &Context<Desk<W>>,
) -> [gpui_component::button::Button; 2] {
    let insert = press_first("insert", "copilot.docDraft.insert", cx);
    let replace = press("replace", "copilot.docDraft.replace", cx);
    [
        act(
            desk,
            "insert",
            insert,
            true,
            move |desk, window, cx| put(desk, "insert", window, cx),
            cx,
        ),
        act(
            desk,
            "replace",
            replace,
            true,
            move |desk, window, cx| put(desk, "replace", window, cx),
            cx,
        ),
    ]
}

/// A document written from words.
pub struct Draft {
    about: Entity<TextareaState>,
    style: Entity<InputState>,
    /// A document whose headings and tone it follows.
    like: Option<File>,
    from: Vec<File>,
    made: Option<(DocDraftOutput, i64)>,
}
impl Work for Draft {
    const TITLE: &'static str = "copilot.docDraft.title";
    const MAKES: Option<&'static str> = Some("generated_doc");

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            about: lines("copilot.docDraft.example", window, cx),
            style: line("copilot.docDraft.styleExample", "", window, cx),
            like: None,
            from: vec![],
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.docDraft.drafting",
            _ => "copilot.docDraft.placing",
        }
    }
    fn sources(&mut self) -> Option<&mut Vec<File>> {
        Some(&mut self.from)
    }
    fn has_made(&self) -> bool {
        self.made.is_some()
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let made = self.made.as_ref().map(|(made, _)| {
            let like = made.sample.as_ref().map(|like| {
                let name = [("name", (&like.name).into())];
                small(cx.text_with("copilot.docDraft.matchedStyle", &name), cx)
            });
            preview("made", "copilot.docDraft.preview", cx)
                .children(read(&made.draft.blocks))
                .children(like)
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let words = match made {
            Some(_) => "copilot.docDraft.again",
            None => "copilot.docDraft.create",
        };
        let ask = press("ask-draft", words, cx);
        let ask = act(
            desk,
            "ask",
            ask,
            !told(&self.about, cx).is_empty(),
            ask_draft,
            cx,
        );
        let put = made.is_some().then(|| put_buttons(desk, put_draft, cx));
        [
            asks_at_length("about", "copilot.docDraft.about", &self.about, busy, cx),
            asks("style", "copilot.docDraft.style", &self.style, busy, cx),
            self.sample(desk, cx),
            sources(&self.from, desk, cx),
        ]
        .into_iter()
        .chain(made)
        .chain([acts([ask].into_iter().chain(put.into_iter().flatten()))])
        .collect()
    }
}
impl Draft {
    fn sample(&self, desk: &Desk<Self>, cx: &mut Context<Desk<Self>>) -> AnyElement {
        if let Some(like) = &self.like {
            let leave = cx.listener(|desk: &mut Desk<Self>, _, _, cx| {
                desk.sheet.change(|work| work.like = None);
                cx.notify();
            });
            let name = [("name", (&like.name).into())];
            let words = cx.text_with("copilot.docDraft.sampleChosen", &name);
            return taken(&words, desk.busy, leave, cx).into_any_element();
        }
        let without: Vec<String> = desk.sheet.of.iter().cloned().collect();
        let choose = press_said("sample", cx.text("copilot.docDraft.sample"))
            .icon(glyph("add"))
            .disabled(desk.busy)
            .on_click(cx.listener(move |_, _, window, cx| {
                let find = cx.text("copilot.docDraft.sampleFind");
                let then = |desk: &mut Desk<Self>,
                            files: Vec<File>,
                            _: &mut Window,
                            cx: &mut Context<_>| {
                    desk.sheet
                        .change(|work| work.like = files.into_iter().next());
                    cx.notify();
                };
                ask_files(find, false, &DOCUMENTS, without.clone(), window, cx, then);
            }));
        row().child(choose).into_any_element()
    }
}
fn ask_draft(desk: &mut Desk<Draft>, window: &mut Window, cx: &mut Context<Desk<Draft>>) {
    let Some(work) = &desk.sheet.work else { return };
    let again = work.made.is_some();
    let input = DocDraftInput {
        instructions: told(&work.about, cx),
        style: some(said(&work.style, cx)),
        sample: work.like.as_ref().map(|like| like.id.clone()),
        sources: ids(&work.from),
        ..Default::default()
    };
    let ask = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        let input = DocDraftInput {
            id: Some(id),
            expected_revision: Some(now),
            ..input
        };
        Ok((api.call::<DocDraft>(&input)?, now))
    };
    run(desk, "ask", window, cx, ask, move |desk, made, _, cx| {
        desk.sheet.change(|work| work.made = Some(made));
        if again {
            tells(desk, "regenerated", cx);
        }
    });
}
fn put_draft(
    desk: &mut Desk<Draft>,
    mode: &'static str,
    window: &mut Window,
    cx: &mut Context<Desk<Draft>>,
) {
    let made = desk.sheet.work.as_ref().and_then(|work| work.made.as_ref());
    let Some((blocks, at)) = made.map(|(made, at)| (blocks(&made.draft.blocks), *at)) else {
        return;
    };
    let put = move |api: &ows_client::Api, id: String| {
        Ok(api.call::<DocPlace>(&DocPlaceInput {
            id,
            blocks,
            mode: mode.into(),
            expected_revision: at,
            ..Default::default()
        })?)
    };
    run(desk, mode, window, cx, put, move |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        tells(desk, "inserted", cx);
        desk.sheet.says(cx.text(match mode {
            "replace" => "copilot.docDraft.replaced",
            _ => "copilot.docDraft.inserted",
        }));
    });
}

/// The corrections of a document, each of which can be left out.
pub struct Proofread {
    focus: Entity<InputState>,
    made: Option<(DocProofreadOutput, i64)>,
    /// The ids of those that are not wanted.
    left: HashSet<String>,
}
impl Work for Proofread {
    const TITLE: &'static str = "copilot.docProofread.title";

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            focus: line("copilot.docProofread.focusExample", "", window, cx),
            made: None,
            left: HashSet::new(),
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.docProofread.checking",
            _ => "copilot.docProofread.applying",
        }
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let answer = self.made.as_ref().map(|(answer, _)| answer);
        let changed = answer.is_some_and(|answer| answer.changed);
        let made = answer.map(|answer| {
            if !answer.changed {
                let words = small(cx.text("copilot.doc.noCorrections"), cx).relative();
                return words.named("nothing-wrong").into_any_element();
            }
            let last = answer.suggestions.len().saturating_sub(1);
            let each = answer.suggestions.iter().enumerate();
            let each = each.map(|(at, one)| self.suggestion(one, at == last, busy, cx));
            let each: Vec<_> = each.collect();
            preview("made", "copilot.docProofread.suggestions", cx)
                .gap(px(10.))
                .children(each)
                .children(notices(answer.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let words = match answer {
            Some(_) => "copilot.docDraft.again",
            None => "copilot.docProofread.check",
        };
        let ask = act(
            desk,
            "ask",
            press("ask-check", words, cx),
            true,
            ask_check,
            cx,
        );
        let some =
            answer.is_some_and(|it| it.suggestions.is_empty() || !self.chosen(it).is_empty());
        let put = (changed && some).then(|| {
            let put = press_first("put-corrections", "copilot.docProofread.applySelected", cx);
            act(desk, "put", put, true, put_corrections, cx)
        });
        [asks(
            "focus",
            "copilot.docProofread.focus",
            &self.focus,
            busy,
            cx,
        )]
        .into_iter()
        .chain(made)
        .chain([acts([Some(ask), put].into_iter().flatten())])
        .collect()
    }
}
impl Proofread {
    fn chosen<'a>(&self, answer: &'a DocProofreadOutput) -> Vec<&'a Suggestion> {
        let all = answer.suggestions.iter();
        all.filter(|one| !self.left.contains(&one.id)).collect()
    }
    fn suggestion(
        &self,
        one: &Suggestion,
        last: bool,
        busy: bool,
        cx: &mut Context<Desk<Self>>,
    ) -> AnyElement {
        let paint = cx.paint();
        let kind = match one.category.as_str() {
            "grammar" => cx.text("copilot.docProofread.category.grammar"),
            "spelling" => cx.text("copilot.docProofread.category.spelling"),
            "punctuation" => cx.text("copilot.docProofread.category.punctuation"),
            "clarity" => cx.text("copilot.docProofread.category.clarity"),
            other => other.to_owned().into(),
        };
        let desk = cx.entity().downgrade();
        let id = one.id.clone();
        let set = move |on: &bool, _: &mut Window, cx: &mut App| {
            let _ = desk.update(cx, |desk, cx| {
                desk.sheet.change(|work| {
                    if *on {
                        work.left.remove(&id);
                    } else {
                        work.left.insert(id.clone());
                    }
                });
                cx.notify();
            });
        };
        let on = !self.left.contains(&one.id);
        // What it is about is said by its name, which stands beside the box as on the page.
        let name = format!("correct {}", one.original);
        let diff = row()
            .flex_wrap()
            .gap(px(4.))
            .child(
                div()
                    .line_through()
                    .text_color(paint.error)
                    .child(SharedString::from(&one.original)),
            )
            .child("→")
            .child(
                div()
                    .font_weight(MEDIUM)
                    .text_color(paint.primary)
                    .child(SharedString::from(&one.replacement)),
            );
        column()
            .w_full()
            .gap(px(4.))
            .when(!last, |one| {
                one.pb(px(8.))
                    .border_b_1()
                    .border_color(paint.outline_variant)
            })
            .child(
                Checkbox::new(SharedString::from(name.clone()))
                    .label(kind)
                    .checked(on)
                    .disabled(busy)
                    .on_click(set)
                    .named(name),
            )
            .child(diff)
            .child(small(&one.explanation, cx))
            .into_any_element()
    }
}
fn ask_check(desk: &mut Desk<Proofread>, window: &mut Window, cx: &mut Context<Desk<Proofread>>) {
    let Some(work) = &desk.sheet.work else { return };
    let focus = some(said(&work.focus, cx));
    let ask = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        let input = DocProofreadInput {
            id,
            expected_revision: Some(now),
            focus,
            apply: Some(false),
            ..Default::default()
        };
        Ok((api.call::<DocProofread>(&input)?, now))
    };
    run(desk, "ask", window, cx, ask, |desk, made, _, _| {
        desk.sheet.change(|work| {
            work.left.clear();
            work.made = Some(made);
        });
    });
}
fn put_corrections(
    desk: &mut Desk<Proofread>,
    window: &mut Window,
    cx: &mut Context<Desk<Proofread>>,
) {
    let Some(work) = &desk.sheet.work else { return };
    let Some((answer, at)) = &work.made else {
        return;
    };
    let chosen = work.chosen(answer);
    // All of them together are the corrected text: it holds what no single one of them says.
    let all = chosen.len() == answer.suggestions.len();
    let accepted = chosen.into_iter().map(|one| AcceptedItem {
        original: one.original.clone(),
        replacement: one.replacement.clone(),
    });
    let input = DocProofreadInput {
        expected_revision: Some(*at),
        apply: Some(true),
        corrected_text: all.then(|| answer.corrected_text.clone()),
        accepted: (!all).then(|| accepted.collect()),
        ..Default::default()
    };
    let put = move |api: &ows_client::Api, id: String| {
        Ok(api.call::<DocProofread>(&DocProofreadInput { id, ..input })?)
    };
    run(desk, "put", window, cx, put, |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        desk.sheet.says(cx.text("copilot.docProofread.applied"));
    });
}

/// A shorter version of a document.
pub struct Condense {
    style: String,
    about: Entity<InputState>,
    made: Option<(DocCondenseOutput, i64)>,
}
impl Work for Condense {
    const TITLE: &'static str = "copilot.docCondense.title";

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            style: "concise".into(),
            about: line("copilot.docCondense.instructionsExample", "", window, cx),
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.docCondense.working",
            _ => "copilot.docDraft.placing",
        }
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let made = self.made.as_ref().map(|(made, _)| {
            let count = [
                ("before", made.original_words.into()),
                ("after", made.condensed_words.into()),
            ];
            preview("made", "copilot.docCondense.preview", cx)
                .child(small(
                    cx.text_with("copilot.docCondense.wordCounts", &count),
                    cx,
                ))
                .children(read(&made.condensed.blocks))
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let words = match made {
            Some(_) => "copilot.docDraft.again",
            None => "copilot.docCondense.run",
        };
        let ask = act(
            desk,
            "ask",
            press("ask-short", words, cx),
            true,
            ask_short,
            cx,
        );
        let put = made.is_some().then(|| put_buttons(desk, put_short, cx));
        let styles = [
            ("concise", "copilot.docCondense.style.concise"),
            ("bullets", "copilot.docCondense.style.bullets"),
            ("executive", "copilot.docCondense.style.executive"),
        ];
        let styles = styles.map(|(value, words)| (value.to_owned(), cx.text(words)));
        let words = "copilot.docCondense.style";
        let set = |work: &mut Self, style| work.style = style;
        [
            one_of("style", words, &self.style, styles.into(), busy, set, cx),
            asks(
                "about",
                "copilot.docCondense.instructions",
                &self.about,
                busy,
                cx,
            ),
        ]
        .into_iter()
        .chain(made)
        .chain([acts([ask].into_iter().chain(put.into_iter().flatten()))])
        .collect()
    }
}
fn ask_short(desk: &mut Desk<Condense>, window: &mut Window, cx: &mut Context<Desk<Condense>>) {
    let Some(work) = &desk.sheet.work else { return };
    let input = DocCondenseInput {
        style: Some(work.style.clone()),
        instructions: some(said(&work.about, cx)),
        apply: Some(false),
        ..Default::default()
    };
    let ask = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        let input = DocCondenseInput {
            id,
            expected_revision: Some(now),
            ..input
        };
        Ok((api.call::<DocCondense>(&input)?, now))
    };
    run(desk, "ask", window, cx, ask, |desk, made, _, _| {
        desk.sheet.change(|work| work.made = Some(made));
    });
}
fn put_short(
    desk: &mut Desk<Condense>,
    mode: &'static str,
    window: &mut Window,
    cx: &mut Context<Desk<Condense>>,
) {
    let made = desk.sheet.work.as_ref().and_then(|work| work.made.as_ref());
    let Some((blocks, at)) = made.map(|(made, at)| (blocks(&made.condensed.blocks), *at)) else {
        return;
    };
    let put = move |api: &ows_client::Api, id: String| {
        Ok(api.call::<DocCondense>(&DocCondenseInput {
            id,
            expected_revision: Some(at),
            mode: Some(mode.into()),
            apply: Some(true),
            blocks: Some(blocks),
            ..Default::default()
        })?)
    };
    run(desk, mode, window, cx, put, move |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        desk.sheet.says(cx.text(match mode {
            "replace" => "copilot.docCondense.replaced",
            _ => "copilot.docCondense.inserted",
        }));
    });
}
