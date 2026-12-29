//! A change the agent prepared, as it waits in the list: what it does, what weighs in it, everything else on demand, and
//! what the person can say to it.

use crate::{
    approvals::{Approvals, Of, does, held},
    change::{author, facts, reason, summary, title},
    panel::{badge, detail, link, told, wrong},
    references::References,
};
use gpui::{
    AnyElement, App, AppContext, Context, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::copilot::{
    PendingchangeConfirm, PendingchangeConfirmInput, PendingchangeDiscard,
    PendingchangeDiscardInput, PendingchangeMarkopened, PendingchangeMarkopenedInput,
    PendingchangeRequestchanges, PendingchangeRequestchangesInput,
    pendingchange_get::Item as Change,
};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Named, Paints, Route, Sides, Words,
    board::{Board, press, press_first},
    checkbox::Checkbox,
    open,
    parts::{Parts, bare, column, glyph, input, quiet, row, tonal},
};
use serde_json::json;

const SNOOZE: i64 = 30;

type Listed = Board<Approvals>;

/// The change as it stands in the list.
pub fn draw(board: &Listed, change: &Change, cx: &mut Context<Listed>) -> AnyElement {
    let paint = cx.paint();
    let title = title(change, cx);
    let label = change.target_label.clone();
    let label = label.filter(|label| *label != title.as_ref());
    let facts = facts(&change.computed_facts, cx).into_iter();
    let facts = facts.filter(|fact| *fact != title).map(|fact| {
        row()
            .items_start()
            .gap(px(8.))
            .ps(px(4.))
            .text_size(px(13.))
            .text_color(paint.on_surface_variant)
            .child("\u{25e6}")
            .child(div().flex_1().min_w_0().child(fact))
    });
    let facts: Vec<_> = facts.collect();
    let facts = (!facts.is_empty()).then(|| column().children(facts));
    let gate = change.requires_detail_review && change.detail_opened_at.is_none();
    let gate = gate.then(|| quiet(cx.text("copilot.pending.detailsRequired"), cx));
    let open = board.sheet.open.as_ref() == Some(&change.id);
    let details = open.then(|| details(board, change, &title, cx));
    column()
        .id(SharedString::from(format!("change {}", change.id)))
        .relative()
        .w_full()
        .gap(px(8.))
        .px(px(16.))
        .py(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .bg(paint.surface)
        .child(
            column()
                .gap(px(4.))
                .child(badges(change, cx))
                .child(div().font_weight(FontWeight::BOLD).says(title.clone()))
                .children(label.map(|label| detail(label, cx))),
        )
        .children(facts)
        .children(gate)
        .children(details)
        .children(note(board, change, cx))
        .child(actions(board, change, open, cx))
        .named(format!("change {title}"))
        .into_any_element()
}

fn badges(change: &Change, cx: &App) -> impl IntoElement {
    let conflict = change.sibling_conflict == Some(true) || change.conflict_message.is_some();
    let badge = |is: bool, id: &str, warns: bool| is.then(|| badge(cx.text(id), warns, cx));
    let by_content = change.provenance.suggested_by_content;
    let sent_back = change.status == "changes_requested";
    let more = [
        badge(by_content, "copilot.pending.suggestedByContent", true),
        badge(!change.can_undo, "copilot.pending.cannotUndo", true),
        badge(conflict, "copilot.pending.conflictBadge", true),
        badge(sent_back, "copilot.pending.changesRequestedBadge", false),
    ];
    let at = crate::review::exactly(change.created_at as i64, cx);
    row()
        .flex_wrap()
        .gap(px(6.))
        .child(crate::panel::badge(change.priority.clone(), false, cx))
        .child(detail(at, cx))
        .children(more.into_iter().flatten())
}

/// Everything the workspace knows of it.
fn details(
    board: &Listed,
    change: &Change,
    title: &SharedString,
    cx: &mut Context<Listed>,
) -> AnyElement {
    let mut parts: Parts = vec![];
    let summary = summary(change, cx);
    if summary != *title {
        parts.push(detail(summary, cx).into_any_element());
    }
    let mut known = |name: &str, words: &str| {
        parts.push(told(&cx.text(name), words, cx).into_any_element());
    };
    let reasons = change.require_detail_reasons.iter();
    let reasons = reasons.map(|why| reason(&change.computed_facts, why, cx).to_string());
    let reasons: Vec<_> = reasons.collect();
    if !reasons.is_empty() {
        known("copilot.pending.reasonsLabel", &reasons.join(" \u{b7} "));
    }
    let provenance = &change.provenance;
    let mut by = cx
        .text(&format!(
            "copilot.attention.trigger.{}",
            provenance.trigger_kind
        ))
        .to_string();
    // Only the workspace's own agents are named as somebody's.
    let named = match change.worktree_id.is_some() && !provenance.outside_org {
        true => author(change, cx),
        false => provenance.source_label.clone().map(SharedString::from),
    };
    if let Some(named) = named {
        by = format!("{by} {named}");
    }
    if provenance.outside_org {
        by = format!("{by} \u{b7} {}", cx.text("copilot.pending.outsideOrg"));
    }
    known("copilot.pending.provenanceLabel", &by);
    if change.storage_bytes > 0 {
        let size = ows_ui::when::size(change.storage_bytes);
        known("copilot.pending.storageLabel", &size);
    }
    if change.conflict_message.is_some() {
        parts.push(wrong(cx.text("copilot.pending.conflict"), cx));
    }
    if change.target_kind == "drive.file" {
        let place = Route::of(["file", &change.target_id]);
        let words = cx.text("copilot.pending.openDocument");
        let way = link("open-document", Some("open_in_new"), words, cx)
            .on_click(move |_, window, cx| open(place.clone(), window, cx));
        parts.push(way.named("open-document").into_any_element());
    }
    if change.worktree_id.is_some() {
        let id = change.id.clone();
        let apart = Checkbox::new("apart")
            .label(cx.text("copilot.reference.exclude"))
            .checked(board.sheet.apart.contains(&id))
            .disabled(board.busy)
            .on_click(cx.listener(move |board, on: &bool, _, cx| {
                let apart = &mut board.sheet.apart;
                match on {
                    true => apart.insert(id.clone()),
                    false => apart.remove(&id),
                };
                cx.notify();
            }));
        let apart = div().relative().child(apart).named("apart");
        parts.push(apart.into_any_element());
        parts.push(detail(cx.text("copilot.reference.discard"), cx).into_any_element());
        let references = board.sheet.references.iter();
        let mut references = references.filter(|one| one.read(cx).is_of(&change.id));
        parts.extend(references.next().map(|one| one.clone().into_any_element()));
    }
    column()
        .relative()
        .w_full()
        .gap(px(6.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(cx.paint().surface_container_low)
        .children(parts)
        .named("change-details")
        .into_any_element()
}

/// What the agent should do differently in the same draft.
fn note(board: &Listed, change: &Change, cx: &mut Context<Listed>) -> Option<AnyElement> {
    let (of, field) = board.sheet.note.as_ref()?;
    if *of != change.id {
        return None;
    }
    let empty = field.read(cx).value().trim().is_empty();
    let id = change.id.clone();
    let key = format!("revise {id}");
    let send = press_first("send-changes", "copilot.pending.sendChanges", cx);
    let send = held(send, &key, board)
        .disabled(board.busy || empty)
        .on_click(cx.listener(move |board, _, window, cx| {
            send_back(board, id.clone(), window, cx);
        }));
    let cancel = bare(press("cancel-note", "copilot.pending.cancel", cx), cx)
        .disabled(board.busy)
        .on_click(cx.listener(|board, _, _, cx| {
            board.sheet.note = None;
            cx.notify();
        }));
    let field = input(field, cx)
        .aria_label(cx.text("copilot.pending.noteLabel"))
        .disabled(board.busy);
    let line = row()
        .w_full()
        .flex_wrap()
        .gap(px(8.))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w(px(200.))
                .child(field)
                .named("note"),
        )
        .child(send)
        .child(cancel);
    Some(line.into_any_element())
}
fn send_back(board: &mut Listed, id: String, window: &mut Window, cx: &mut Context<Listed>) {
    let note = board.sheet.note.as_ref();
    let note = note.map(|(_, field)| field.read(cx).value().trim().to_owned());
    let Some(note) = note.filter(|note| !note.is_empty() && !board.busy) else {
        return;
    };
    let key = format!("revise {id}");
    let input = PendingchangeRequestchangesInput { id, note };
    does(
        board,
        (Of::Changes, key),
        window,
        cx,
        move |api| api.call::<PendingchangeRequestchanges>(&input),
        |board, _, _, cx| {
            board.sheet.note = None;
            Ok(Some(cx.text("copilot.pending.changesRequestedNotice")))
        },
    );
}

fn actions(
    board: &Listed,
    change: &Change,
    open_now: bool,
    cx: &mut Context<Listed>,
) -> AnyElement {
    let id = &change.id;
    let drafted = change.worktree_id.is_some();
    let compare = drafted && change.status == "pending" && change.target_kind == "drive.file";
    let compare = compare.then(|| {
        let place = Route::of(["file", &change.target_id]).with("compareChange", id);
        let words = "copilot.attention.defaultText.compareChanges";
        tonal(press("compare", words, cx), cx)
            .on_click(move |_, window, cx| open(place.clone(), window, cx))
            .named(format!("compare {id}"))
    });
    let shut = change.requires_detail_review && change.detail_opened_at.is_none();
    let confirm = (!shut).then(|| {
        let key = format!("confirm {id}");
        // Whether it was looked at is told to the workspace, which has the last word.
        let from_card = !open_now && change.detail_opened_at.is_none();
        let button = press_first("confirm-change", "copilot.pending.confirm", cx);
        let of = id.clone();
        held(button.icon(glyph("check")), &key, board)
            .on_click(cx.listener(move |board, _, window, cx| {
                confirm(board, of.clone(), from_card, window, cx);
            }))
            .named(key)
    });
    let look = {
        let key = format!("look {id}");
        let words = if open_now {
            "copilot.pending.hideDetails"
        } else {
            "copilot.pending.viewDetails"
        };
        let marks = change.detail_opened_at.is_none();
        let (of, drafted) = (id.clone(), drafted);
        held(press("view-details", words, cx), &key, board)
            .on_click(cx.listener(move |board, _, window, cx| {
                look(board, of.clone(), marks, drafted, window, cx);
            }))
            .named(key)
    };
    let revise = drafted.then(|| {
        let of = id.clone();
        press("ask-changes", "copilot.pending.askForChanges", cx)
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                write_note(board, of.clone(), window, cx);
            }))
            .named(format!("revise {id}"))
    });
    let later = {
        let key = format!("later {id}");
        let of = id.clone();
        held(press("later", "copilot.pending.later", cx), &key, board)
            .on_click(cx.listener(move |board, _, window, cx| {
                put_off(board, of.clone(), window, cx);
            }))
            .named(key)
    };
    let away = {
        let key = format!("discard {id}");
        let of = id.clone();
        let button = press("discard", "copilot.pending.discard", cx).icon(glyph("close"));
        held(button, &key, board)
            .on_click(cx.listener(move |board, _, window, cx| {
                discard(board, of.clone(), drafted, window, cx);
            }))
            .named(key)
    };
    row()
        .flex_wrap()
        .gap(px(8.))
        .children(compare)
        .children(confirm)
        .child(look)
        .children(revise)
        .child(later)
        .child(away)
        .into_any_element()
}

