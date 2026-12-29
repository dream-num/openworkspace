//! A flow that runs as the organization: the service account it acts as, and who reviews what it asks.

use super::form::{hint, link, name_of, wrong};
use crate::{
    draw::{off, offered_in},
    flow::{Flow, Plain},
};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_api::{Capability, automation::FlowTurnon, identity::ServiceaccountList};
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Sides, Words,
    parts::{Waits, bare, button, column, framed, row, waiting_rows},
    pick::{Chosen, People},
};
use serde_json::{Value, json};

/// Who a flow that is on belongs to can change while it runs.
struct TaskOwner;
impl Capability for TaskOwner {
    const ID: &'static str = "automation.flow.taskowner.set";
    type Input = Value;
    type Output = Value;
}

/// What it came to: the flow as it is now.
pub struct Settled(pub Flow);

pub struct Organization {
    flow: Flow,
    revision: i64,
    /// The accounts and the members, each as the workspace lists them.
    known: Loaded<(Vec<Value>, Vec<Value>)>,
    account: String,
    owner: Option<String>,
    people: Option<(Entity<People>, Subscription)>,
    busy: bool,
    problem: Option<SharedString>,
    /// Someone else changed it meanwhile.
    conflict: bool,
}
impl EventEmitter<Settled> for Organization {}

/// Opens the dialog. Whoever opens it hears `Settled`.
pub fn open(flow: &Flow, revision: i64, window: &mut Window, cx: &mut App) -> Entity<Organization> {
    let service = flow.service.as_ref();
    let view = cx.new(|cx| {
        cx.work(
            |api| {
                let input = Default::default();
                let accounts = api.call_value(ServiceaccountList::ID, &json!({}))?;
                let members = api.call::<ows_api::organization::MemberList>(&input)?;
                let accounts = accounts["accounts"].as_array().cloned();
                let members = serde_json::to_value(members).unwrap_or_default();
                let members = members.as_array().cloned();
                Ok((accounts.unwrap_or_default(), members.unwrap_or_default()))
            },
            |this: &mut Organization, answer, cx| {
                this.known.take(answer);
                cx.notify();
            },
        );
        Organization {
            account: service.map(|one| one.id.clone()).unwrap_or_default(),
            owner: service.and_then(|one| one.task_owner.clone()),
            flow: flow.clone(),
            revision,
            known: Loaded::Waiting,
            people: None,
            busy: false,
            problem: None,
            conflict: false,
        }
    });
    let shown = view.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        framed(dialog, cx.text("flows.orgApprovals.title"), 560.).child(shown.clone())
    });
    view
}

fn text<'a>(one: &'a Value, key: &str) -> &'a str {
    one[key].as_str().unwrap_or_default()
}
fn may_own(member: &Value) -> bool {
    text(member, "state") == "active" && text(member, "role") != "guest"
}

impl Organization {
    /// Whether the flow is on, so that only its task owner can change.
    fn is_on(&self) -> bool {
        self.flow.enabled && self.flow.service.is_some()
    }
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        self.problem = None;
        cx.notify();
        let (id, account, owner) = (&self.flow.id, &self.account, &self.owner);
        if self.is_on() {
            let version = self.flow.service.as_ref();
            let version = version.map(|one| one.task_owner_version);
            let input = json!({
                "id": id, "serviceAccount": account, "taskOwner": owner, "expectedVersion": version,
            });
            cx.call_in::<TaskOwner>(window, input, Self::settled);
        } else {
            let input = json!({
                "id": id, "revision": self.revision, "serviceAccount": account, "taskOwner": owner,
            });
            cx.call_in::<Plain<FlowTurnon>>(window, input, Self::settled);
        }
    }
    fn read_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let input = json!({ "id": self.flow.id });
        cx.call_in::<Plain<ows_api::automation::FlowGet>>(window, input, Self::settled);
    }
    fn settled(&mut self, answer: Answer<Value>, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        match answer {
            Ok(flow) => {
                if let Some(flow) = Flow::read(flow) {
                    cx.emit(Settled(flow));
                }
                window.close_dialog(cx);
            }
            Err(error) => {
                self.conflict = error.code() == "conflict";
                self.problem = Some(cx.problem(&error));
            }
        }
        cx.notify();
    }

    /// The field that finds an employee, made once it is known who may not be chosen.
    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<People>> {
        let (_, members) = self.known.ready()?;
        if self.people.is_none() {
            let not = members.iter().filter(|one| !may_own(one));
            let not: Vec<_> = not.map(|one| text(one, "userId").to_owned()).collect();
            let said = cx.text("flows.orgApprovals.chooseOwner");
            let people = cx.new(|cx| People::new(said, window, cx).members_only().without(not));
            let heard = cx.subscribe_in(&people, window, |this, people, _: &Chosen, window, cx| {
                let chosen = people.read(cx).chosen().first().cloned();
                if let Some(someone) = chosen {
                    people.update(cx, |people, cx| people.clear(window, cx));
                    this.owner = Some(someone.id);
                    cx.notify();
                }
            });
            self.people = Some((people, heard));
        }
        self.people.as_ref().map(|(people, _)| people.clone())
    }
}

