//! What the agent follows up, in the notification that tells of it: each thing with why and until when, and the one way
//! on the agent proposes, which is looked at in a dialog over whatever is open. Nothing is made, shared or sent before
//! the person confirms it there. The notifications give it its place; its address says of what and where:
//! `notifications/follow-ups/<reference>?item=<notification>&place=card`. The page's are `Reminder.tsx`,
//! `ReminderSummary.tsx` and `reminder-items.ts` in `modules/copilot/client`.

use super::{Notices, task};
use crate::{
    material,
    panel::dated,
    reviewed::delivered,
    steps::{self, Made, Sent, Source, Step, Written},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, Global, HighlightStyle, Hsla, IntoElement,
    ParentElement, Role, SharedString, Styled, StyledText, Subscription, Window, div, prelude::*,
    px,
};
use gpui_component::button::ButtonVariants;
use ows_api::copilot::{
    AgentConversationGet, AgentConversationGetInput,
    agent_conversation_get::{AgendaItem, Item, Notice, Project},
};
use ows_client::{Api, CallError, api::Refused};
use ows_ui::{
    Answer, Calls, Loaded, MEDIUM, Named, Page, Paints, Route, Words, Workspace,
    cards::{Tone, state, tell},
    cut::cut,
    form::{Form, ask},
    inside, open,
    parts::{
        Ask, Pressed, Worded, button, chip, column, row, small_button, symbol, toast, toast_note,
        toast_problem, toast_with, tonal, waiting,
    },
    said::{Kind, Said},
    workspace::open_link,
};
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};

/// One thing to follow up: a project, or what a notice alone is about. With a slot it is the time proposed for a task.
#[derive(Clone)]
struct Followed {
    notice: Notice,
    project: Option<Project>,
    slot: Option<AgendaItem>,
}
impl Followed {
    /// The steps the agent would take. A proposed time is only to be confirmed.
    fn plan(&self) -> Vec<Step> {
        match (&self.slot, &self.project, &self.notice) {
            (Some(_), ..) => vec![],
            (_, Some(project), _) => steps::plan(project),
            (.., notice) => told(notice).map_or(vec![], |source| source.plan),
        }
    }
    fn source(&self, cx: &App) -> Option<Source> {
        match &self.project {
            Some(project) => Some(Source::project(&self.notice.id, project, cx)),
            None => told(&self.notice),
        }
    }
    fn heading(&self) -> &str {
        let (project, notice) = (&self.project, &self.notice);
        let recap = notice.meeting_recap.as_ref();
        let recap = recap.and_then(|recap| recap.title.as_ref());
        project
            .as_ref()
            .map(|project| &project.title)
            .or(recap)
            .or(notice.todo.as_ref().map(|todo| &todo.title))
            .unwrap_or(&notice.title)
    }
    /// What it is known by, as long as the agent proposes the same for it.
    fn key(&self) -> String {
        let project = self.project.as_ref().map(|project| &project.id);
        let slot = self.slot.as_ref().map(|slot| (&slot.task_id, slot.version));
        format!("{} {project:?} {:?} {slot:?}", self.notice.id, self.plan())
    }
    /// What it is about before anything else, which says nothing more where it is the heading.
    fn first(&self, cx: &App) -> String {
        let prepared = self.notice.preparation.as_ref();
        let point = prepared.and_then(|prepared| prepared.points.first());
        point.map_or_else(
            || {
                let source = self.source(cx);
                source.map_or(self.notice.title.clone(), |source| source.focus)
            },
            |point| point.text.clone(),
        )
    }
}
/// The source of what is no project.
fn told(notice: &Notice) -> Option<Source> {
    if let Some(minutes) = &notice.minutes {
        return Some(Source::minutes(notice, minutes));
    }
    if let Some(recap) = &notice.meeting_recap {
        return Some(Source::recap(notice, recap));
    }
    let todo = notice.todo.as_ref()?;
    Some(Source::todo(notice, todo))
}