/// Opens or closes the details of a change. That they were looked at is what lets a weighty one be confirmed.
fn look(
    board: &mut Listed,
    id: String,
    marks: bool,
    drafted: bool,
    window: &mut Window,
    cx: &mut Context<Listed>,
) {
    let of = id.clone();
    does(
        board,
        (Of::Changes, format!("look {id}")),
        window,
        cx,
        move |api| {
            if marks {
                let input = PendingchangeMarkopenedInput {
                    id: of,
                    comparison_opened: None,
                };
                api.call::<PendingchangeMarkopened>(&input)?;
            }
            Ok(())
        },
        move |board, (), _, cx| {
            let sheet = &mut board.sheet;
            sheet.references = None;
            if sheet.open.as_ref() == Some(&id) {
                sheet.open = None;
                return Ok(None);
            }
            if drafted {
                let of = id.clone();
                sheet.references = Some(cx.new(|cx| References::new(of, cx)));
            }
            sheet.open = Some(id);
            Ok(None)
        },
    );
}

fn write_note(board: &mut Listed, id: String, window: &mut Window, cx: &mut Context<Listed>) {
    if board.sheet.note.take().is_some_and(|(of, _)| of == id) {
        return cx.notify();
    }
    let hint = cx.text("copilot.pending.notePlaceholder");
    let field = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
    field.update(cx, |field, cx| field.focus(window, cx));
    let of = id.clone();
    cx.subscribe_in(
        &field,
        window,
        move |board, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => send_back(board, of.clone(), window, cx),
            _ => cx.notify(),
        },
    )
    .detach();
    board.sheet.note = Some((id, field));
    cx.notify();
}

