//! A report given to the account of the organization that delivers it: the document is read here first, the account may
//! then see that version, and what it is asked to send goes on as a run.

use crate::{
    Flows,
    draw::{entered, holds, offered},
    editor::form::{labeled, wrong},
    flow::{Flow, Plain},
};
use gpui::{
    App, AppContext, Context, Div, Entity, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::{
    WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::{
    Capability,
    automation::{FlowGet, FlowList, FlowRun},
    drive::{AccessGet, AccessGrant, FileList},
};
use ows_ui::{
    CallError, Calls, Loaded, Named, Paints, Route, Sides, Words, Workspace, open,
    parts::{
        Ask, Waits, bare, button, column, framed, row, toast_note, toast_problem, waiting_rows,
    },
    people::agent,
    route::encode,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::SystemTime;

/// The words of a document, as whoever is asked to read it gets them.
struct Text;
impl Capability for Text {
    const ID: &'static str = "office.doc.read";
    type Input = Value;
    type Output = String;
}

/// The words that were read, and what tells that version from every other.
struct Reviewed {
    text: SharedString,
    digest: String,
}
fn digest(text: &str) -> String {
    let bytes = Sha256::digest(text.as_bytes());
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub struct Report {
    flow: Flow,
    documents: Loaded<Vec<Value>>,
    document: String,
    /// The version that a reviewer already accepted. No other document can be chosen then, and no other text given.
    accepted: Option<String>,
    reviewed: Option<Loaded<Reviewed>>,
    /// The address of the version the account may now see. What is asked of it comes after that.
    link: Option<String>,
    sender: String,
    recipient: Entity<InputState>,
    subject: Entity<InputState>,
    /// What was asked last and under which key, so that asking again after a break sends nothing twice.
    asked: Option<(Value, String)>,
    shows_link: bool,
    busy: bool,
    problem: Option<SharedString>,
    _typed: [Subscription; 2],
}

/// Opens the dialog for a flow that delivers reports.
pub fn share(flow: &Flow, window: &mut Window, cx: &mut App) {
    open_for(flow, None, window, cx);
}

/// Opens it for a version that was accepted, which is known by its document and by what tells its text from others.
/// Where several flows deliver reports, the person says which.
pub fn deliver(document: String, version: String, window: &mut Window, cx: &mut Context<Flows>) {
    let accepted = (document, version);
    cx.call_in::<Plain<FlowList>>(window, json!({}), move |_, answer, window, cx| {
        let flows = match answer {
            Ok(flows) => Flow::list(flows).into_iter(),
            Err(error) => return toast_problem(&error, window, cx),
        };
        let flows = flows.filter(|flow| flow.report_delivery.is_some() && flow.service.is_some());
        let flows: Vec<Flow> = flows.collect();
        match flows.as_slice() {
            [] => toast_note(cx.text("flows.report.noFlow"), window, cx),
            [flow] => open_for(flow, Some(accepted), window, cx),
            _ => which(flows, accepted, window, cx),
        }
    });
}
fn which(flows: Vec<Flow>, accepted: (String, String), window: &mut Window, cx: &mut App) {
    let chosen: Entity<Option<usize>> = cx.new(|_| None);
    let (shown, ready, done) = (chosen.clone(), chosen.clone(), chosen);
    let names = flows.iter().map(|flow| {
        let account = flow.service.as_ref().map_or("", |one| &one.name);
        SharedString::from(format!("{} \u{b7} {account}", flow.name))
    });
    let names: Vec<SharedString> = names.collect();
    let title = cx.text("flows.report.propose");
    Ask::new(title.clone(), title)
        .ready(move |cx| ready.read(cx).is_some())
        .open(
            move |_, cx| {
                let at = *shown.read(cx);
                let value = at.map_or_else(
                    || cx.text("flows.report.chooseFlow"),
                    |at| names[at].clone(),
                );
                let labels = names.iter().enumerate();
                let labels = labels.map(|(one, name)| (Some(one) == at, name.clone()));
                let set = shown.clone();
                let field = offered("report-flow", value, labels.collect(), cx, {
                    move |at, _, cx| {
                        set.update(cx, |chosen, cx| {
                            *chosen = Some(at);
                            cx.notify();
                        })
                    }
                });
                labeled(cx.text("flows.report.deliveryFlow"), field).into_any_element()
            },
            move |window, cx| {
                let Some(at) = *done.read(cx) else {
                    return false;
                };
                let (flow, accepted) = (flows[at].clone(), accepted.clone());
                window.defer(cx, move |window, cx| {
                    open_for(&flow, Some(accepted), window, cx);
                });
                true
            },
            window,
            cx,
        );
}

fn open_for(flow: &Flow, accepted: Option<(String, String)>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let mut view = Report::new(flow, window, cx);
        if let Some((document, version)) = accepted {
            view.accepted = Some(version);
            view.choose(document, cx);
        }
        view
    });
    let titled = view.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let title = titled.read(cx).title(cx);
        framed(dialog, title, 560.).child(view.clone())
    });
}

