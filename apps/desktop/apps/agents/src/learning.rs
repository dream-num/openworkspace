//! What of the person's work was used for learning: which capture applies to them, what they opt out of, having it
//! erased, the ways of working they may share, and their own feedback on answers. What was learned is suggested among
//! the notifications (`ows_notices`). The organization's side is administration.

use crate::draw::section;
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::{
    copilot::{
        FeedbackDelete, FeedbackDeleteInput, FeedbackList, FeedbackListInput, FeedbackListOutput,
        FeedbackPreferencesGet, FeedbackPreferencesGetInput, FeedbackPreferencesSet,
        FeedbackPreferencesSetInput,
    },
    models::{
        DisclosurePreferencesGet, DisclosurePreferencesGetInput, DisclosurePreferencesSet,
        DisclosurePreferencesSetInput, LearningErasureRequest, LearningErasureRequestInput,
        LearningMine, LearningMineInput, LearningMineOutput, LearningOptoutSet,
        LearningOptoutSetInput, LearningProposalsDecide, LearningProposalsDecideInput,
    },
    organization::{DepartmentList, DepartmentListInput},
};
use ows_client::{Api, api::CallError};
use ows_ui::{
    Named, Route, When, Words, Workspace,
    board::{Board, Body, Reading, Sheet, press, reading},
    cards::{Tone, block, facts, front, line, listed, note, state},
    form::Form,
    parts::{Ask, Parts, Worded, card, quiet, row, small_button, toast},
};

/// How much of one's own feedback is listed, as the page lists it.
const MOST: i64 = 100;

pub struct Learning;

pub struct Mine {
    /// None where the organization does not learn from its people's work, or has no model.
    learning: Option<LearningMineOutput>,
    hides_badges: bool,
    /// Whether one may be asked for feedback, and what one gave.
    feedback: Option<(bool, FeedbackListOutput)>,
}

