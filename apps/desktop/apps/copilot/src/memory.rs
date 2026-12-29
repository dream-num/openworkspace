//! What the agent keeps about the person's work: its notes, the references they saved, and what was learned from their
//! work, which the knowledge app draws. What it keeps for a space or a series of meetings is in `places.rs`.

use crate::{
    places::Places,
    rules::{Groups, MEMORY, groups, name, rule, rules},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::copilot::{
    MemoryList, MemoryListInput, MemoryRemove, MemoryRemoveInput, MemorySave, MemorySaveInput,
    PendingchangeReference, PendingchangeReferenceInput, PendingchangeReferences,
    PendingchangeReferencesInput, PendingchangeReferencesOutput, memory_list::Memory,
    policy_get::Policy,
};
use ows_client::Api;
use ows_ui::{
    Named, Route, Sides, Words,
    board::{Board, Body, Reading, Sheet, press, reading},
    cards::{Tone, block, line, lines, note},
    fields::hint,
    inside,
    parts::{column, field, glyph, input, quiet, row, toast},
    workspace::{Opened, open_link},
};
use serde_json::json;

pub struct Kept {
    rule: Option<Policy>,
    groups: Groups,
    notes: Vec<Memory>,
    references: Option<PendingchangeReferencesOutput>,
}

pub struct Memories {
    learned: Option<Box<dyn Opened>>,
    places: Entity<Places>,
    /// The note that is written.
    note: Entity<InputState>,
}
impl Memories {
    pub fn new(window: &mut Window, cx: &mut Context<Board<Self>>) -> Self {
        let page = inside::page("agent", "contributions");
        let learned = page.map(|page| page(window, cx));
        if let Some(learned) = &learned {
            learned.go(&Route::of(["agent", "contributions"]), window, cx);
        }
        let hint = cx.text("copilot.memory.placeholder");
        let note = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        cx.subscribe_in(&note, window, |board, _, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => add(board, window, cx),
            _ => {}
        })
        .detach();
        Self {
            learned,
            places: cx.new(|cx| Places::new(window, cx)),
            note,
        }
    }
}

impl Sheet for Memories {
    type Read = Kept;
    const FOLLOWS: &'static [&'static str] = &["copilot.memory.", "copilot.policy."];

    fn read(&self, _: &Route, _: &App) -> Reading<Kept> {
        reading(|api| {
            let rules = rules(api)?;
            let input = PendingchangeReferencesInput::default();
            Ok(Kept {
                rule: rules.into_iter().find(|rule| name(rule) == MEMORY),
                groups: groups(api),
                notes: api.call::<MemoryList>(&MemoryListInput::default())?,
                references: api.call::<PendingchangeReferences>(&input).ok(),
            })
        })
    }
    fn title(&self, _: Option<&Kept>, cx: &App) -> SharedString {
        cx.text("copilot.memory.title")
    }
    fn width(&self) -> f32 {
        crate::setting::WIDE
    }
    fn lead(&self, cx: &App) -> Option<SharedString> {
        Some(cx.text("copilot.memory.intro"))
    }

    fn draw(
        board: &Board<Self>,
        read: &Kept,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let off = |rule: &Policy| rule.value == json!(false) || rule.value == json!("false");
        let off = read.rule.as_ref().is_some_and(off);
        let mut parts: Vec<AnyElement> = vec![];
        parts.extend(read.rule.as_ref().map(|one| rule(one, &read.groups, cx)));
        if off {
            let text = cx.text("copilot.memory.off");
            parts.push(note("info", text, Tone::Look, cx).into_any_element());
        }
        parts.push(notes(board, &read.notes, off, cx));
        parts.extend(references(board, read.references.as_ref(), cx));
        let learned = board.sheet.learned.as_ref();
        parts.extend(learned.map(|learned| learned.view().into_any_element()));
        parts.push(board.sheet.places.clone().into_any_element());
        Body::Parts(parts)
    }
}

/// Keeps the note that is written.
fn add(board: &mut Board<Memories>, window: &mut Window, cx: &mut Context<Board<Memories>>) {
    let text = board.sheet.note.read(cx).value().trim().to_owned();
    if text.is_empty() || board.busy {
        return;
    }
    let input = MemorySaveInput { id: None, text };
    let work = move |api: &Api| api.call::<MemorySave>(&input);
    board.act_then(window, cx, work, |board, _, window, cx| {
        let note = board.sheet.note.clone();
        note.update(cx, |note, cx| note.set_value("", window, cx));
        toast(cx.text("copilot.own.noteSaved"), window, cx);
    });
}

