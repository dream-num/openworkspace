//! What of the person's work was used for learning: which capture applies to them, what they opt out of, having it
//! erased, the methods of theirs that others could use, and their own feedback on answers. What was suggested from it
//! stands in the notifications. The organization's side is administration.

use crate::{
    phrase::capability,
    rows::{Kind, Line, caption, lines},
    suggestion::{department, nominate, submits},
};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use gpui_component::{Disableable, input::InputState};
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
        LearningOptoutSetInput,
    },
};
use ows_client::{Api, api::CallError};
use ows_ui::{
    Language, MEDIUM, Named, Paints, Route, When, Words, Workspace,
    board::{Board, Body, Reading, Sheet, press, press_first, reading},
    cards::{Tone, block, note, state, table, words},
    checkbox::Checkbox,
    parts::{Parts, button, chip, column, confirm, input, quiet, row, toast},
};
use serde_json::Value;

/// How much of one's own feedback is listed, as the page lists it.
const MOST: i64 = 100;
/// Under this width of the window the six columns of the feedback have no room beside the settings' list.
const NARROW: f32 = 960.;
/// What the workspace says where the organization wrote no notice of its own.
const NOTICE: &str = include_str!(concat!(env!("OUT_DIR"), "/notice.txt"));

pub struct Learning {
    /// What was ticked and not saved yet: without the structure of the work, and without its content.
    out: Option<(bool, bool)>,
    reason: Entity<InputState>,
}
impl Learning {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let hint = cx.text("agents.learning.erasureReasonPlaceholder");
        Self {
            out: None,
            reason: cx.new(|cx| InputState::new(window, cx).placeholder(hint)),
        }
    }
}