fn confirm(
    board: &mut Listed,
    id: String,
    from_card: bool,
    window: &mut Window,
    cx: &mut Context<Listed>,
) {
    let apart = board.sheet.apart.contains(&id);
    let input = PendingchangeConfirmInput {
        id: id.clone(),
        from_card: Some(from_card),
        exclude_from_learning: apart.then_some(true),
        ..Default::default()
    };
    does(
        board,
        (Of::Changes, format!("confirm {id}")),
        window,
        cx,
        move |api| api.call::<PendingchangeConfirm>(&input),
        move |board, answer, _, cx| {
            if answer.status == "conflict" {
                board.sheet.open = Some(id);
                return Err(cx.text("copilot.pending.conflict"));
            }
            Ok(Some(cx.text(if apart {
                "copilot.reference.confirmed"
            } else {
                "copilot.pending.confirmedNotice"
            })))
        },
    );
}

fn discard(
    board: &mut Listed,
    id: String,
    drafted: bool,
    window: &mut Window,
    cx: &mut Context<Listed>,
) {
    let key = format!("discard {id}");
    let input = PendingchangeDiscardInput { id, reason: None };
    does(
        board,
        (Of::Changes, key),
        window,
        cx,
        move |api| api.call::<PendingchangeDiscard>(&input),
        move |_, _, _, cx| {
            Ok(Some(cx.text(if drafted {
                "copilot.reference.discarded"
            } else {
                "copilot.pending.discardedNotice"
            })))
        },
    );
}