/// What one delivery told of, in the order in which it should be done. A project with nothing to prepare but a time to
/// confirm is there as that time; the times of the others come last.
fn followed(all: &[Notice], reference: &str) -> Vec<Followed> {
    let agenda: Vec<_> = all
        .iter()
        .flat_map(|notice| notice.agenda.iter().flatten())
        .collect();
    let (mut projects, mut others) = (vec![], vec![]);
    for notice in delivered(all, reference) {
        let one = |project| Followed {
            notice: notice.clone(),
            project,
            slot: None,
        };
        match &notice.projects {
            Some(all) => projects.extend(all.iter().cloned().map(Some).map(one)),
            None if told(&notice).is_some() || notice.preparation.is_some() => {
                others.push(one(None));
            }
            None => {}
        }
    }
    let of = |one: &Followed, slot: &AgendaItem| {
        let project = one.project.as_ref();
        project.is_some_and(|project| project.id == slot.project_id)
    };
    projects.sort_by_key(|one| {
        let place = agenda.iter().position(|slot| of(one, slot));
        place.unwrap_or(agenda.len())
    });
    let times = agenda.iter().filter(|slot| slot.block.is_some());
    let mut times: Vec<_> = times
        .filter_map(|slot| {
            let one = projects.iter().find(|one| of(one, slot))?;
            Some(Followed {
                slot: Some((*slot).clone()),
                ..one.clone()
            })
        })
        .collect();
    let first = projects.into_iter().map(|one| {
        let same = |time: &Followed| {
            let id = |one: &Followed| one.project.as_ref().map(|project| project.id.clone());
            (&time.notice.id, id(time)) == (&one.notice.id, id(&one))
        };
        match times
            .iter()
            .position(same)
            .filter(|_| one.plan().is_empty())
        {
            Some(at) => times.remove(at),
            None => one,
        }
    });
    let first: Vec<_> = first.collect();
    first.into_iter().chain(others).chain(times).collect()
}

/// How far the person came with one of them. Only names are kept: what was made is read again before it is used.
#[derive(Clone, Debug, Default, PartialEq)]
struct Receipt {
    /// The last step that was done, and the file it made.
    step: Option<Step>,
    file: Option<String>,
    /// A change to a file that waits for a decision.
    pending: Option<String>,
    finished: bool,
}
impl Receipt {
    fn next(&self, plan: &[Step]) -> Option<Step> {
        let done = self.step.and_then(|step| place(plan, step));
        plan.get(done.map_or(0, |at| at + 1)).copied()
    }
}
fn place(plan: &[Step], step: Step) -> Option<usize> {
    plan.iter().position(|one| *one == step)
}

/// From which notification a step was begun, and for what of it.
#[derive(Clone)]
pub struct Begun {
    key: String,
    item: String,
}

/// What the agent told, read once for all the places that show a part of it, with how far the person came while the
/// client runs.
struct Told {
    notices: Entity<Notices>,
    read: Loaded<()>,
    receipts: HashMap<String, Receipt>,
    account: String,
    _heard: [Subscription; 2],
}
struct Known(Entity<Told>);
impl Global for Known {}

impl Told {
    fn here(cx: &mut App) -> Entity<Self> {
        let account = Workspace::of(cx).account();
        let known = cx.try_global::<Known>().map(|known| known.0.clone());
        if let Some(known) = known.filter(|known| known.read(cx).account == account) {
            return known;
        }
        let told = cx.new(|cx| {
            let notices = cx.new(|_| Notices::new());
            let kinds = &[
                "copilot.agent.",
                "copilot.session.",
                "copilot.pendingchange.",
            ];
            let mut this = Self {
                _heard: [
                    cx.follow(kinds, Self::read),
                    cx.subscribe(&notices, |this: &mut Self, _, _: &super::Noticed, cx| {
                        this.read(cx);
                    }),
                ],
                notices,
                read: Loaded::Waiting,
                receipts: HashMap::new(),
                account,
            };
            this.read(cx);
            this
        });
        cx.set_global(Known(told.clone()));
        told
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let waits = self.receipts.iter().filter_map(|(key, receipt)| {
            let pending = receipt.pending.clone()?;
            (!receipt.finished).then(|| (key.clone(), pending))
        });
        let waits: Vec<_> = waits.collect();
        cx.work(
            move |api| -> Answer<_> {
                let input = AgentConversationGetInput {
                    include_notices: Some(true),
                };
                let told = api.call::<AgentConversationGet>(&input)?;
                // The person may have decided about a change elsewhere.
                let settled = waits.into_iter().filter(|(_, id)| {
                    let change = json!({ "id": id });
                    let change = api.call_value("copilot.pendingchange.get", &change);
                    let status = change.map(|change| change["item"]["status"].clone());
                    status.is_ok_and(|status| {
                        ["confirmed", "discarded", "expired"]
                            .contains(&status.as_str().unwrap_or(""))
                    })
                });
                let settled: Vec<_> = settled.collect();
                Ok((told, settled))
            },
            |this, answer, cx| {
                match answer {
                    Ok((told, settled)) => {
                        this.notices.update(cx, |notices, _| notices.take(&told));
                        for (key, id) in settled {
                            let receipt = this.receipts.entry(key).or_default();
                            receipt.finished |= receipt.pending.as_ref() == Some(&id);
                        }
                        this.read = Loaded::Ready(());
                    }
                    // What was read before stays.
                    Err(error) if this.read.ready().is_none() => {
                        this.read = Loaded::Failed(error);
                    }
                    Err(_) => {}
                }
                cx.notify();
            },
        );
    }

