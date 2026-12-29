//! What waits for the person's word: the requests of their agent, and the changes it prepared. Each says what it would
//! do and to whom; nothing is chosen beforehand, and what weighs more is looked at before it can be confirmed. The
//! page's are `AgentPage.tsx` and `PendingChangesPanel.tsx` in `modules/copilot/client`.

use crate::{
    change::summary,
    drawn::capability_title,
    evidence::Evidence,
    panel::{clear, detail, done, fold, link, section, wrong},
    references::References,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::Button, input::InputState};
use ows_api::{
    copilot::{
        AgentGet, AgentGetInput, PendingchangeConfirm, PendingchangeConfirmInput,
        PendingchangeDiscard, PendingchangeDiscardInput, PendingchangeList, PendingchangeListInput,
        PendingchangeUndo, PendingchangeUndoInput, pendingchange_get::Item as Change,
        pendingchange_list::DirectEdit,
    },
    workspace::{
        RequestDecide, RequestDecideInput, RequestList, RequestListInput, request_list::Request,
    },
};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Sides, Words,
    board::{Board, Body, Reading, Sheet, press, press_first, press_said, reading},
    cards::lines,
    open, open_link,
    parts::{Parts, column, glyph, quiet, row, sized},
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Approvals {
    /// Changes the person put off for half an hour.
    pub later: HashSet<String>,
    /// Whether those are shown all the same.
    all: bool,
    /// Requests whose reason is unfolded, and what their flows are about.
    told: HashSet<String>,
    evidence: HashMap<String, Entity<Evidence>>,
    /// Whether the changes that belong to requests are unfolded.
    related: bool,
    /// The change whose details are open, with the sources that can be linked to its document.
    pub open: Option<String>,
    pub references: Option<Entity<References>>,
    /// The change that is sent back, and what is written for it.
    pub note: Option<(String, Entity<InputState>)>,
    /// Changes whose confirmation is kept out of what the agent learns from.
    pub apart: HashSet<String>,
    /// What is being done, what came of the last thing, and why it was not done: for the requests, and for the changes.
    doing: Option<String>,
    said: Option<SharedString>,
    refused: [Option<SharedString>; 2],
}

/// Where a refusal stands.
#[derive(Clone, Copy)]
pub enum Of {
    Requests,
    Changes,
}

/// What came of something, in words, or why it came to nothing.
pub type Outcome = Result<Option<SharedString>, SharedString>;

pub struct Waiting {
    requests: Vec<Request>,
    changes: Vec<Change>,
    edits: Vec<DirectEdit>,
}

/// Does something with what waits, and says in its list what came of it.
pub fn does<T: Send + 'static>(
    board: &mut Board<Approvals>,
    (of, key): (Of, String),
    window: &mut Window,
    cx: &mut Context<Board<Approvals>>,
    work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
    then: impl FnOnce(&mut Board<Approvals>, T, &mut Window, &mut Context<Board<Approvals>>) -> Outcome
    + 'static,
) {
    board.busy = true;
    let sheet = &mut board.sheet;
    (sheet.doing, sheet.said, sheet.refused) = (Some(key), None, [None, None]);
    cx.notify();
    cx.work_in(
        window,
        move |api| work(&api),
        move |board, answer, window, cx| {
            board.busy = false;
            board.sheet.doing = None;
            let outcome = match answer {
                Ok(answer) => then(board, answer, window, cx),
                Err(error) => Err(cx.problem(&error)),
            };
            match outcome {
                Ok(said) => board.sheet.said = said,
                Err(why) => board.sheet.refused[of as usize] = Some(why),
            }
            board.touched(cx);
        },
    );
}
/// A button of the list while something is being done.
pub fn held(button: Button, key: &str, board: &Board<Approvals>) -> Button {
    let doing = board.sheet.doing.as_deref() == Some(key);
    button.loading(doing).disabled(board.busy)
}

pub fn waits(change: &Change) -> bool {
    matches!(change.status.as_str(), "pending" | "changes_requested")
}

/// How many things of the agent wait for the person.
pub fn requests(api: &Api, agent: &str) -> Answer<Vec<Request>> {
    let input = RequestListInput {
        role: Some("decider".into()),
        states: Some(vec!["waiting".into()]),
        limit: Some(50),
        ..Default::default()
    };
    let client = format!("agent:{agent}");
    let mut requests = api.call::<RequestList>(&input)?;
    requests.retain(|request| {
        let of_agent = request.app.as_ref().is_some_and(|app| app.client == client);
        of_agent && request.state == "waiting" && request.may_decide
    });
    Ok(requests)
}