/// Half an hour later the workspace reminds of it. One the workspace does not list yet is only put aside here.
fn put_off(board: &mut Listed, id: String, window: &mut Window, cx: &mut Context<Listed>) {
    let of = id.clone();
    does(
        board,
        (Of::Changes, format!("later {id}")),
        window,
        cx,
        move |api| {
            let _ = snooze(api, &of);
            Ok(())
        },
        move |board, (), _, cx| {
            board.sheet.later.insert(id);
            let given = [("minutes", SNOOZE.into())];
            Ok(Some(cx.text_with("copilot.pending.snoozedNotice", &given)))
        },
    );
}
fn snooze(api: &Api, id: &str) -> Answer<()> {
    let kind = "copilot.pending_change";
    let input = json!({ "status": "todo", "kind": kind, "limit": 100 });
    let list = api.call_value("notifications.attention.list", &input)?;
    let entries = list["items"].as_array().cloned().unwrap_or_default();
    let mut entries = entries.iter();
    let entry =
        entries.find(|entry| entry["resource"]["type"] == kind && entry["resource"]["id"] == id);
    if let Some(entry) = entry {
        let until = jiff::Timestamp::now().as_millisecond() + SNOOZE * 60_000;
        let input = json!({ "id": entry["id"], "until": until });
        api.call_value("notifications.attention.snooze", &input)?;
    }
    Ok(())
}