    fn receipt(&self, key: &str) -> Receipt {
        self.receipts.get(key).cloned().unwrap_or_default()
    }
    fn keep(&mut self, key: &str, receipt: Receipt, cx: &mut Context<Self>) {
        self.receipts.insert(key.to_owned(), receipt);
        cx.notify();
    }
    /// What is still to be done of a delivery.
    fn left(&self, reference: &str, cx: &App) -> Vec<Followed> {
        let all = followed(&self.notices.read(cx).all, reference);
        let left = all.into_iter();
        left.filter(|one| !self.receipt(&one.key()).finished)
            .collect()
    }

    /// Nothing more is to be done about it: the notification was answered by that.
    fn finish(&mut self, begun: &Begun, cx: &mut Context<Self>) {
        let receipt = Receipt {
            finished: true,
            ..Default::default()
        };
        self.keep(&begun.key, receipt, cx);
        let read = json!({ "ids": [begun.item], "read": true });
        cx.work(
            move |api| api.call_value("notifications.notification.read", &read),
            |_, _: Answer<Value>, _| {},
        );
    }

    /// Goes on with one of them where the person left it.
    fn review(&mut self, one: &Followed, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        let begun = Begun {
            key: one.key(),
            item: item.to_owned(),
        };
        let receipt = self.receipt(&begun.key);
        if receipt.pending.is_some() {
            return open(Route::of(["copilot", "approvals"]), window, cx);
        }
        if let Some(step) = receipt.next(&one.plan())
            && let Some(mut source) = one.source(cx)
        {
            source.begun = Some(begun);
            return self.prepare(step, receipt.file, source, window, cx);
        }
        if let Some(slot) = &one.slot {
            return confirm(slot.clone(), begun, window, cx);
        }
        let notice = one.notice.clone();
        if notice.preparation.is_some() || notice.minutes.is_some() {
            let notices = self.notices.clone();
            let body = move |_: &mut Window, cx: &mut App| {
                notices.update(cx, |notices, cx| {
                    match (&notice.preparation, &notice.minutes) {
                        (Some(prepared), _) => notices.preparation(&notice.id, prepared, cx),
                        (_, Some(minutes)) => notices.minutes(&notice.id, minutes, cx),
                        _ => div().into_any_element(),
                    }
                })
            };
            return tell(one.heading().to_owned(), 528., body, window, cx);
        }
        // The page has a dialog here whose only button leads to the place.
        if let Some(recap) = &notice.meeting_recap {
            open_link(&recap.link, window, cx);
        } else if let Some(todo) = &notice.todo {
            open(task(&todo.id), window, cx);
        } else if let Some(project) = &one.project {
            let to = Route::of(["projects", "p", &project.id]).with("section", "progress");
            open(to, window, cx);
        }
    }

    /// Fills in a step. What an earlier one made is read again: the person may have written on in it since.
    fn prepare(
        &mut self,
        step: Step,
        file: Option<String>,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.work_in(
            window,
            move |api| file.map(|file| again(&api, file)).transpose(),
            move |this, prior: Answer<Option<Written>>, window, cx| match prior {
                Ok(prior) => this.notices.update(cx, |_, cx| {
                    steps::begin(step, true, prior, &source, window, cx);
                }),
                Err(_) => toast_note(cx.text("copilot.material.changed"), window, cx),
            },
        );
    }
}