pub struct Mine {
    /// Whether the workspace has a model. Nothing is learned without one.
    has_models: bool,
    /// None where the organization does not learn from its people's work.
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
            let session: Value = api.get("/workspace-api/session")?;
            let has_models = session["modelsConfigured"] == true;
            let badges =
                api.call::<DisclosurePreferencesGet>(&DisclosurePreferencesGetInput::default());
            let hides_badges = badges?.preferences.hide_badges_own_view;
            if !has_models {
                return Ok(Mine {
                    has_models,
                    learning: None,
                    hides_badges,
                    feedback: None,
                });
            }
            let learning = api.call::<LearningMine>(&LearningMineInput::default());
            let asked = FeedbackPreferencesGetInput::default();
            let asked = offered(api.call::<FeedbackPreferencesGet>(&asked))?;
            let given = api.call::<FeedbackList>(&FeedbackListInput {
                limit: Some(MOST),
                ..Default::default()
            });
            let given = offered(given)?;
            Ok(Mine {
                has_models,
                learning: offered(learning)?,
                hides_badges,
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
        window: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let narrow = window.viewport_size().width < px(NARROW);
        let mut parts: Parts = vec![];
        match &read.learning {
            _ if !read.has_models => {
                let title = cx.text("agents.learning.noModelTitle");
                let lead = Some(cx.text("agents.learning.noModelBody"));
                let none = block(title, lead, vec![], cx).relative().named("no-model");
                parts.push(none.into_any_element());
            }
            Some(mine) => {
                parts.extend(shares(board, mine, narrow, cx));
                parts.push(applies(mine, narrow, cx));
                parts.push(leaves(board, mine, cx));
                parts.push(erases(board, mine, cx));
                parts.push(used(mine, cx));
            }
            None => {
                let none = cx.text("agents.own.noLearning");
                parts.push(note("info", none, Tone::Plain, cx).into_any_element());
            }
        }
        let badges = tick(
            "hide-badges",
            "agents.learning.ownViewToggle",
            "agents.learning.ownViewBoundary",
            read.hides_badges,
            board.busy,
            "agents.learning.ownViewSaved",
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
        let badges = block(title, lead, vec![], cx).child(badges);
        parts.push(badges.into_any_element());
        if let Some((asks, given)) = &read.feedback {
            let asked = tick(
                "ask-feedback",
                "agents.learning.feedbackRequestsToggle",
                "agents.learning.feedbackRequestsHint",
                *asks,
                board.busy,
                "agents.learning.feedbackPrefsSaved",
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
            let asked = block(title, lead, vec![], cx).child(asked);
            parts.push(asked.into_any_element());
            parts.push(judged(board, given, narrow, cx));
        }
        Body::Parts(parts)
    }
}

/// A choice that is kept as soon as it is made.
#[allow(clippy::too_many_arguments)]
fn tick(
    name: &'static str,
    label: &str,
    lead: &str,
    on: bool,
    busy: bool,
    said: &'static str,
    work: fn(&Api, bool) -> ows_ui::Answer<()>,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let label = cx.text(label);
    let words = column()
        .gap(px(2.))
        .child(div().font_weight(MEDIUM).child(label.clone()))
        .child(caption(cx.text(lead), cx));
    let tick = Checkbox::new(name)
        .accessibility_label(label)
        .checked(on)
        .disabled(busy)
        .child(words)
        .on_click(cx.listener(move |board, on: &bool, window, cx| {
            let on = *on;
            board.act(said, window, cx, move |api| work(api, on));
        }));
    let tick = div().relative().w_full().child(tick).named(name);
    tick.into_any_element()
}

/// A small heading in a card.
fn titled(id: &str, cx: &App) -> AnyElement {
    let title = div().font_weight(MEDIUM).child(cx.text(id));
    title.into_any_element()
}
fn pieces(pieces: Vec<SharedString>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let (ground, ink) = (paint.surface_container, paint.on_surface_variant);
    let pieces = pieces.into_iter().map(|words| chip(words, ground, ink));
    let pieces = row().flex_wrap().gap(px(4.)).children(pieces);
    pieces.into_any_element()
}
fn on_or_off(on: bool, cx: &App) -> SharedString {
    cx.text(if on {
        "agents.learning.on"
    } else {
        "agents.learning.off"
    })
}

/// The person's methods that became a skill, which others could use as well.
fn shares(
    board: &Board<Learning>,
    mine: &LearningMineOutput,
    narrow: bool,
    cx: &mut Context<Board<Learning>>,
) -> Option<AnyElement> {
    let text = |of: &Value, name: &str| of[name].as_str().unwrap_or_default().to_owned();
    let mut rows: Parts = vec![];
    for method in mine.saved_methods.iter().flatten() {
        let id = text(method, "id");
        let steps = method["capabilityIds"].as_array().into_iter().flatten();
        let steps = steps.filter_map(Value::as_str);
        let steps: Vec<_> = steps.map(|id| capability(id, cx).to_string()).collect();
        let under = caption(steps.join(" \u{2192} "), cx);
        let back = submits(&id, department(mine), cx, |button, department| {
            let id = id.clone();
            button
                .disabled(board.busy)
                .on_click(cx.listener(move |board, _, window, cx| {
                    submit(board, id.clone(), department.clone(), window, cx);
                }))
        });
        let back = back.into_iter().map(IntoElement::into_any_element);
        let line = Line::new(Kind::Skill, text(method, "title"), under).back(back.collect());
        rows.push(line.apart().draw(narrow, cx));
    }
    let rows = lines("methods", rows, cx)?;
    let title = cx.text("agents.learning.shareMethods");
    let lead = Some(cx.text("agents.learning.shareNote"));
    let card = block(title, lead, vec![], cx).child(rows);
    Some(card.relative().named("share-methods").into_any_element())
}
fn submit(
    board: &mut Board<Learning>,
    id: String,
    department: Option<String>,
    window: &mut Window,
    cx: &mut Context<Board<Learning>>,
) {
    let work = move |api: &Api| nominate(api, id, department);
    board.act_then(window, cx, work, |_, sent, window, cx| {
        let said = if sent {
            "agents.learning.submitted"
        } else {
            "agents.learning.noDepartment"
        };
        toast(cx.text(said), window, cx);
    });
}

fn applies(mine: &LearningMineOutput, narrow: bool, cx: &App) -> AnyElement {
    let shown = |id: &str, on: bool| switched(id, on, cx);
    let department = mine.department_name.as_ref().map(|name| {
        let words = cx.text_with("agents.learning.department", &[("name", name.into())]);
        div().font_weight(MEDIUM).child(words)
    });
    let erased = mine.erased.then(|| {
        let text = cx.text("agents.learning.erasedActive");
        state(text, Tone::Good, cx)
    });
    let states = pieces(
        vec![
            shown(
                "agents.learning.structureState",
                mine.structure_capture_enabled,
            ),
            shown("agents.learning.contentState", mine.content_capture_enabled),
        ],
        cx,
    );
    let apps = &mine.content_enabled_apps;
    let apps = if apps.is_empty() {
        caption(cx.text("agents.learning.noContentApps"), cx).into_any_element()
    } else {
        pieces(apps.iter().map(SharedString::from).collect(), cx)
    };
    let apps = column()
        .gap(px(4.))
        .child(titled("agents.learning.contentEnabledApps", cx))
        .child(apps);
    let policies = (!mine.applicable_policies.is_empty()).then(|| {
        let titles = match narrow {
            true => vec![("scope", None)],
            false => vec![
                ("scope", None),
                ("app", Some(110.)),
                ("structureCaptureShort", Some(120.)),
                ("contentCaptureShort", Some(120.)),
            ],
        };
        let title = |(id, wide)| (cx.text(&format!("agents.learning.{id}")), wide);
        let titles = titles.into_iter().map(title);
        let rows = mine.applicable_policies.iter();
        let rows = rows.map(|policy| policy_row(policy, mine, narrow, cx));
        let rows = table(titles.collect(), rows.collect(), cx);
        column()
            .gap(px(4.))
            .child(titled("agents.learning.applicablePoliciesTitle", cx))
            .child(rows)
    });
    // The workspace's own words come in the person's language, the organization's as it wrote them.
    let notice = match mine.notice.as_str() {
        NOTICE => cx.text("agents.learning.notice"),
        own => own.to_owned().into(),
    };
    let title = cx.text("agents.learning.switchesTitle");
    block(title, Some(notice), vec![], cx)
        .children(department)
        .child(states)
        .children(erased.map(|erased| row().child(erased)))
        .child(apps)
        .children(policies)
        .relative()
        .named("switches")
        .into_any_element()
}
/// A time with its year: feedback is kept for long.
fn given_at(at: i64, cx: &App) -> String {
    let clock = cx.clock();
    let join = match clock.language {
        Language::English => ", ",
        Language::Chinese => " ",
    };
    [clock.dated(clock.at(at).date()), clock.time(at)].join(join)
}
/// Whether something is captured, with the word for it.
fn switched(id: &str, on: bool, cx: &App) -> SharedString {
    cx.text_with(id, &[("state", (&*on_or_off(on, cx)).into())])
}
fn policy_row(policy: &Value, mine: &LearningMineOutput, narrow: bool, cx: &App) -> Parts {
    let id = policy["scopeId"].as_str().unwrap_or_default();
    let whom = if policy["scopeType"] == "organization" {
        cx.text("agents.learning.scopeOrg")
    } else {
        let own = mine.department_name.clone();
        let own = own.filter(|_| mine.department_id.as_deref() == Some(id));
        own.unwrap_or_else(|| id.to_owned()).into()
    };
    let app = policy["app"].as_str().unwrap_or_default().to_owned();
    let on = |name: &str| policy[name] == true;
    let (structure, content) = (on("structureCapture"), on("contentCapture"));
    if narrow {
        let said = [
            app.into(),
            switched("agents.learning.structureState", structure, cx),
            switched("agents.learning.contentState", content, cx),
        ];
        let what = column()
            .gap(px(2.))
            .child(div().font_weight(MEDIUM).child(whom))
            .child(caption(said.join(" \u{b7} "), cx));
        return vec![what.into_any_element()];
    }
    vec![
        words(whom),
        words(app),
        words(on_or_off(structure, cx)),
        words(on_or_off(content, cx)),
    ]
}

/// The two choices are saved together, as the page saves them.
fn leaves(
    board: &Board<Learning>,
    mine: &LearningMineOutput,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let kept = |name: &str| mine.opt_out[name] == true;
    let kept = (kept("structureOptOut"), kept("contentOptOut"));
    let (structure, content) = board.sheet.out.unwrap_or(kept);
    let tick = |name: &'static str, label: &str, on, of: fn(bool, (bool, bool)) -> (bool, bool)| {
        let tick = Checkbox::new(name)
            .label(cx.text(label))
            .checked(on)
            .on_click(cx.listener(move |board, on: &bool, _, cx| {
                let now = board.sheet.out.unwrap_or(kept);
                board.sheet.out = Some(of(*on, now));
                cx.notify();
            }));
        row().child(div().relative().child(tick).named(name))
    };
    let structure = tick(
        "leave-structure",
        "agents.learning.optOutStructure",
        structure,
        |on, now| (on, now.1),
    );
    let content = tick(
        "leave-content",
        "agents.learning.optOutContent",
        content,
        |on, now| (now.0, on),
    );
    let save = press_first("save-choices", "agents.learning.saveOptOut", cx)
        .disabled(board.busy)
        .on_click(cx.listener(move |board, _, window, cx| {
            let (structure, content) = board.sheet.out.unwrap_or(kept);
            let input = LearningOptoutSetInput {
                structure_opt_out: Some(structure),
                content_opt_out: Some(content),
                ..Default::default()
            };
            let work = move |api: &Api| api.call::<LearningOptoutSet>(&input);
            board.act_then(window, cx, work, |board, _, window, cx| {
                board.sheet.out = None;
                toast(cx.text("agents.learning.optOutSaved"), window, cx);
            });
        }));
    block(cx.text("agents.learning.optOutTitle"), None, vec![], cx)
        .child(structure)
        .child(content)
        .child(row().justify_end().child(save))
        .into_any_element()
}

fn erases(
    board: &Board<Learning>,
    mine: &LearningMineOutput,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let label = cx.text("agents.learning.erasureReason");
    let reason = input(&board.sheet.reason, cx).aria_label(label.clone());
    let reason = column()
        .gap(px(5.))
        .child(quiet(label, cx))
        .child(div().relative().child(reason).named("reason"));
    let erase = press("erase", "agents.learning.requestErasure", cx)
        .disabled(board.busy)
        .on_click(cx.listener(|_, _, window, cx| {
            let board = cx.entity();
            // The reason stays in its field where the person thinks better of it.
            confirm(
                cx.text("agents.learning.eraseTitle"),
                cx.text("agents.learning.eraseBody"),
                cx.text("agents.learning.erase"),
                true,
                move |window, cx| board.update(cx, |board, cx| erase(board, window, cx)),
                window,
                cx,
            );
        }));
    let title = cx.text("agents.learning.erasureTitle");
    let lead = Some(cx.text("agents.learning.erasureLead"));
    let erased = mine.erased.then(|| {
        let text = cx.text("agents.learning.erasedActive");
        note("check_circle", text, Tone::Good, cx)
    });
    block(title, lead, vec![], cx)
        .children(erased)
        .child(reason)
        .child(row().justify_end().child(erase))
        .into_any_element()
}
fn erase(board: &mut Board<Learning>, window: &mut Window, cx: &mut Context<Board<Learning>>) {
    let reason = board.sheet.reason.read(cx).value().trim().to_owned();
    let input = LearningErasureRequestInput {
        user_id: None,
        reason: Some(reason).filter(|reason| !reason.is_empty()),
    };
    let work = move |api: &Api| api.call::<LearningErasureRequest>(&input);
    board.act_then(window, cx, work, |board, erased, window, cx| {
        let reason = &board.sheet.reason;
        reason.update(cx, |reason, cx| reason.set_value("", window, cx));
        let given = [
            ("purged", erased.captures_purged.into()),
            ("affected", erased.affected_releases.len().into()),
        ];
        let said = cx.text_with("agents.learning.erasureRequested", &given);
        toast(said, window, cx);
    });
}

/// How much was collected of the person's work, by app.
fn used(mine: &LearningMineOutput, cx: &App) -> AnyElement {
    let own = &mine.own_summary;
    let counts = [
        ("total", own.total_captures.into()),
        ("structure", own.structure_only_captures.into()),
        ("content", own.content_captures.into()),
    ];
    let by_app = own.by_app.iter();
    let by_app = by_app.map(|(app, count)| format!("{app}: {count}").into());
    let by_app: Vec<_> = by_app.collect();
    block(cx.text("agents.learning.summaryTitle"), None, vec![], cx)
        .child(cx.text_with("agents.learning.summaryCounts", &counts))
        .when(!by_app.is_empty(), |card| card.child(pieces(by_app, cx)))
        .relative()
        .named("summary")
        .into_any_element()
}

/// What the person said of answers. Taking one back removes it from everything that learned from it.
fn judged(
    board: &Board<Learning>,
    given: &FeedbackListOutput,
    narrow: bool,
    cx: &mut Context<Board<Learning>>,
) -> AnyElement {
    let title = cx.text("agents.learning.feedbackListTitle");
    let lead = Some(cx.text("agents.learning.feedbackListLead"));
    let card = block(title, lead, vec![], cx);
    if given.items.is_empty() {
        let none = quiet(cx.text("agents.learning.feedbackEmpty"), cx);
        return card.child(none).into_any_element();
    }
    const NONE: &str = "\u{2014}";
    let language = Workspace::of(cx).clock.language;
    let mut rows = vec![];
    for item in &given.items {
        let kind = language.text_if(&format!("agents.output.{}", item.output_kind));
        let kind = kind.unwrap_or_else(|| item.output_kind.clone().into());
        let verdict = item.verdict.as_ref();
        let verdict = verdict.map(|verdict| cx.text(&format!("agents.verdict.{verdict}")));
        let reasons = item.reasons.iter();
        let reasons = reasons.map(|reason| cx.text(&format!("agents.reason.{reason}")));
        let reasons: Vec<_> = reasons.collect();
        let note = item.note.clone().filter(|note| !note.is_empty());
        let when = given_at(item.created_at as i64, cx);
        let id = item.id.clone();
        let delete = button("delete-feedback")
            .label(cx.text("agents.learning.feedbackDelete"))
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                let input = FeedbackDeleteInput { id: id.clone() };
                let said = "agents.learning.feedbackDeleted";
                board.act(said, window, cx, move |api| {
                    api.call::<FeedbackDelete>(&input)
                });
            }))
            .named(format!("delete-feedback {}", item.id));
        let delete = div().relative().child(delete).into_any_element();
        if narrow {
            // Without room for the columns, what is said of one answer stands together.
            let said = [Some(when.into()), verdict, note.map(SharedString::from)];
            let said: Vec<_> = said.into_iter().flatten().collect();
            let has_reasons = !reasons.is_empty();
            let what = column()
                .gap(px(2.))
                .child(div().font_weight(MEDIUM).child(kind))
                .child(caption(said.join(" \u{b7} "), cx))
                .when(has_reasons, |what| what.child(pieces(reasons, cx)));
            rows.push(vec![what.into_any_element(), delete]);
        } else {
            let reasons = match reasons.is_empty() {
                true => words(NONE),
                false => pieces(reasons, cx),
            };
            rows.push(vec![
                words(when),
                words(kind),
                words(verdict.unwrap_or_else(|| NONE.into())),
                reasons,
                words(note.unwrap_or_else(|| NONE.into())),
                delete,
            ]);
        }
    }
    let named = |id: &str| cx.text(&format!("agents.learning.{id}"));
    let titles = if narrow {
        vec![
            (named("feedbackColOutput"), None),
            (named("actions"), Some(90.)),
        ]
    } else {
        vec![
            (named("time"), Some(180.)),
            (named("feedbackColOutput"), Some(120.)),
            (named("feedbackColVerdict"), Some(80.)),
            (named("feedbackColReasons"), None),
            (named("feedbackColNote"), None),
            (named("actions"), Some(90.)),
        ]
    };
    card.child(table(titles, rows, cx))
        .relative()
        .named("feedback")
        .into_any_element()
}