impl Report {
    fn new(flow: &Flow, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let recipient = cx.new(|cx| InputState::new(window, cx));
        let subject = cx.new(|cx| InputState::new(window, cx));
        let heard =
            |_: &mut Self, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            };
        let typed = [
            cx.subscribe(&recipient, heard),
            cx.subscribe(&subject, heard),
        ];
        cx.call::<Plain<FileList>>(json!({}), |this, answer, cx| {
            this.documents.take(answer.map(|files| {
                let files = files.as_array().cloned().unwrap_or_default();
                files.into_iter().filter(may_be_given).collect()
            }));
            cx.notify();
        });
        let senders = flow.report_delivery.as_ref().map(|one| &one.senders);
        let sender = senders
            .filter(|all| all.len() == 1)
            .map(|all| all[0].clone());
        Self {
            flow: flow.clone(),
            documents: Loaded::Waiting,
            document: String::new(),
            accepted: None,
            reviewed: None,
            link: None,
            sender: sender.unwrap_or_default(),
            recipient,
            subject,
            asked: None,
            shows_link: false,
            busy: false,
            problem: None,
            _typed: typed,
        }
    }
    fn account(&self) -> (&str, &str) {
        let service = self.flow.service.as_ref();
        service.map_or(("", ""), |one| (&one.id, &one.name))
    }
    fn document_name(&self) -> Option<String> {
        let known = self.documents.ready()?;
        let one = known.iter().find(|one| one["id"] == *self.document)?;
        one["name"].as_str().map(str::to_owned)
    }
    fn title(&self, cx: &App) -> Div {
        let (id, name) = self.account();
        let face = self.flow.service.as_ref().and_then(|one| one.face.as_ref());
        let face = face.map(|face| ows_ui::people::Face {
            shape: face.shape.clone(),
            color: face.color.clone(),
            eyes: face.eyes.clone(),
        });
        let state = if self.busy { "working" } else { "waiting" };
        let (said, of) = match self.link {
            Some(_) => ("flows.report.deliveryOf", self.document_name()),
            None => ("flows.report.share", None),
        };
        let of = of.unwrap_or_else(|| name.to_owned());
        row()
            .gap(px(12.))
            .child(agent(id, name.to_owned(), face, state, 40.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .says(cx.text_with(said, &[("name", of.into())])),
            )
    }

    fn choose(&mut self, document: String, cx: &mut Context<Self>) {
        self.document = document;
        self.review(cx);
    }
    fn review(&mut self, cx: &mut Context<Self>) {
        self.problem = None;
        self.reviewed = (!self.document.is_empty()).then_some(Loaded::Waiting);
        cx.notify();
        if self.document.is_empty() {
            return;
        }
        let asked = self.document.clone();
        let mut input = json!({ "id": asked });
        if let Some(version) = &self.accepted {
            input["expectedDigest"] = version.clone().into();
        }
        cx.call::<Text>(input, move |this, answer, cx| {
            if this.document == asked {
                this.reviewed = Some(match answer {
                    Ok(text) => Loaded::Ready(Reviewed {
                        digest: digest(&text),
                        text: text.into(),
                    }),
                    Err(error) => Loaded::Failed(error),
                });
                cx.notify();
            }
        });
    }
    /// Gives the account the version that was read, as long as neither it nor the flow changed since.
    fn give(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Loaded::Ready(reviewed)) = &self.reviewed else {
            return;
        };
        let (flow, document) = (self.flow.id.clone(), self.document.clone());
        let (account, name) = self.account();
        let (account, name) = (account.to_owned(), name.to_owned());
        let (active, digest) = (self.flow.active_revision, reviewed.digest.clone());
        let link = {
            let of = Workspace::of(cx).api.address();
            format!("{of}/d/{}?review={digest}", encode(&document))
        };
        self.busy = true;
        self.problem = None;
        cx.notify();
        cx.work_in(
            window,
            move |api| -> Result<bool, CallError> {
                let live = api.call_value(FlowGet::ID, &json!({ "id": flow }))?;
                let service = &live["service"];
                if live["reportDelivery"].is_null()
                    || service["id"] == Value::Null
                    || service["id"] != *account
                    || service["name"] != *name
                    || live["activeRevision"].as_i64() != active
                {
                    return Ok(false);
                }
                api.call::<Text>(&json!({ "id": document, "expectedDigest": digest }))?;
                let access = api.call_value(AccessGet::ID, &json!({ "id": document }))?;
                let mut grants = access["grants"].as_array().into_iter().flatten();
                let sees = grants.any(|one| {
                    one["subject"]["kind"] == "user" && one["subject"]["id"] == *account
                });
                if !sees {
                    let subject = json!({ "kind": "user", "id": account });
                    let grant = json!({ "id": document, "subject": subject, "role": "viewer" });
                    api.call_value(AccessGrant::ID, &grant)?;
                }
                Ok(true)
            },
            move |this, answer, _, cx| {
                this.busy = false;
                match answer {
                    Ok(true) => this.link = Some(link),
                    Ok(false) => this.problem = Some(cx.text("flows.report.changed")),
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            },
        );
    }
    fn written(&self, cx: &App) -> Option<(String, String)> {
        let text = |state: &Entity<InputState>| state.read(cx).value().trim().to_owned();
        let (recipient, subject) = (text(&self.recipient), text(&self.subject));
        let whole = recipient.contains('@') && !subject.is_empty() && !self.sender.is_empty();
        whole.then_some((recipient, subject))
    }
    /// Asks the account to deliver it. Who reviews that sees it before anything is sent.
    fn propose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(link), Some((recipient, subject))) = (&self.link, self.written(cx)) else {
            return;
        };
        let Some(revision) = self.flow.active_revision.filter(|_| !self.busy) else {
            return;
        };
        let values = json!({
            "report": link, "sender": self.sender, "recipient": recipient, "subject": subject,
        });
        if self
            .asked
            .as_ref()
            .is_none_or(|(before, _)| *before != values)
        {
            let now = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
            let key = format!("report-{}-{:x}", self.flow.id, now.as_nanos());
            self.asked = Some((values.clone(), key));
        }
        let key = self.asked.as_ref().map(|(_, key)| key.clone());
        let key = key.unwrap_or_default();
        let input = json!({
            "id": self.flow.id, "mode": "live", "input": values,
            "reportProposal": { "service": self.account().0, "revision": revision },
        });
        self.busy = true;
        self.problem = None;
        cx.notify();
        cx.work_in(
            window,
            move |api| api.call_once::<Plain<FlowRun>>(&input, &key),
            |this, answer, window, cx| {
                this.busy = false;
                match answer {
                    Ok(started) => {
                        window.close_dialog(cx);
                        let run = started["run"].as_str().unwrap_or_default();
                        open(Route::of(["flows", "r", run]), window, cx);
                    }
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            },
        );
    }

    /// Which document, and what it says.
    fn first(&self, cx: &mut Context<Self>) -> Div {
        let form = column().w_full().gap(px(16.));
        let documents = match &self.documents {
            Loaded::Waiting => return form.child(waiting_rows(2)),
            Loaded::Failed(error) => return form.child(wrong(cx.problem(error), cx)),
            Loaded::Ready(documents) => documents,
        };
        let text = |one: &Value, key: &str| one[key].as_str().unwrap_or_default().to_owned();
        let mut offers = vec![(String::new(), cx.text("flows.report.choose"))];
        let known = documents.iter();
        offers.extend(known.map(|one| (text(one, "id"), text(one, "name").into())));
        let value = offers.iter().find(|(id, _)| *id == self.document);
        let value = value.unwrap_or(&offers[0]).1.clone();
        let field = if self.busy || self.accepted.is_some() {
            div().child(holds("report", value, cx).opacity(0.6))
        } else {
            let labels = offers.iter();
            let labels = labels.map(|(id, label)| (*id == self.document, label.clone()));
            let (labels, view) = (labels.collect(), cx.entity().downgrade());
            offered("report", value, labels, cx, move |at, _, cx| {
                let id = offers[at].0.clone();
                view.update(cx, |this, cx| this.choose(id, cx)).ok();
            })
        };
        let paint = cx.paint();
        let shown = self.reviewed.as_ref().map(|reviewed| match reviewed {
            Loaded::Waiting => waiting_rows(3).into_any_element(),
            Loaded::Failed(error) => wrong(cx.problem(error), cx).into_any_element(),
            Loaded::Ready(reviewed) => labeled(
                cx.text("flows.report.reviewText"),
                div()
                    .w_full()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.surface)
                    .child(
                        div()
                            .id("report-text")
                            .max_h(px(300.))
                            .px(px(16.))
                            .py(px(12.))
                            .says(reviewed.text.clone())
                            .overflow_y_scrollbar(),
                    ),
            )
            .into_any_element(),
        });
        let failed = matches!(self.reviewed, Some(Loaded::Failed(_)));
        let again = (failed || self.problem.is_some()) && !self.document.is_empty();
        let again = again.then(|| {
            let again = button("read-report").label(cx.text("flows.report.reload"));
            let again = again.on_click(cx.listener(|this, _, _, cx| this.review(cx)));
            row().child(again.named("read-report"))
        });
        form.child(labeled(cx.text("flows.report.document"), field))
            .children(shown)
            .children(again)
    }
    /// What the account is asked to send, and to whom.
    fn second(&self, link: &str, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let delivery = self.flow.report_delivery.as_ref();
        let senders = delivery.map(|one| one.senders.clone()).unwrap_or_default();
        let none = senders.is_empty();
        let mut offers = vec![];
        if senders.len() != 1 {
            offers.push((String::new(), cx.text("flows.report.chooseSender")));
        }
        offers.extend(senders.into_iter().map(|one| (one.clone(), one.into())));
        let value: SharedString = match offers.iter().find(|(one, _)| *one == self.sender) {
            Some((_, label)) => label.clone(),
            None => cx.text("flows.report.chooseSender"),
        };
        let labels = offers.iter();
        let labels = labels.map(|(one, label)| (*one == self.sender, label.clone()));
        let (labels, view) = (labels.collect(), cx.entity().downgrade());
        let from = offered("report-from", value, labels, cx, move |at, _, cx| {
            let one = offers[at].0.clone();
            let set = |this: &mut Self, cx: &mut Context<Self>| {
                this.sender = one;
                cx.notify();
            };
            view.update(cx, set).ok();
        });
        let (_, account) = self.account();
        let quiet = |said: SharedString| div().text_color(paint.on_surface_variant).says(said);
        let reviewer = delivery.and_then(|one| one.reviewer.as_ref());
        let reviewer = match reviewer {
            Some(one) => cx.text_with("flows.report.reviewer", &[("name", (&one.name).into())]),
            None => cx.text("flows.report.fallback"),
        };
        let shared = [("name", account.to_owned().into())];
        let fold = crate::draw::marker(self.shows_link, 14.).ms(px(-3.));
        let head = row()
            .id("report-link")
            .gap(px(4.))
            .cursor_pointer()
            .text_color(paint.primary)
            .tab_index(0)
            .role(gpui::Role::Button)
            .aria_label(cx.text("flows.report.versionLink"))
            .aria_expanded(self.shows_link)
            .focus_visible(|head| head.underline())
            .child(fold)
            .says(cx.text("flows.report.versionLink"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_link = !this.shows_link;
                cx.notify();
            }));
        let shown = self
            .shows_link
            .then(|| crate::draw::code(link.to_owned(), cx));
        column()
            .w_full()
            .gap(px(16.))
            .child(quiet(cx.text_with("flows.report.shared", &shared)))
            .child(labeled(cx.text("flows.report.from"), from))
            .children(none.then(|| quiet(cx.text("flows.report.noSender"))))
            .child(labeled(
                cx.text("flows.report.to"),
                entered("report-to", &self.recipient, cx),
            ))
            .child(labeled(
                cx.text("flows.report.subject"),
                entered("report-subject", &self.subject, cx),
            ))
            .child(quiet(reviewer))
            .child(
                column()
                    .gap(px(8.))
                    .child(row().child(head))
                    .children(shown),
            )
    }
}