/// A file an earlier step made, as it is now.
fn again(api: &Api, file: String) -> Answer<Written> {
    let found: Value = api.get(&format!("/workspace-api/files/{file}"))?;
    if !found["trashedAt"].is_null() {
        return Err(refused(String::new()));
    }
    let text = match found["kind"].as_str() {
        Some("smartdoc" | "doc") => api.call_value("office.doc.read", &json!({ "id": file }))?,
        _ => Value::Null,
    };
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    Ok((file, word(&found["name"]), word(&text)))
}
fn refused(message: String) -> CallError {
    CallError::Refused(Box::new(Refused {
        code: "invalid_state".into(),
        message,
        ..Default::default()
    }))
}

/// Asks whether the proposed time is taken. It is only while the agent still proposes just that one.
fn confirm(slot: AgendaItem, begun: Begun, window: &mut Window, cx: &mut App) {
    let when = material::time(&slot, true, cx);
    let form = Form::new(window, cx, |form| {
        form.note_of(&when);
        form.note("copilot.projectAlert.preview");
    });
    let words = Ask::new(slot.title.clone(), cx.text("copilot.projectAlert.schedule"));
    let changed = cx.text("copilot.projectAlert.changed").to_string();
    let given = [("title", (&slot.title).into()), ("time", (&when).into())];
    let said = cx.text_with("copilot.projectAlert.scheduled", &given);
    ask(
        words.width(528.),
        form,
        move |api, _| {
            let now = api.call::<AgentConversationGet>(&AgentConversationGetInput::default())?;
            let mut now = now
                .notices
                .iter()
                .flat_map(|one| one.agenda.iter().flatten());
            let Some(block) = slot.block.as_ref().filter(|_| now.any(|one| *one == slot)) else {
                return Err(refused(changed.clone()));
            };
            let input = json!({
                "item": slot.task_id, "expectedVersion": slot.version, "start": block.start,
                "end": block.end, "timeZone": block.time_zone, "onlyIfFree": true,
            });
            api.call_value("todos.item.schedule", &input)
        },
        move |_, window, cx| {
            Told::here(cx).update(cx, |told, cx| told.finish(&begun, cx));
            toast(said.clone(), window, cx);
        },
        window,
        cx,
    );
}

/// A step that was begun in a notification has made something: the next one begins with it, or it was the last.
pub fn made(
    step: Step,
    source: &Source,
    begun: &Begun,
    made: Made,
    window: &mut Window,
    cx: &mut App,
) {
    let told = Told::here(cx);
    let next = place(&source.plan, step).and_then(|at| source.plan.get(at + 1).copied());
    let before = told.read(cx).receipt(&begun.key);
    if let Some(pending) = made.pending {
        let receipt = Receipt {
            pending: Some(pending),
            ..before
        };
        told.update(cx, |told, cx| told.keep(&begun.key, receipt, cx));
        let action = cx.text("copilot.next.reviewChange");
        let approvals = |window: &mut Window, cx: &mut App| {
            open(Route::of(["copilot", "approvals"]), window, cx);
        };
        return toast_with(saved(step, cx), action, approvals, window, cx);
    }
    if let Some(next) = next {
        let receipt = Receipt {
            step: Some(step),
            file: made.file.as_ref().map(|(id, ..)| id.clone()),
            ..Default::default()
        };
        return told.update(cx, |told, cx| {
            told.keep(&begun.key, receipt, cx);
            told.notices.update(cx, |_, cx| {
                steps::begin(next, true, made.file, source, window, cx);
            });
        });
    }
    told.update(cx, |told, cx| told.finish(begun, cx));
    match made.sent {
        Some(sent) => goes(sent, begun.key.clone(), before, window, cx),
        None => toast(saved(step, cx), window, cx),
    }
}
fn saved(step: Step, cx: &App) -> SharedString {
    let action = cx.text(&format!("copilot.next.draft.{step}")).to_string();
    cx.text_with("copilot.reminder.saved", &[("action", action.into())])
}