fn notes(
    board: &Board<Memories>,
    notes: &[Memory],
    off: bool,
    cx: &mut Context<Board<Memories>>,
) -> AnyElement {
    let rows = notes.iter().enumerate().map(|(at, kept)| {
        let id = kept.id.clone();
        let remove = press("remove-note", "copilot.memory.remove", cx)
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                let input = MemoryRemoveInput {
                    id: Some(id.clone()),
                };
                board.act("copilot.own.noteRemoved", window, cx, move |api| {
                    api.call::<MemoryRemove>(&input)
                });
            }))
            .named(format!("remove note {at}"));
        // What an app told the agent is known to it and not followed, until the person says so.
        let follow = (!kept.followed && !off).then(|| {
            let again = kept.clone();
            press("follow-note", "copilot.memory.follow", cx)
                .disabled(board.busy)
                .on_click(cx.listener(move |board, _, window, cx| {
                    let input = MemorySaveInput {
                        id: Some(again.id.clone()),
                        text: again.text.clone(),
                    };
                    board.act("copilot.own.noteSaved", window, cx, move |api| {
                        api.call::<MemorySave>(&input)
                    });
                }))
                .named(format!("follow note {at}"))
        });
        let known = (!kept.followed).then(|| hint(cx.text("copilot.memory.background"), cx));
        row()
            .id(SharedString::from(kept.id.clone()))
            .relative()
            .items_start()
            .py(px(6.))
            .gap(px(8.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .py(px(8.))
                    .says(kept.text.clone())
                    .children(known),
            )
            .children(follow)
            .child(remove)
            .named(format!("note {at}"))
            .into_any_element()
    });
    let rows: Vec<_> = rows.collect();
    let none = rows
        .is_empty()
        .then(|| quiet(cx.text("copilot.memory.empty"), cx));
    let clear = (!notes.is_empty()).then(|| {
        let clear = press("clear-memory", "copilot.memory.clear", cx)
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| {
                let ask = (
                    cx.text("copilot.own.clearNotes"),
                    cx.text("copilot.own.clearNotes.lead"),
                    cx.text("copilot.memory.clear"),
                );
                board.sure(ask, true, "copilot.own.notesCleared", window, cx, |api| {
                    api.call::<MemoryRemove>(&MemoryRemoveInput::default())
                });
            }));
        row().child(clear)
    });
    let adds = (!off).then(|| {
        let label = cx.text("copilot.memory.add");
        let note = input(&board.sheet.note, cx).aria_label(label.clone());
        let note = div().relative().flex_1().min_w(px(200.)).child(note);
        let empty = board.sheet.note.read(cx).value().trim().is_empty();
        let press = press("add-note", "copilot.memory.add", cx)
            .disabled(board.busy || empty)
            .on_click(cx.listener(|board, _, window, cx| add(board, window, cx)));
        let line = row().flex_wrap().gap(px(8.));
        field(label, line.child(note.named("note")).child(press), cx)
    });
    block(cx.text("copilot.own.notes"), None, vec![], cx)
        .children(none)
        .child(lines(rows, cx))
        .children(adds)
        .children(clear)
        .into_any_element()
}

/// The sources the person linked to documents for their own reviews.
fn references(
    board: &Board<Memories>,
    read: Option<&PendingchangeReferencesOutput>,
    cx: &mut Context<Board<Memories>>,
) -> Option<AnyElement> {
    let saved = read?
        .choices
        .iter()
        .filter_map(|choice| Some((choice.saved_id.clone()?, choice)));
    let rows = saved.enumerate().map(|(at, (id, choice))| {
        let remove = press("remove-reference", "copilot.reference.remove", cx)
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                let input = PendingchangeReferenceInput {
                    remove: Some(id.clone()),
                    ..Default::default()
                };
                board.act("copilot.reference.removed", window, cx, move |api| {
                    api.call::<PendingchangeReference>(&input)
                });
            }));
        let href = choice.href.clone();
        let source = press("open-reference", "copilot.reference.excerpt", cx)
            .icon(glyph("open_in_new"))
            .on_click(move |_, window, cx| open_link(&href, window, cx));
        let back = gpui::div()
            .id(("reference", at))
            .along()
            .gap_2()
            .child(source)
            .child(remove);
        let under = [SharedString::from(&choice.document)];
        line(
            None,
            &choice.title,
            under,
            vec![back.into_any_element()],
            cx,
        )
        .into_any_element()
    });
    let rows: Vec<_> = rows.collect();
    if rows.is_empty() {
        return None;
    }
    let title = cx.text("copilot.reference.title");
    let only = cx.text("copilot.reference.private");
    let block = block(title, Some(only), vec![], cx).child(lines(rows, cx));
    Some(block.into_any_element())
}