impl Sheet for Approvals {
    type Read = Waiting;
    const FOLLOWS: &'static [&'static str] = &["copilot.", "workspace.request."];

    fn read(&self, _: &Route, _: &App) -> Reading<Waiting> {
        reading(|api| {
            let agent = api.call::<AgentGet>(&AgentGetInput::default())?;
            let statuses = ["pending", "changes_requested", "confirmed"].map(str::to_owned);
            let changes = api.call::<PendingchangeList>(&PendingchangeListInput {
                statuses: Some(statuses.into()),
                include_direct_edits: Some(true),
                limit: Some(50),
                ..Default::default()
            })?;
            let edits = changes.direct_edits.unwrap_or_default();
            Ok(Waiting {
                requests: requests(api, &agent.id)?,
                changes: changes.items,
                edits: edits.into_iter().filter(|edit| edit.can_undo).collect(),
            })
        })
    }
    fn title(&self, _: Option<&Waiting>, cx: &App) -> SharedString {
        cx.text("copilot.nav.approvals")
    }
    fn width(&self) -> f32 {
        crate::setting::WIDE
    }

    fn draw(
        board: &Board<Self>,
        read: &Waiting,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let asked = |change: &&Change| {
            let of = |request: &Request| Some(&request.id) == change.request_id.as_ref();
            read.requests.iter().any(of)
        };
        let put_off = |change: &&Change| board.sheet.later.contains(&change.id);
        let waiting: Vec<_> = read.changes.iter().filter(|change| waits(change)).collect();
        let count = waiting.iter().filter(|change| put_off(change)).count();
        let waiting = waiting
            .into_iter()
            .filter(|one| board.sheet.all || !put_off(one));
        let (linked, alone): (Vec<_>, Vec<_>) = waiting.partition(asked);
        let undone: Vec<_> = (read.changes.iter())
            .filter(|change| {
                change.status == "confirmed"
                    && change.worktree_id.is_some()
                    && change.can_undo
                    && change.undone_at.is_none()
            })
            .take(5)
            .collect();
        let recent = !undone.is_empty() || !read.edits.is_empty();
        let any = !linked.is_empty() || !alone.is_empty() || count > 0;
        let [of_requests, of_changes] = board.sheet.refused.clone();
        let mut parts: Parts = of_requests.map(|why| wrong(why, cx)).into_iter().collect();
        if !read.requests.is_empty() {
            let requests = read.requests.iter();
            let requests = requests.map(|request| proposal(board, request, &read.changes, cx));
            let requests = lines(requests.collect(), cx);
            let title = cx.text("copilot.work.proposals");
            parts.push(
                section(title, read.requests.len(), vec![], cx)
                    .child(requests)
                    .into_any_element(),
            );
        }
        let told = board.sheet.said.is_some() || of_changes.is_some();
        if !any && !recent && !told {
            if read.requests.is_empty() {
                parts.push(clear(cx.text("copilot.work.clear"), cx));
            }
            return Body::Parts(parts);
        }
        let put_off = (count > 0).then(|| {
            let given = [("count", count.into())];
            let label = if board.sheet.all {
                cx.text("copilot.pending.hideSnoozed")
            } else {
                cx.text_with("copilot.pending.showSnoozed", &given)
            };
            press_said("put-off", label)
                .on_click(cx.listener(|board, _, _, cx| {
                    board.sheet.all = !board.sheet.all;
                    cx.notify();
                }))
                .into_any_element()
        });
        let only_recent = recent && !any;
        let title = cx.text(if only_recent {
            "copilot.pending.recentUndoHeading"
        } else {
            "copilot.pending.title"
        });
        let mut list: Parts = vec![];
        list.extend(of_changes.map(|why| wrong(why, cx)));
        list.extend(board.sheet.said.clone().map(|said| done(said, cx)));
        if linked.is_empty() && alone.is_empty() && !recent {
            list.push(quiet(cx.text("copilot.pending.empty"), cx).into_any_element());
        }
        let shown = alone.len();
        list.extend(
            alone
                .into_iter()
                .map(|change| crate::change_details::draw(board, change, cx)),
        );
        if !linked.is_empty() {
            let given = [("count", linked.len().into())];
            let words = cx.text_with("copilot.pending.relatedChanges", &given);
            let open = board.sheet.related;
            let line = fold("related-changes", words, open, cx)
                .on_click(cx.listener(|board, _, _, cx| {
                    board.sheet.related = !board.sheet.related;
                    cx.notify();
                }))
                .named("related-changes");
            list.push(line.into_any_element());
            let linked = linked.into_iter().filter(|_| open);
            list.extend(linked.map(|change| crate::change_details::draw(board, change, cx)));
        }
        if recent {
            let edits = read.edits.iter().map(|edit| edited(board, edit, cx));
            let edits: Vec<_> = edits.collect();
            let confirmed = undone.iter().map(|change| {
                let back = undo(board, &change.id, "pending_change", cx);
                let under = cx.text("copilot.pending.confirmedCanUndo");
                line(&change.id, summary(change, cx), under, vec![back], cx)
            });
            let rows = column().children(edits).children(confirmed);
            let title = (!only_recent).then(|| {
                div()
                    .mb(px(8.))
                    .font_weight(MEDIUM)
                    .says(cx.text("copilot.pending.recentUndoHeading"))
            });
            let mut under = column().w_full().children(title).child(rows);
            if !only_recent {
                under = under
                    .mt(px(4.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(cx.paint().outline_variant);
            }
            list.push(under.into_any_element());
        }
        parts.push(
            section(title, shown, put_off.into_iter().collect(), cx)
                .children(list)
                .into_any_element(),
        );
        Body::Parts(parts)
    }
}

/// One thing of a list: what it is, a word on it, and what can be done with it.
fn line(
    id: &str,
    title: SharedString,
    under: SharedString,
    actions: Parts,
    cx: &App,
) -> AnyElement {
    row()
        .id(SharedString::from(id.to_owned()))
        .w_full()
        .flex_wrap()
        .min_h(px(48.))
        .gap_x(px(12.))
        .gap_y(px(8.))
        .py(px(8.))
        .child(
            column()
                .flex_1()
                .min_w(px(200.))
                .child(div().font_weight(MEDIUM).says(title))
                .child(detail(under, cx)),
        )
        .children(actions)
        .into_any_element()
}

/// Says yes or no to a request. One that belongs to a prepared change is decided through the change.
fn decide(api: &Api, request: &str, change: Option<&str>, yes: bool) -> Answer<()> {
    match (change, yes) {
        (Some(change), true) => {
            let input = PendingchangeConfirmInput {
                id: change.into(),
                from_card: Some(true),
                ..Default::default()
            };
            api.call::<PendingchangeConfirm>(&input).map(drop)
        }
        (Some(change), false) => {
            let id = change.into();
            let input = PendingchangeDiscardInput { id, reason: None };
            api.call::<PendingchangeDiscard>(&input).map(drop)
        }
        (None, yes) => {
            let input = RequestDecideInput {
                id: request.into(),
                decision: if yes { "approve" } else { "decline" }.into(),
                ..Default::default()
            };
            api.call::<RequestDecide>(&input).map(drop)
        }
    }
}

/// A button that answers a request.
fn answers(
    board: &Board<Approvals>,
    button: Button,
    (request, change): (&str, Option<&str>),
    yes: bool,
    cx: &mut Context<Board<Approvals>>,
) -> Button {
    let key = format!("{} {request}", if yes { "approve" } else { "decline" });
    let (request, change) = (request.to_owned(), change.map(str::to_owned));
    held(button, &key, board).on_click(cx.listener(move |board, _, window, cx| {
        let (request, change) = (request.clone(), change.clone());
        does(
            board,
            (Of::Requests, key.clone()),
            window,
            cx,
            move |api| decide(api, &request, change.as_deref(), yes),
            |_, (), _, _| Ok(None),
        );
    }))
}

/// What the request is about beside its action: the name in what the call is given.
fn subject(request: &Request) -> Option<String> {
    if request.kind == "plan" {
        return None;
    }
    let input = request.input.as_ref()?;
    let capability = request.capability.as_deref()?;
    let said = request
        .description
        .clone()
        .filter(|said| said != capability);
    if capability == "drive.file.update" && input["starred"] == true
        || capability == "automation.flow.create"
    {
        return said;
    }
    let shown = request
        .shown
        .as_ref()
        .and_then(|shown| shown.calendar.as_ref());
    let shown = shown.and_then(|calendar| calendar.title.clone());
    let given = |name: &str| input[name].as_str().map(str::to_owned);
    shown.or_else(|| given("title")).or_else(|| given("name"))
}

fn proposal(
    board: &Board<Approvals>,
    request: &Request,
    changes: &[Change],
    cx: &mut Context<Board<Approvals>>,
) -> AnyElement {
    let capability = request.capability.clone().unwrap_or_default();
    let saves_flow = capability == "automation.flow.create";
    let described = request.description.clone().unwrap_or_default();
    let first = described.split_inclusive(". ").next().unwrap_or_default();
    let first = first.trim().to_owned();
    let title = if request.kind == "plan" {
        let plan = request.plan.as_ref().map(|plan| plan.title.clone());
        plan.unwrap_or(described.clone()).into()
    } else if let Some(name) = described.strip_prefix("Run ")
        && capability == "automation.flow.run"
    {
        cx.text_with("copilot.work.runFlow", &[("name", name.into())])
    } else if !capability.is_empty() {
        capability_title(&capability, "", &first, cx)
    } else {
        first.into()
    };
    let subject = subject(request).filter(|subject| *subject != title.as_ref());
    let to = request.shown.as_ref().and_then(|shown| {
        let to = shown.recipients.as_ref().or(shown.guests.as_ref())?;
        let some = !to.is_empty();
        let to = [("to", to.join(", ").into())];
        some.then(|| cx.text_with("copilot.work.to", &to))
    });
    let acts = request.plan.as_ref().map(|plan| {
        let given = [("count", plan.acts.len().into())];
        cx.text_with("copilot.work.planActs", &given)
    });
    let (title, about) = match (saves_flow, subject) {
        (true, Some(subject)) => (subject.into(), Some(cx.text("copilot.work.flowSuggestion"))),
        (_, subject) => (title, subject.map(SharedString::from)),
    };
    let paint = cx.paint();
    let id = request.id.clone();
    let sign = |icon: &str, size: f32| sized(icon, size).flex_none();
    let mut said: Parts = vec![];
    if saves_flow {
        said.push(
            row()
                .gap(px(6.))
                .text_color(paint.primary)
                .font_weight(MEDIUM)
                .child(sign("flowchart", 18.))
                .says(cx.text("copilot.work.flowSuggestion"))
                .into_any_element(),
        );
    }
    let name = div().font_weight(MEDIUM).says(title.clone());
    let name = match saves_flow {
        true => name.text_size(px(16.)).line_height(px(24.)),
        false => name,
    };
    said.push(name.into_any_element());
    let under = [about.clone(), to, acts].into_iter().flatten();
    said.extend(under.map(|words| detail(words, cx).into_any_element()));
    if let Some(reason) = &request.message {
        let open = board.sheet.told.contains(&id);
        let of = id.clone();
        let words = cx.text("copilot.work.requestNote");
        let line = fold(format!("why {id}"), words, open, cx)
            .text_size(px(12.))
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(move |board, _, _, cx| {
                let told = &mut board.sheet.told;
                if !told.remove(&of) {
                    told.insert(of.clone());
                }
                cx.notify();
            }));
        said.push(line.named("why").into_any_element());
        said.extend(open.then(|| detail(reason.clone(), cx).into_any_element()));
    }
    if let Some(entity) = request.input.as_ref().and_then(entity) {
        let shown = board.sheet.evidence.get(&id);
        let of = id.clone();
        let words = cx.text("copilot.work.evidence");
        let line = fold(format!("evidence {id}"), words, shown.is_some(), cx)
            .min_h(px(36.))
            .font_weight(MEDIUM)
            .on_click(cx.listener(move |board, _, _, cx| {
                let evidence = &mut board.sheet.evidence;
                if evidence.remove(&of).is_none() {
                    let entity = entity.clone();
                    evidence.insert(of.clone(), cx.new(|cx| Evidence::new(entity, cx)));
                }
                cx.notify();
            }));
        said.push(line.named("see-evidence").into_any_element());
        said.extend(shown.map(|shown| shown.clone().into_any_element()));
    }
    if saves_flow {
        said.push(
            row()
                .gap(px(6.))
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .child(sign("pause_circle", 16.))
                .says(cx.text("copilot.work.approveDraft"))
                .into_any_element(),
        );
    }
    let change = changes.iter().find(|change| {
        change.request_id.as_ref() == Some(&request.id)
            && change.worktree_id.is_none()
            && waits(change)
    });
    let of = (request.id.as_str(), change.map(|change| change.id.as_str()));
    let accept = if saves_flow { "saveDraft" } else { "accept" };
    let approve =
        press_first("approve", &format!("copilot.work.{accept}"), cx).icon(glyph("check"));
    let approve = answers(board, approve, of, true, cx).named(format!("approve {id}"));
    let decline = press("decline", "copilot.work.decline", cx).icon(glyph("close"));
    let decline = answers(board, decline, of, false, cx).named(format!("decline {id}"));
    let page = request.link.clone();
    let words = cx.text("copilot.work.openRequest");
    let page = link(format!("open {id}"), Some("open_in_new"), words, cx)
        .on_click(move |_, window, cx| open_link(&page, window, cx))
        .named("open-request");
    let (inside, beside) = match saves_flow {
        true => (None, Some(page.me_auto())),
        false => (Some(page), None),
    };
    let said = column()
        .min_w(px(200.))
        .gap(px(if saves_flow { 6. } else { 0. }))
        .children(said)
        .children(inside);
    let actions = row()
        .flex_wrap()
        .gap(px(8.))
        .children(beside)
        .child(approve)
        .child(decline);
    // A flow is told at length, and what is done with it stands below.
    let whole = match saves_flow {
        true => column()
            .items_stretch()
            .gap(px(12.))
            .child(said)
            .child(actions),
        false => row()
            .flex_wrap()
            .gap_x(px(12.))
            .gap_y(px(8.))
            .child(said.flex_1())
            .child(actions),
    };
    whole
        .relative()
        .w_full()
        .min_h(px(48.))
        .py(px(8.))
        .named(format!("proposal {}", about.unwrap_or(title)))
        .into_any_element()
}