/// Says that a mail waits to go, for as long as it can be taken back. Taken back, the step is there again.
fn goes(sent: Sent, key: String, before: Receipt, window: &mut Window, cx: &mut App) {
    let until = cx.background_executor().now() + Duration::from_millis(sent.remaining);
    let words = cx.text("copilot.reminder.queued");
    Said::until(Kind::Done, until, move |_| words.clone(), cx)
        .action(cx.text("copilot.reminder.undo"), move |window, cx| {
            let undo = json!({ "mailbox": sent.mailbox, "send": sent.send });
            let (key, before) = (key.clone(), before.clone());
            Told::here(cx).update(cx, |_, cx| {
                cx.work_in(
                    window,
                    move |api| taken_back(api.call_value("mail.outbox.undo", &undo)),
                    move |told, answer: Answer<bool>, window, cx| match answer {
                        Ok(true) => {
                            told.keep(&key, before, cx);
                            toast(cx.text("copilot.reminder.undone"), window, cx);
                        }
                        Ok(false) => {
                            toast_note(cx.text("copilot.reminder.tooLate"), window, cx);
                        }
                        Err(error) => toast_problem(&error, window, cx),
                    },
                );
            });
        })
        .say(window, cx);
}
/// Whether a mail was held back. The workspace refuses it as a conflict once the mail is on its way.
fn taken_back(answer: Answer<Value>) -> Answer<bool> {
    match answer {
        Ok(answer) => Ok(answer["cancelled"] == true),
        Err(error) if error.code() == "conflict" => Ok(false),
        Err(error) => Err(error),
    }
}

/// Where a part of it stands.
#[derive(Clone, Copy, Default, PartialEq)]
enum Place {
    #[default]
    List,
    /// The list under the bell, which closes when it leads elsewhere.
    Bell,
    /// The card that comes by itself has the first of them alone.
    Card,
}

/// The part of one notification.
pub struct FollowUps {
    told: Entity<Told>,
    reference: String,
    item: String,
    place: Place,
    /// A card with nothing left to do was given back already.
    given_back: bool,
    _heard: Subscription,
}

impl Page for FollowUps {
    fn go(&mut self, route: &Route, _: &mut Window, cx: &mut Context<Self>) {
        self.reference = route.part(2).unwrap_or_default().to_owned();
        self.item = route.get("item").unwrap_or_default().to_owned();
        self.place = match route.get("place") {
            Some("bell") => Place::Bell,
            Some("card") => Place::Card,
            _ => Place::List,
        };
        self.look(cx);
        cx.notify();
    }
    /// The way on, which a card has beside its "Later".
    fn aside(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let told = self.told.read(cx);
        let one = told.left(&self.reference, cx).into_iter().next()?;
        let words = way_on(&one, &told.receipt(&one.key()), cx);
        let button = tonal(small_button("review").worded(words), cx);
        let button = button.on_click(cx.listener(move |this, _, window, cx| {
            this.review(&one, window, cx);
        }));
        Some(button.named("notice-review").into_any_element())
    }
}

/// What the button of one of them says, or its line in a list.
fn way_on(one: &Followed, receipt: &Receipt, cx: &App) -> SharedString {
    if receipt.pending.is_some() {
        return cx.text("copilot.next.reviewChange");
    }
    match receipt.next(&one.plan()) {
        Some(step) => {
            let action = cx.text(&format!("copilot.next.draft.{step}")).to_string();
            cx.text_with("copilot.next.review", &[("action", action.into())])
        }
        None if one.slot.is_some() => cx.text("copilot.reminder.checkTime"),
        None => cx.text("copilot.reminder.details"),
    }
}