/// A document of the workspace's own that the person may give to others.
fn may_be_given(file: &Value) -> bool {
    let role = file["role"].as_str().unwrap_or_default();
    let may = file["capabilities"]["canShare"].as_bool();
    ["doc", "smartdoc"].contains(&file["kind"].as_str().unwrap_or_default())
        && file["trashedAt"].is_null()
        && may.unwrap_or(!["viewer", "commenter"].contains(&role))
}

impl Render for Report {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let link = self.link.clone();
        let form = match &link {
            Some(link) => self.second(link, cx),
            None => self.first(cx),
        };
        let leave = bare(button("leave-report"), cx)
            .label(cx.text(match link {
                Some(_) => "flows.report.done",
                None => "flows.cancel",
            }))
            .on_click(|_, window, cx| window.close_dialog(cx));
        let go = if link.is_some() {
            button("propose-report")
                .primary()
                .label(cx.text("flows.report.propose"))
                .waits(self.busy || self.written(cx).is_none(), cx)
                .on_click(cx.listener(|this, _, window, cx| this.propose(window, cx)))
        } else {
            let read = matches!(self.reviewed, Some(Loaded::Ready(_)));
            // What the person may not share cannot be given either.
            let read = read && self.document_name().is_some();
            button("give-report")
                .primary()
                .label(cx.text("flows.report.giveView"))
                .waits(self.busy || !read, cx)
                .on_click(cx.listener(|this, _, window, cx| this.give(window, cx)))
        };
        form.children(self.problem.clone().map(|said| wrong(said, cx)))
            .child(
                row()
                    .justify_to_end()
                    .gap(px(8.))
                    .child(leave.named("leave-report"))
                    .child(go.named("go-report")),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_told_by_its_text() {
        let known = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert_eq!(digest("hello"), known);
    }
    #[test]
    fn a_report_is_a_document_one_may_share() {
        let file = |kind: &str, role: &str| json!({ "kind": kind, "role": role });
        assert!(may_be_given(&file("smartdoc", "manager")));
        assert!(!may_be_given(&file("doc", "viewer")));
        assert!(!may_be_given(&file("sheet", "manager")));
    }
}