/// What a suggested flow looks at: only the one read of the graph the workspace writes itself is recognized.
fn entity(input: &Value) -> Option<String> {
    let review = &input["definition"]["do"][0]["review"];
    let call = review["call"].as_str()?;
    let version = call
        .strip_prefix("knowledge.graph.context:")?
        .strip_suffix("@default")?;
    let id = review["with"]["entity"].as_str()?;
    let hash = id.strip_prefix("outside:").unwrap_or(id);
    let right = version.bytes().all(|byte| byte.is_ascii_digit())
        && hash.len() == 64
        && hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    right.then(|| id.to_owned())
}

fn undo(
    board: &Board<Approvals>,
    id: &str,
    kind: &'static str,
    cx: &mut Context<Board<Approvals>>,
) -> AnyElement {
    let key = format!("undo {id}");
    let (id, doing) = (id.to_owned(), key.clone());
    held(press("undo", "copilot.pending.undo", cx), &key, board)
        .on_click(cx.listener(move |board, _, window, cx| {
            let input = PendingchangeUndoInput {
                id: id.clone(),
                kind: Some(kind.into()),
            };
            does(
                board,
                (Of::Changes, doing.clone()),
                window,
                cx,
                move |api| api.call::<PendingchangeUndo>(&input),
                |_, _, _, cx| Ok(Some(cx.text("copilot.pending.undoneNotice"))),
            );
        }))
        .named(key)
        .into_any_element()
}

fn edited(
    board: &Board<Approvals>,
    edit: &DirectEdit,
    cx: &mut Context<Board<Approvals>>,
) -> AnyElement {
    let action = capability_title(&edit.capability, "", "", cx);
    let given = [("capability", action.to_string().into())];
    let under = cx.text_with("copilot.pending.byYourSecretary", &given);
    let name = edit.file_name.clone().unwrap_or(edit.file_id.clone());
    let file = edit.file_id.clone();
    let look = press("open-edited", "copilot.pending.openDocument", cx)
        .on_click(move |_, window, cx| open(Route::of(["file", &file]), window, cx));
    let back = undo(board, &edit.id, "direct_edit", cx);
    line(
        &edit.id,
        name.into(),
        under,
        vec![look.into_any_element(), back],
        cx,
    )
}