impl FollowUps {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let told = Told::here(cx);
        Self {
            _heard: cx.observe(&told, |this, _, cx| {
                this.look(cx);
                cx.notify();
            }),
            told,
            reference: String::new(),
            item: String::new(),
            place: Place::default(),
            given_back: false,
        }
    }

    /// A card with nothing left to do gives way to the next one, as if it had not been shown.
    fn look(&mut self, cx: &mut Context<Self>) {
        let told = self.told.read(cx);
        let nothing = told.read.ready().is_some() && told.left(&self.reference, cx).is_empty();
        if nothing && self.place == Place::Card && !self.given_back && !self.item.is_empty() {
            self.given_back = true;
            self.give_back(true, cx);
        }
    }
    /// The notification goes back into the list.
    fn give_back(&self, unshown: bool, cx: &mut Context<Self>) {
        let mut input = json!({ "id": self.item });
        if unshown {
            input["unshown"] = true.into();
        }
        cx.work(
            move |api| api.call_value("notifications.attention.collapse", &input),
            |_, _: Answer<Value>, _| {},
        );
    }

    fn review(&mut self, one: &Followed, window: &mut Window, cx: &mut Context<Self>) {
        // Once it is looked at, no card has to come for it any more.
        self.give_back(false, cx);
        if self.place == Place::Bell {
            inside::leave(window, cx);
        }
        let (told, one, item) = (self.told.clone(), one.clone(), self.item.clone());
        window.defer(cx, move |window, cx| {
            told.update(cx, |told, cx| told.review(&one, &item, window, cx));
        });
    }

    /// The first of them as a card has it: what is wrong, with what, and until when.
    fn summary(&self, one: &Followed, pending: bool, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let project = one.project.as_ref();
        let quiet = pending || one.slot.is_some();
        let risk = project.and_then(|project| project.items.first());
        let risk = risk.filter(|_| !quiet);
        let notice = &one.notice;
        let status = if pending {
            Some("pending")
        } else if one.slot.is_some() {
            Some("slot")
        } else if notice.preparation.is_some() {
            Some("meeting")
        } else if notice.minutes.is_some() || notice.meeting_recap.is_some() {
            Some("recap")
        } else {
            risk.map(|risk| risk.kind.as_str())
        };
        let status = status.map(|status| {
            let words = cx.text(&format!("copilot.reminder.status.{status}"));
            let chip = match risk.map_or("", |risk| risk.kind.as_str()) {
                "overdue" | "deadline" | "missed" => state(words, Tone::Bad, cx),
                "conflict" | "overlap" | "behind" | "today" => state(words, Tone::Look, cx),
                _ => chip(words, paint.primary_container, paint.on_primary_container),
            };
            chip.relative().named("follow-up-state")
        });
        let heading = SharedString::from(one.heading().to_owned());
        let focus = match (&one.slot, risk) {
            (Some(slot), _) => slot.title.clone(),
            (_, Some(risk)) => risk.title.clone(),
            _ => one.first(cx),
        };
        let next = risk.is_some_and(|risk| {
            risk.overlap_with.is_some() || risk.prerequisite.is_some() || risk.open_task.is_some()
        });
        let subject = (!focus.is_empty() && (next || focus != *heading)).then(|| {
            let words = match risk {
                Some(risk) => about(risk, cx),
                None => StyledText::new(focus),
            };
            div()
                .line_clamp(2)
                .text_ellipsis()
                .text_size(px(14.))
                .line_height(px(20.))
                .child(words)
        });
        let time = one.slot.as_ref().map(|slot| material::time(slot, true, cx));
        let ink = paint.on_surface;
        let when = match (time, risk) {
            (Some(time), _) => Some(heavy(time.clone().into(), &time, Some(ink))),
            (_, Some(risk)) => {
                let day = dated(&risk.date, cx);
                let kind = match risk.kind.as_str() {
                    "behind" => "target",
                    "conflict" => "starts",
                    "overlap" => "overlap",
                    "missed" | "today" | "milestone" => "milestone",
                    _ => "due",
                };
                let id = format!("copilot.reminder.context.{kind}");
                let words = cx.text_with(&id, &[("date", (&day).into())]);
                Some(heavy(words, &day, Some(ink)))
            }
            _ => None,
        };
        let when = when.map(|when| {
            row()
                .gap(px(6.))
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(paint.on_surface_variant)
                .child(symbol("calendar_month").size(px(16.)))
                .child(div().flex_1().min_w_0().child(when))
        });
        column()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_shrink_1()
                            .line_clamp(2)
                            .text_ellipsis()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(MEDIUM)
                            .child(heading),
                    )
                    .children(status),
            )
            .children(subject)
            .children(when)
            .into_any_element()
    }

    /// One of them in a list: what it is, and what to do about it.
    fn line(
        &self,
        at: usize,
        one: Followed,
        receipt: &Receipt,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let step = receipt.next(&one.plan());
        let icon = match step {
            Some(step) => steps::icon(step),
            None if one.slot.is_some() => "calendar_month",
            None => "checklist",
        };
        let heading = one.heading();
        let title = one.slot.as_ref().map_or(heading, |slot| &slot.title);
        let title = SharedString::from(title.to_owned());
        let way = way_on(&one, receipt, cx);
        let summary = match &one.slot {
            Some(slot) => {
                let time = material::time(slot, false, cx);
                let given = [("task", heading.into()), ("time", time.into())];
                cx.text_with("copilot.reminder.time", &given)
            }
            None => {
                let first = one.first(cx);
                match first == *title {
                    true => way.clone(),
                    false => {
                        let given = [("action", way.to_string().into()), ("task", first.into())];
                        cx.text_with("copilot.reminder.context.step", &given)
                    }
                }
            }
        };
        let name = format!("follow-up {title}");
        row()
            .id(("follow-up", at))
            .role(Role::Button)
            .aria_label(format!("{title}, {summary}"))
            .relative()
            .w_full()
            .gap(px(12.))
            .p(px(8.))
            .rounded(px(8.))
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .child(
                row()
                    .flex_none()
                    .justify_center()
                    .size(px(36.))
                    .rounded_full()
                    .bg(paint.surface_container)
                    .text_color(paint.primary)
                    .child(symbol(icon).size(px(20.))),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(MEDIUM)
                            .child(cut(title)),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(paint.on_surface_variant)
                            .child(cut(summary)),
                    ),
            )
            .child(
                symbol("chevron_right")
                    .size(px(18.))
                    .text_color(paint.on_surface_variant),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.review(&one, window, cx);
            }))
            .named(name)
            .into_any_element()
    }

    /// The way to everything the agent told, where these are looked at one by one.
    fn history(&self, cx: &mut Context<Self>) -> AnyElement {
        let words = cx.text("copilot.reminder.history");
        row()
            .id("history")
            .role(Role::Link)
            .aria_label(words.clone())
            .relative()
            .self_start()
            .min_h(px(36.))
            .px(px(8.))
            .rounded(px(6.))
            .pressed(cx.paint().focus_ring)
            .text_size(px(13.))
            .line_height(px(18.))
            .font_weight(MEDIUM)
            .text_color(cx.paint().primary)
            .hover(|link| link.underline())
            .child(words)
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                if this.place == Place::Bell {
                    inside::leave(window, cx);
                }
                open(Route::of(["agent", "talk"]), window, cx);
            }))
            .named("follow-up-history")
            .into_any_element()
    }
}