impl Render for Organization {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let find = self.find(window, cx);
        let on = self.is_on();
        let cancel = bare(button("cancel-organization"), cx)
            .label(cx.text("flows.cancel"))
            .on_click(|_, window, cx| window.close_dialog(cx));
        let Some((accounts, members)) = self.known.ready() else {
            return column()
                .w_full()
                .gap(px(16.))
                .child(match &self.known {
                    Loaded::Failed(error) => wrong(cx.problem(error), cx).into_any_element(),
                    _ => waiting_rows(3).into_any_element(),
                })
                .child(row().justify_to_end().child(cancel));
        };
        let accounts = accounts.iter().filter(|one| text(one, "state") == "active");
        let mut offers: Vec<(String, SharedString)> = accounts
            .map(|one| (text(one, "id").into(), text(one, "name").to_owned().into()))
            .collect();
        let none = offers.is_empty();
        let available = offers.iter().any(|(id, _)| *id == self.account);
        offers.insert(
            0,
            (String::new(), cx.text("flows.orgApprovals.chooseAccount")),
        );
        if let Some(service) = self.flow.service.as_ref().filter(|_| on && !available) {
            offers.push((service.id.clone(), service.name.clone().into()));
        }
        let holds = offers.iter().find(|(id, _)| *id == self.account);
        let holds = holds.unwrap_or(&offers[0]).1.clone();
        let low = crate::draw::holds("account", holds, cx);
        let low = low.h(px(36.)).rounded(px(8.));
        let account = if on || self.busy {
            // Which account a flow that is on runs as is changed by turning it off first.
            div().child(off(low, cx))
        } else {
            let labels = offers.iter();
            let labels = labels.map(|(id, label)| (Some(*id == self.account), label.clone()));
            let view = cx.entity().downgrade();
            let labels = labels.collect();
            offered_in("account".into(), low, labels, move |at, _, cx| {
                let id = offers[at].0.clone();
                let set = |this: &mut Self, cx: &mut Context<Self>| {
                    this.account = id;
                    cx.notify();
                };
                view.update(cx, set).ok();
            })
        };
        let label = div()
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(paint.on_surface_variant)
            .says(cx.text("flows.orgApprovals.account"));
        let account = column().w_full().gap(px(4.)).child(label).child(account);
        let none = none.then(|| hint(cx.text("flows.orgApprovals.noAccounts"), cx));

        let quiet = |id: &str| {
            let said = div().text_color(paint.on_surface_variant);
            said.says(cx.text(id))
        };
        let version = self.flow.service.as_ref();
        let version = version.filter(|_| on).map(|one| one.task_owner_version);
        let person = self.owner.as_ref().map(|owner| {
            let member = members.iter().find(|one| text(one, "userId") == owner);
            (member, member.is_some_and(may_own))
        });
        let missing = person.is_some_and(|(_, may)| !may);
        let who: SharedString = match person {
            None => cx.text("flows.orgApprovals.admins"),
            Some((Some(member), _)) => text(member, "name").to_owned().into(),
            Some((None, _)) => cx.text("flows.orgApprovals.former"),
        };
        let clear = self.owner.is_some().then(|| {
            link("clear-owner", "", cx.text("flows.orgApprovals.clear"), cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.owner = None;
                    cx.notify();
                }))
                .named("clear-owner")
        });
        let owner = column()
            .w_full()
            .child(name_of(cx.text("flows.orgApprovals.owner")))
            .child(
                div()
                    .text_color(paint.on_surface_variant)
                    .says(who)
                    .relative()
                    .named("task-owner"),
            )
            .children(missing.then(|| quiet("flows.orgApprovals.unavailable")))
            .children(find.map(|find| {
                div()
                    .relative()
                    .w(px(260.))
                    .mt(px(16.))
                    .child(find)
                    .named("find-owner")
            }))
            .children(clear.map(|clear| row().mt(px(4.)).child(clear)));

        let unchanged = version.is_some_and(|version| version > 0)
            && self
                .flow
                .service
                .as_ref()
                .and_then(|one| one.task_owner.as_ref())
                == self.owner.as_ref();
        let settle = if self.conflict {
            button("settle-organization")
                .primary()
                .label(cx.text("flows.orgApprovals.reload"))
                .waits(self.busy, cx)
                .on_click(cx.listener(|this, _, window, cx| this.read_again(window, cx)))
        } else {
            let label = match on {
                true => "flows.orgApprovals.save",
                false => "flows.orgApprovals.enable",
            };
            button("settle-organization")
                .primary()
                .label(cx.text(label))
                .waits(self.busy || !available || missing || unchanged, cx)
                .on_click(cx.listener(|this, _, window, cx| this.settle(window, cx)))
        };
        let problem = self.problem.clone().map(|said| wrong(said, cx));
        column()
            .w_full()
            .gap(px(16.))
            .child(account)
            .children(none)
            .child(quiet("flows.orgApprovals.routing"))
            .children((version == Some(0)).then(|| quiet("flows.orgApprovals.optIn")))
            .child(owner)
            .children(problem)
            .child(
                row()
                    .justify_to_end()
                    .gap(px(8.))
                    .child(cancel.named("cancel-organization"))
                    .child(settle.named("settle-organization")),
            )
    }
}