/// None where the workspace does not offer it. What went wrong otherwise is said.
fn offered<T>(answer: ows_ui::Answer<T>) -> ows_ui::Answer<Option<T>> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(CallError::Refused(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

impl Sheet for Learning {
    type Read = Mine;
    const FOLLOWS: &'static [&'static str] = &["models.learning.", "copilot.feedback."];

    fn read(&self, _: &Route, _: &App) -> Reading<Mine> {
        reading(|api| {
            let learning = api.call::<LearningMine>(&LearningMineInput::default());
            let badges =
                api.call::<DisclosurePreferencesGet>(&DisclosurePreferencesGetInput::default());
            let asked = FeedbackPreferencesGetInput::default();
            let asked = offered(api.call::<FeedbackPreferencesGet>(&asked))?;
            let given = api.call::<FeedbackList>(&FeedbackListInput {
                limit: Some(MOST),
                ..Default::default()
            });
            let given = offered(given)?;
            Ok(Mine {
                learning: offered(learning)?,
                hides_badges: badges?.preferences.hide_badges_own_view,
                feedback: asked.map(|asked| asked.requests_enabled).zip(given),
            })
        })
    }
    fn title(&self, _: Option<&Mine>, cx: &App) -> SharedString {
        cx.text("agents.learning.title")
    }
    fn lead(&self, cx: &App) -> Option<SharedString> {
        Some(cx.text("agents.learning.lead"))
    }

    fn draw(
        board: &Board<Self>,
        read: &Mine,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let mut parts: Parts = vec![];
        match &read.learning {
            Some(mine) => {
                parts.extend(shares(board, mine, cx));
                parts.push(applies(mine, cx));
                parts.push(leaves(board, mine, cx));
                parts.push(erases(board, mine, cx));
            }
            None => {
                let none = cx.text("agents.own.noLearning");
                parts.push(note("info", none, Tone::Plain, cx).into_any_element());
            }
        }
        let hides = read.hides_badges;
        let badges = switch(
            "hide-badges",
            "agents.learning.ownViewToggle",
            "agents.learning.ownViewBoundary",
            hides,
            board.busy,
            |api, on| {
                let input = DisclosurePreferencesSetInput {
                    hide_badges_own_view: on,
                };
                api.call::<DisclosurePreferencesSet>(&input).map(|_| ())
            },
            cx,
        );
        let title = cx.text("agents.learning.ownViewTitle");
        let lead = Some(cx.text("agents.learning.ownViewLead"));
        let badges = listed(vec![badges], cx);
        parts.push(section(None, title, lead, vec![], badges, cx).into_any_element());
        if let Some((asks, given)) = &read.feedback {
            let asked = switch(
                "ask-feedback",
                "agents.learning.feedbackRequestsToggle",
                "agents.learning.feedbackRequestsHint",
                *asks,
                board.busy,
                |api, on| {
                    let input = FeedbackPreferencesSetInput {
                        requests_enabled: on,
                    };
                    api.call::<FeedbackPreferencesSet>(&input).map(|_| ())
                },
                cx,
            );
            let title = cx.text("agents.learning.feedbackPrefsTitle");
            let lead = Some(cx.text("agents.learning.feedbackPrefsLead"));
            let asked = listed(vec![asked], cx);
            parts.push(section(None, title, lead, vec![], asked, cx).into_any_element());
            parts.push(judged(board, given, cx));
        }
        Body::Parts(parts)
    }
}

/// A choice that is kept as soon as it is made.
fn switch(
    name: &'static str,
    label: &str,
    lead: &str,
    on: bool,
    busy: bool,
    work: fn(&Api, bool) -> ows_ui::Answer<()>,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let label = cx.text(label);
    let lead = [cx.text(lead)];
    let switch = ows_ui::parts::switch(name, cx)
        .checked(on)
        .disabled(busy)
        .accessibility_label(label.clone())
        .on_click(cx.listener(move |board, on: &bool, window, cx| {
            let on = *on;
            board.act("agents.own.saved", window, cx, move |api| work(api, on));
        }));
    let switch = div().relative().child(switch).named(name);
    line(None, label, lead, vec![switch.into_any_element()], cx).into_any_element()
}

fn applies(mine: &LearningMineOutput, cx: &App) -> AnyElement {
    let on = |on: bool| {
        let id = if on {
            "agents.learning.on"
        } else {
            "agents.learning.off"
        };
        let tone = if on { Tone::Look } else { Tone::Plain };
        (cx.text(id), tone)
    };
    let shown = |id: &str, enabled: bool| {
        let (word, tone) = on(enabled);
        state(cx.text_with(id, &[("state", (&*word).into())]), tone, cx)
    };
    let erased = mine.erased.then(|| {
        let text = cx.text("agents.learning.erasedActive");
        note("check_circle", text, Tone::Good, cx)
    });
    let department = mine
        .department_name
        .as_ref()
        .map(|name| cx.text_with("agents.learning.department", &[("name", name.into())]));
    let apps = match mine.content_enabled_apps.as_slice() {
        [] => cx.text("agents.learning.noContentApps"),
        apps => apps.join(", ").into(),
    };
    let own = &mine.own_summary;
    let counts = [
        ("total", own.total_captures.into()),
        ("structure", own.structure_only_captures.into()),
        ("content", own.content_captures.into()),
    ];
    let by_app = own.by_app.iter().map(|(app, count)| {
        let count = SharedString::from(count.to_string());
        (SharedString::from(app), count)
    });
    let mut known = vec![
        (cx.text("agents.learning.contentEnabledApps"), apps),
        (
            cx.text("agents.learning.summaryTitle"),
            cx.text_with("agents.learning.summaryCounts", &counts),
        ),
    ];
    known.extend(by_app);
    // The workspace's own words where the organization wrote none.
    let notice = Some(cx.text("agents.learning.notice"));
    block(cx.text("agents.learning.switchesTitle"), notice, vec![], cx)
        .children(department)
        .child(
            row()
                .gap(px(8.))
                .child(shown(
                    "agents.learning.structureState",
                    mine.structure_capture_enabled,
                ))
                .child(shown(
                    "agents.learning.contentState",
                    mine.content_capture_enabled,
                )),
        )
        .children(erased)
        .child(facts(known, cx))
        .into_any_element()
}

fn leaves(
    board: &Board<Learning>,
    mine: &LearningMineOutput,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let out = |key: &str| mine.opt_out[key].as_bool() == Some(true);
    let structure = switch(
        "leave-structure",
        "agents.learning.optOutStructure",
        "agents.own.optOutStructure",
        out("structureOptOut"),
        board.busy,
        |api, on| {
            let input = LearningOptoutSetInput {
                structure_opt_out: Some(on),
                ..Default::default()
            };
            api.call::<LearningOptoutSet>(&input).map(|_| ())
        },
        cx,
    );
    let content = switch(
        "leave-content",
        "agents.learning.optOutContent",
        "agents.own.optOutContent",
        out("contentOptOut"),
        board.busy,
        |api, on| {
            let input = LearningOptoutSetInput {
                content_opt_out: Some(on),
                ..Default::default()
            };
            api.call::<LearningOptoutSet>(&input).map(|_| ())
        },
        cx,
    );
    let title = cx.text("agents.learning.optOutTitle");
    let ways = listed(vec![structure, content], cx);
    section(None, title, None, vec![], ways, cx).into_any_element()
}

/// Ways of working the person saved, which a department or the organization may take after somebody else reviewed them.
fn shares(
    board: &Board<Learning>,
    mine: &LearningMineOutput,
    cx: &mut Context<Board<Learning>>,
) -> Option<AnyElement> {
    let methods = mine.saved_methods.as_deref().unwrap_or_default();
    if methods.is_empty() {
        return None;
    }
    let department = mine.department_id.as_ref().map(|id| {
        let name = mine.department_name.as_ref().unwrap_or(id);
        let label = cx.text_with("agents.learning.departmentReview", &[("name", name.into())]);
        (id.clone(), label)
    });
    let rows = methods.iter().map(|method| {
        let text = |key: &str| method[key].as_str().unwrap_or_default().to_owned();
        let (id, title) = (text("id"), text("title"));
        let steps = method["capabilityIds"].as_array();
        let steps = steps.into_iter().flatten().filter_map(|step| step.as_str());
        let steps: Vec<_> = steps.map(|step| capability(step, cx)).collect();
        let mut back: Parts = vec![];
        if let Some((department, label)) = &department {
            let (id, department) = (id.clone(), department.clone());
            back.push(
                small_button("to-department")
                    .worded(label.clone())
                    .disabled(board.busy)
                    .on_click(cx.listener(move |board, _, window, cx| {
                        nominate(board, id.clone(), Some(department.clone()), window, cx);
                    }))
                    .named("to-department")
                    .into_any_element(),
            );
        }
        let nominated = id.clone();
        back.push(
            press("to-organization", "agents.learning.organizationReview", cx)
                .disabled(board.busy)
                .on_click(cx.listener(move |board, _, window, cx| {
                    nominate(board, nominated.clone(), None, window, cx);
                }))
                .into_any_element(),
        );
        let under = [steps.join(" \u{2192} ").into()];
        let row = line(Some(front("bolt", cx)), &title, under, back, cx);
        div()
            .id(SharedString::from(id))
            .relative()
            .w_full()
            .child(row)
            .named(format!("method {title}"))
            .into_any_element()
    });
    let rows = listed(rows.collect(), cx);
    let title = cx.text("agents.learning.shareMethods");
    let lead = Some(cx.text("agents.learning.shareNote"));
    Some(section(None, title, lead, vec![], rows, cx).into_any_element())
}

/// What a capability does, in words.
fn capability(id: &str, cx: &App) -> SharedString {
    let known = cx.language().text_if(&format!("agents.capability.{id}"));
    known.unwrap_or_else(|| id.replace(['.', '_', '-'], " ").into())
}

/// Hands a way of working to whoever reviews those of a department, or of the whole organization.
fn nominate(
    board: &mut Board<Learning>,
    id: String,
    department: Option<String>,
    window: &mut Window,
    cx: &mut Context<Board<Learning>>,
) {
    let work = move |api: &Api| {
        let mut group = None;
        if let Some(department) = &department {
            let all = api.call::<DepartmentList>(&DepartmentListInput::default())?;
            let mine = all
                .departments
                .into_iter()
                .find(|one| one.id == *department);
            group = mine.and_then(|one| one.direct_group_id);
            if group.is_none() {
                return Ok(false);
            }
        }
        api.call::<LearningProposalsDecide>(&LearningProposalsDecideInput {
            id,
            decision: "nominate".into(),
            department_group_id: group,
            ..Default::default()
        })
        .map(|_| true)
    };
    board.act_then(window, cx, work, |_, sent, window, cx| {
        let said = if sent {
            "agents.learning.submitted"
        } else {
            "agents.learning.noDepartment"
        };
        toast(cx.text(said), window, cx);
    });
}

fn erases(
    board: &Board<Learning>,
    mine: &LearningMineOutput,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let erase = press("erase", "agents.learning.requestErasure", cx)
        .disabled(board.busy)
        .on_click(cx.listener(|board, _, window, cx| erase(board, window, cx)));
    let title = cx.text("agents.learning.erasureTitle");
    let lead = Some(cx.text("agents.learning.erasureLead"));
    let erased = mine.erased.then(|| {
        let text = cx.text("agents.learning.erasedActive");
        quiet(text, cx)
    });
    block(title, lead, vec![erase.into_any_element()], cx)
        .children(erased)
        .into_any_element()
}

fn erase(board: &mut Board<Learning>, window: &mut Window, cx: &mut Context<Board<Learning>>) {
    let form = Form::new(window, cx, |form| {
        form.note("agents.learning.eraseBody");
        let hint = form.app().text("agents.learning.erasureReasonPlaceholder");
        form.line("reason", "agents.learning.erasureReason", "")
            .hint(hint);
    });
    let title = cx.text("agents.learning.eraseTitle");
    let mut ask = Ask::new(title, cx.text("agents.learning.erase"));
    ask.danger = true;
    board.ask_then(
        ask,
        form,
        window,
        cx,
        |api, given| {
            api.call::<LearningErasureRequest>(&LearningErasureRequestInput {
                user_id: None,
                reason: given.some("reason"),
            })
        },
        |_, erased, window, cx| {
            let given = [
                ("purged", erased.captures_purged.into()),
                ("affected", erased.affected_releases.len().into()),
            ];
            let said = cx.text_with("agents.learning.erasureRequested", &given);
            toast(said, window, cx);
        },
    );
}

/// What the person said of answers. Taking one back removes it from everything that learned from it.
fn judged(
    board: &Board<Learning>,
    given: &FeedbackListOutput,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let title = cx.text("agents.learning.feedbackListTitle");
    let lead = Some(cx.text("agents.learning.feedbackListLead"));
    if given.items.is_empty() {
        let none = quiet(cx.text("agents.learning.feedbackEmpty"), cx);
        let none = card(cx).w_full().p(px(16.)).child(none);
        return section(None, title, lead, vec![], none, cx).into_any_element();
    }
    let rows = given.items.iter().map(|item| {
        let language = Workspace::of(cx).clock.language;
        let kind = language.text_if(&format!("agents.output.{}", item.output_kind));
        let kind = kind.unwrap_or_else(|| item.output_kind.clone().into());
        let reasons = item.reasons.iter();
        let reasons = reasons.map(|reason| cx.text(&format!("agents.reason.{reason}")));
        let reasons: Vec<_> = reasons.collect();
        let note = item.note.iter().map(SharedString::from);
        let when = SharedString::from(cx.clock().long(item.created_at as i64));
        let under = [reasons.join(" \u{00b7} ").into()].into_iter().chain(note);
        let under = [when]
            .into_iter()
            .chain(under.filter(|text| !text.is_empty()));
        let mut back: Parts = vec![];
        if let Some(verdict) = &item.verdict {
            let tone = match verdict.as_str() {
                "good" => Tone::Good,
                "problem" => Tone::Bad,
                _ => Tone::Look,
            };
            let said = cx.text(&format!("agents.verdict.{verdict}"));
            back.push(state(said, tone, cx).into_any_element());
        }
        let id = item.id.clone();
        let delete = press("delete-feedback", "agents.learning.feedbackDelete", cx)
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                let sure = (
                    cx.text("agents.own.deleteFeedback"),
                    cx.text("agents.own.deleteFeedback.lead"),
                    cx.text("agents.learning.feedbackDelete"),
                );
                let input = FeedbackDeleteInput { id: id.clone() };
                let said = "agents.learning.feedbackDeleted";
                board.sure(sure, true, said, window, cx, move |api| {
                    api.call::<FeedbackDelete>(&input)
                });
            }));
        back.push(delete.into_any_element());
        let row = line(Some(front("thumb_up", cx)), kind, under, back, cx);
        div()
            .id(SharedString::from(&item.id))
            .relative()
            .w_full()
            .child(row)
            .named(format!("feedback {}", item.id))
            .into_any_element()
    });
    let rows = listed(rows.collect(), cx);
    section(None, title, lead, vec![], rows, cx).into_any_element()
}