/// A sentence with one of its parts set apart from the rest.
fn heavy(words: SharedString, part: &str, ink: Option<Hsla>) -> StyledText {
    let look = HighlightStyle {
        font_weight: Some(MEDIUM),
        color: ink,
        ..Default::default()
    };
    let at = words.rfind(part).filter(|_| !part.is_empty());
    let marks = at.map(|at| (at..at + part.len(), look));
    StyledText::new(words).with_highlights(marks)
}
/// What is wrong, with the task that comes first where the workspace knows it.
fn about(risk: &Item, cx: &App) -> StyledText {
    let subject = &risk.title;
    let (id, name, other) = match risk {
        Item {
            overlap_with: Some(other),
            ..
        } => ("clash", ["task", "other"], other),
        Item {
            prerequisite: Some(other),
            ..
        } => ("before", ["after", "before"], other),
        Item {
            open_task: Some(other),
            ..
        } => ("open", ["milestone", "task"], other),
        _ => return StyledText::new(subject.clone()),
    };
    let given = [(name[0], subject.into()), (name[1], (&other.title).into())];
    let words = cx.text_with(&format!("copilot.reminder.context.{id}"), &given);
    heavy(words, &other.title, None)
}

impl gpui::Render for FollowUps {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let told = self.told.read(cx);
        if let Loaded::Failed(_) = &told.read {
            let again = button("again").label(cx.text("copilot.reminder.retry"));
            let again = again.ghost().on_click(cx.listener(|this, _, _, cx| {
                this.told.update(cx, |told, cx| {
                    told.read = Loaded::Waiting;
                    told.read(cx);
                    cx.notify();
                });
            }));
            return row().child(again.named("follow-ups-again"));
        }
        if told.read.ready().is_none() {
            return row().relative().h(px(36.)).child(waiting(cx));
        }
        let left = told.left(&self.reference, cx);
        let left = left.into_iter().map(|one| {
            let receipt = told.receipt(&one.key());
            (one, receipt)
        });
        let left: Vec<_> = left.collect();
        let nothing = left.is_empty().then(|| {
            let words = ows_ui::parts::quiet(cx.text("copilot.reminder.caughtUp"), cx);
            words.relative().px(px(8.)).named("caught-up")
        });
        if self.place == Place::Card {
            let first = left.first();
            let first =
                first.map(|(one, receipt)| self.summary(one, receipt.pending.is_some(), cx));
            return column().children(nothing).children(first);
        }
        let lines = left.into_iter().enumerate();
        let lines = lines.map(|(at, (one, receipt))| self.line(at, one, &receipt, cx));
        let lines: Vec<_> = lines.collect();
        column()
            .gap(px(2.))
            .children(nothing)
            .children(lines)
            .child(self.history(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(id: &str, more: Value) -> Value {
        let mut project = json!({ "id": id, "title": id, "items": [] });
        let fields = project.as_object_mut().unwrap();
        fields.extend(more.as_object().unwrap().clone());
        project
    }
    fn slot(project: &str, block: bool) -> Value {
        let mut slot = json!({
            "projectId": project, "taskId": format!("{project}-task"), "title": format!("{project} task"),
            "version": 1,
        });
        if block {
            slot["block"] = json!({
                "start": "2026-12-29T09:00", "end": "2026-12-29T09:30", "timeZone": "UTC",
                "startAt": "2026-12-29T09:00:00Z", "endAt": "2026-12-29T09:30:00Z",
            });
        }
        slot
    }

    #[test]
    fn what_is_first_in_the_agenda_is_first_here() {
        let notices = json!([
            {
                "id": "today", "at": 1, "kind": "work", "title": "Projects",
                "projects": [
                    project("later", json!({ "steps": ["report"] })),
                    project("timed", json!({ "steps": [] })),
                    project("first", json!({ "steps": ["report", "mail"] })),
                    project("elsewhere", json!({ "reminder": "yesterday" })),
                ],
                "agenda": [slot("first", true), slot("timed", true), slot("later", false)],
            },
            {
                "id": "task", "at": 2, "kind": "work", "title": "Due", "dueGroup": "today",
                "todo": { "id": "t", "title": "Weekly report" },
            },
            { "id": "said", "at": 3, "kind": "work", "title": "Done", "dueGroup": "today" },
        ]);
        let notices: Vec<Notice> = serde_json::from_value(notices).unwrap();
        let all = followed(&notices, "today");
        let shown = all.iter().map(|one| (one.heading(), one.slot.is_some()));
        // A project whose only work is to take a time is there as that time, and once.
        let expected = [
            ("first", false),
            ("timed", true),
            ("later", false),
            ("Weekly report", false),
            ("first", true),
        ];
        assert_eq!(shown.collect::<Vec<_>>(), expected);
        assert_eq!(all[0].plan(), ["report", "mail"]);
        assert!(all[4].plan().is_empty() && all[0].key() != all[4].key());
    }

    #[test]
    fn it_goes_on_after_the_last_step_that_was_done() {
        let plan = ["report", "mail"];
        let mut receipt = Receipt::default();
        assert_eq!(receipt.next(&plan), Some("report"));
        receipt.step = Some("report");
        assert_eq!(receipt.next(&plan), Some("mail"));
        receipt.step = Some("mail");
        assert_eq!(receipt.next(&plan), None);
        assert_eq!(Receipt::default().next(&[]), None);
    }

    #[test]
    fn a_mail_is_held_back_or_has_gone_already() {
        assert!(taken_back(Ok(json!({ "cancelled": true }))).unwrap());
        assert!(!taken_back(Ok(json!({ "cancelled": false }))).unwrap());
        let gone = CallError::Refused(Box::new(Refused {
            code: "conflict".into(),
            ..Default::default()
        }));
        assert!(!taken_back(Err(gone)).unwrap());
        // That it could not be asked is neither.
        assert!(taken_back(Err(CallError::Offline)).is_err());
    }
}
