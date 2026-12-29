//! Who has the file and what they may do: the part of the dialog that manages it. Everything in it goes through the
//! workspace, which decides, and what it refuses is said in its words.

use super::{
    field::{Field, Finds, Happened, stands},
    found::Pick,
    look::{filled, foot, impact, lined, note, refusal},
    names::Names,
    public::Public,
    rules::{Trusted, first, may_be_public, offered},
};
use crate::{
    access::{Access, Subject},
    file::File,
};
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, EventEmitter, Focusable, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder,
    px,
};
use ows_api::{
    Capability,
    drive::{AccessGrant, AccessRevoke, AccessSettingsUpdate},
    organization::{
        AudienceList, AudienceListInput, DepartmentList, DepartmentListInput, DomainList,
        DomainListInput, RoleList, RoleListInput, TrusteddomainList, TrusteddomainListInput,
    },
};
use ows_client::{Api, CallError};
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Sides, Words, Workspace,
    fields::Offer,
    parts::{column, row},
    share::{Policy, Shared, Then},
};
use serde_json::json;
use std::{collections::HashSet, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    People,
    Adding,
    Settings,
}
/// The dialog is to close.
pub struct Leave;

pub struct Share {
    pub(super) file: File,
    pub(super) policy: Option<Policy>,
    publication: bool,
    pub(super) parts: Option<Then>,
    pub(super) access: Loaded<Access>,
    /// Why the person may not see who has the file. The rest of the dialog still works.
    pub(super) hidden: Option<SharedString>,
    pub view: View,
    pub(super) field: Entity<Field>,
    pub(super) role: String,
    /// The role somebody new has at first.
    first: &'static str,
    pub(super) notify: bool,
    pub(super) names: Names,
    trusted: Trusted,
    pub(super) public: Option<Entity<Public>>,
    pub(super) outputs: bool,
    pub(super) collaboration: bool,
    pub(super) help: bool,
    /// Whether there is an assistant to ask. Not known while it is looked up.
    pub(super) asks: Option<bool>,
    guidance: Option<SharedString>,
    failure: Option<SharedString>,
    copied: usize,
    said: bool,
    pub busy: bool,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Leave> for Share {}

impl Share {
    pub fn new(
        file: File,
        shared: &Shared,
        policy: Option<Policy>,
        publication: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let roles = offered(&file, policy.as_ref());
        let shares = file.capabilities.can_share && !roles.is_empty();
        let hint = cx.text(if shares {
            "drive.share.addPeopleAndGroups"
        } else {
            "drive.share.cannotAddPeople"
        });
        let field = cx.new(|cx| {
            let mut field = Field::new(Finds::Holders, hint, window, cx);
            field.off = !shares;
            field
        });
        let mut heard = vec![cx.follow(&["files.", "drive.", "authorization."], Self::read)];
        heard.push(
            cx.subscribe_in(&field, window, |this, _, event, _, cx| match event {
                Happened::Typed => {
                    this.guidance = None;
                    cx.notify();
                }
                Happened::Chosen => this.chosen(cx),
                Happened::Outsider(who) => this.outsider(who, cx),
            }),
        );
        let public = may_be_public(&file, publication || policy.is_some()).then(|| {
            let id = file.id.clone();
            cx.new(|cx| Public::new(id, window, cx))
        });
        heard.extend(
            public
                .as_ref()
                .map(|public| cx.observe(public, |_, _, cx| cx.notify())),
        );
        let wanted = shared.role.or(policy.map(|policy| policy.first));
        let first = first(&roles, wanted.unwrap_or("editor"));
        let mut this = Self {
            file,
            policy,
            publication,
            parts: shared.parts.clone(),
            access: Loaded::Waiting,
            hidden: None,
            view: View::People,
            field,
            role: first.into(),
            first,
            notify: true,
            names: Names::default(),
            trusted: Trusted::default(),
            public,
            outputs: false,
            collaboration: false,
            help: false,
            asks: None,
            guidance: None,
            failure: None,
            copied: 0,
            said: false,
            busy: false,
            _heard: heard,
        };
        this.read(cx);
        this.look_around(cx);
        this
    }

    /// Reads what the organization has beside its people. A guest does not see the directory: then these answer
    /// nothing, and nothing of them is offered.
    fn look_around(&mut self, cx: &mut Context<Self>) {
        let departments = DepartmentListInput::default();
        cx.read::<DepartmentList>("", departments, |this, answer, cx| {
            let departments = answer.map(|answer| answer.departments).unwrap_or_default();
            this.names.departments = departments;
            let mut active = this.names.departments.clone();
            active.retain(|one| one.state == "active");
            this.field
                .update(cx, |field, _| field.organization.departments = active);
        });
        cx.read::<AudienceList>("", AudienceListInput {}, |this, answer, _| {
            this.names.audiences = answer.unwrap_or_default();
        });
        cx.read::<RoleList>("", RoleListInput::default(), |this, answer, cx| {
            this.names.roles = answer.map(|answer| answer.roles).unwrap_or_default();
            let roles = this.names.roles.clone();
            this.field
                .update(cx, |field, _| field.organization.roles = roles);
        });
        // Only who administers the organization may read where guests may come from.
        if Workspace::of(cx).me.administers() {
            cx.work(
                |api| {
                    let trusted = api.call::<TrusteddomainList>(&TrusteddomainListInput::default());
                    let own = api
                        .call::<DomainList>(&DomainListInput {})
                        .unwrap_or_default();
                    trusted.map(|trusted| {
                        let own = own.into_iter().filter(|one| one.verified_at.is_some());
                        let own = own.map(|one| one.domain);
                        let domains = trusted.domains.into_iter().map(|one| one.domain);
                        Trusted {
                            only: trusted.only,
                            domains: domains.chain(own).map(|one| one.to_lowercase()).collect(),
                        }
                    })
                },
                |this, answer, _| this.trusted = answer.unwrap_or_default(),
            );
        }
    }

    pub(super) fn read(&mut self, cx: &mut Context<Self>) {
        let id = self.file.id.clone();
        cx.work(
            move |api| Access::read(&api, &id),
            |this, answer, cx| match answer {
                Ok(access) => this.take(access, cx),
                Err(CallError::Refused(refused)) if refused.code == "forbidden" => {
                    this.hidden = Some(refused.message.into());
                }
                Err(error) => {
                    this.failure = Some(cx.problem(&error));
                    this.access.take(Err(error));
                }
            },
        );
    }
    fn take(&mut self, access: Access, cx: &mut Context<Self>) {
        self.hidden = None;
        let mut without: HashSet<String> = access
            .people()
            .iter()
            .map(|grant| grant.subject.value())
            .collect();
        without.insert(format!("user:{}", access.owner));
        self.field.update(cx, |field, _| field.without = without);
        self.name(&access, cx);
        self.access.take(Ok(access));
        cx.notify();
    }
    /// Asks what those are called who have the file or are chosen.
    fn name(&mut self, access: &Access, cx: &mut Context<Self>) {
        let chosen = self.field.read(cx).chosen().iter();
        let nameless = chosen.filter(|one| one.is_person() && one.name == one.id);
        let nameless: Vec<_> = nameless.map(|one| one.id.clone()).collect();
        let unknown = self.names.unknown(access, &nameless);
        if unknown.is_empty() {
            return self.name_chosen(cx);
        }
        let me = Workspace::of(cx).me.user.id.clone();
        cx.work(
            move |api| Names::find(&api, &unknown, &me),
            |this, names, cx| {
                this.names.learn(names);
                this.name_chosen(cx);
            },
        );
    }
    /// The members of a label come without their names.
    fn name_chosen(&mut self, cx: &mut Context<Self>) {
        let (names, field) = (&self.names, self.field.clone());
        field.update(cx, |field, cx| {
            field.name(
                |one| {
                    let known = names.entry(&one.id)?;
                    let picture = known.picture.clone();
                    Some(Pick {
                        picture,
                        ..Pick::person(&one.id, &known.name, known.email.clone())
                    })
                },
                cx,
            );
        });
    }

    pub(super) fn can_share(&self) -> bool {
        self.file.capabilities.can_share && !offered(&self.file, self.policy.as_ref()).is_empty()
    }
    pub(super) fn role_name(&self, role: &str, cx: &Context<Self>) -> SharedString {
        match &self.policy {
            Some(policy) => (policy.label)(role, cx),
            None => cx.text(&format!("drive.role.{role}")),
        }
    }
    /// The roles that somebody can be given, with the one they have. `held` is the role of somebody who has the file:
    /// who manages nothing sees their own there, and can only leave.
    pub(super) fn offers(&self, role: &str, held: bool, cx: &Context<Self>) -> Vec<Offer> {
        let manages = self.file.capabilities.can_manage_access;
        let mut roles: Vec<&str> = offered(&self.file, self.policy.as_ref());
        roles.retain(|one| !held || manages || *one == role);
        if !roles.contains(&role) {
            roles.push(role);
        }
        let roles = roles.into_iter();
        roles
            .map(|role| Offer::new(role, self.role_name(role, cx)))
            .collect()
    }
    pub(super) fn organization(&self, cx: &Context<Self>) -> SharedString {
        Workspace::of(cx).me.workspace.as_ref().map_or_else(
            || cx.text("drive.share.yourOrganization"),
            |workspace| workspace.name.clone().into(),
        )
    }

    /// Shows another part. Who comes back to the people begins anew.
    pub fn turn(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.view = view;
        match view {
            View::People => {
                self.field.update(cx, |field, cx| field.clear(window, cx));
                self.guidance = None;
                self.role = self.first.into();
            }
            View::Settings => {
                (self.help, self.asks) = (false, None);
                let has = Workspace::of(cx).has("copilot");
                let has = has && Workspace::of(cx).me.workspace.is_some();
                if has {
                    cx.usable("copilot.run.start", |this, ready, _| {
                        this.asks = Some(ready)
                    });
                } else {
                    self.asks = Some(false);
                }
            }
            View::Adding => {}
        }
        cx.notify();
    }
    fn chosen(&mut self, cx: &mut Context<Self>) {
        self.guidance = None;
        if !self.field.read(cx).chosen().is_empty() {
            self.view = View::Adding;
        }
        if let Some(access) = self.access.ready().cloned() {
            self.name(&access, cx);
        }
        cx.notify();
    }
    /// A contact who is no member has to be invited first, if the organization takes guests from where they are.
    fn outsider(&mut self, who: &Pick, cx: &mut Context<Self>) {
        let email = who.email.clone().unwrap_or_default();
        let mut given = vec![("name", (&who.name).into()), ("email", (&email).into())];
        self.guidance = Some(match self.trusted.blocks(&email) {
            Some(domain) => {
                given.push(("domain", domain.into()));
                cx.text_with("drive.share.inviteAsGuestBlockedDomain", &given)
            }
            None => cx.text_with("drive.share.inviteAsGuestFirst", &given),
        });
        cx.notify();
    }

    /// Changes who has the file, and shows the list as it is after.
    fn act(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&Api) -> Answer<Access> + Send + 'static,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        (self.busy, self.failure) = (true, None);
        cx.notify();
        cx.work_in(
            window,
            move |api| change(&api),
            move |this, answer, window, cx| {
                this.busy = false;
                match answer {
                    Ok(access) => {
                        this.take(access, cx);
                        then(this, window, cx);
                    }
                    Err(error) => this.failure = Some(cx.problem(&error)),
                }
            },
        );
    }
    pub(super) fn grant(
        &mut self,
        subject: Subject,
        role: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = json!({ "id": self.file.id, "subject": subject.input(), "role": role });
        self.act(
            window,
            cx,
            move |api| Access::answer(api, AccessGrant::ID, input),
            |_, _, _| {},
        );
    }
    pub(super) fn revoke(&mut self, subject: Subject, window: &mut Window, cx: &mut Context<Self>) {
        // Who takes their own access away has nothing left to see here.
        let leaves = subject.kind == "user" && subject.id() == Workspace::of(cx).me.user.id;
        let input = json!({ "id": self.file.id, "subject": subject.input() });
        self.act(
            window,
            cx,
            move |api| Access::answer(api, AccessRevoke::ID, input),
            move |_, _, cx| {
                if leaves {
                    cx.emit(Leave);
                }
            },
        );
    }
    /// Adds them one by one. Who has it leaves the field: what fails leaves the others where they are.
    pub(super) fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(one) = self.field.read(cx).chosen().first().cloned() else {
            return;
        };
        let subject = Subject::new(&one.kind, &one.id);
        let mut input =
            json!({ "id": self.file.id, "subject": subject.input(), "role": self.role });
        if one.is_person() && self.notify && Workspace::of(cx).has("notifications") {
            input["notify"] = true.into();
        }
        self.act(
            window,
            cx,
            move |api| Access::answer(api, AccessGrant::ID, input),
            move |this, window, cx| {
                this.field
                    .update(cx, |field, cx| field.drop(&one.key(), cx));
                if this.field.read(cx).chosen().is_empty() {
                    this.turn(View::People, window, cx);
                } else {
                    this.add(window, cx);
                }
            },
        );
    }
    /// Opens or closes the file to everyone with the link.
    pub(super) fn open_to(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let general = self.access.ready().and_then(Access::general);
        let file = self.file.id.clone();
        let now = general.as_ref().map(|grant| grant.subject.value());
        if now.unwrap_or("restricted".into()) == value {
            return;
        }
        let role = general.as_ref().map(|grant| grant.role.clone());
        let role = role.unwrap_or("viewer".into());
        let subject = match value.split_once(':') {
            Some((kind, id)) => Some(Subject::new(kind, id)),
            None if value == "members" => Some(Subject {
                kind: value,
                id: None,
            }),
            None => None,
        };
        self.act(
            window,
            cx,
            move |api| {
                if let Some(general) = general.filter(|grant| grant.inherited.is_none()) {
                    let input = json!({ "id": file, "subject": general.subject.input() });
                    Access::answer(api, AccessRevoke::ID, input)?;
                }
                match subject {
                    Some(subject) => {
                        let input = json!({ "id": file, "subject": subject.input(), "role": role });
                        Access::answer(api, AccessGrant::ID, input)
                    }
                    None => Access::read(api, &file),
                }
            },
            |_, _, _| {},
        );
    }
    pub(super) fn change(
        &mut self,
        setting: crate::access::Setting,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if setting.value == value {
            return;
        }
        let input = json!({
            "id": self.file.id, "key": setting.key, "value": value,
            "expectedVersion": setting.version,
        });
        self.act(
            window,
            cx,
            move |api| Access::answer(api, AccessSettingsUpdate::ID, input),
            |_, _, _| {},
        );
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let link = ows_ui::share::link(&self.file.id, cx);
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        (self.copied, self.said) = (self.copied + 1, true);
        cx.notify();
        let turn = self.copied;
        cx.spawn(async move |this, cx| {
            let timer = cx.background_executor().timer(Duration::from_secs(3));
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if this.copied == turn {
                    this.said = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub(super) fn draw_foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        // The part for the public link has a button of its own that copies, and the two are not to be mixed up.
        let public = self.public.as_ref();
        let hidden = public.is_some_and(|public| public.read(cx).open);
        let copy = cx.text(if self.publication {
            "drive.share.send.copyTable"
        } else {
            "drive.copyLink"
        });
        let copy = (!hidden).then(|| {
            lined("copy-link", "link", copy)
                .on_click(cx.listener(|this, _, _, cx| this.copy(cx)))
                .named("copy-link")
        });
        let said = self.said.then(|| {
            div()
                .absolute()
                .starts_at(px(-4.))
                .bottom(px(40.))
                .py(px(8.))
                .px(px(12.))
                .rounded(px(6.))
                .bg(paint.inverse_surface)
                .text_color(paint.on_inverse_surface)
                .says(cx.text("drive.linkCopied"))
                .named("link-copied")
        });
        foot()
            .relative()
            .when(hidden, |foot| foot.justify_to_end())
            .children(copy)
            .child(
                filled("done", cx.text("drive.share.done"), false, cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave)))
                    .named("done"),
            )
            .children(said)
    }
}

impl Focusable for Share {
    fn focus_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
        self.field.focus_handle(cx)
    }
}
impl Render for Share {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let warns = self
            .publication
            .then(|| impact(cx.text("drive.share.send.manageBase"), true, cx).mt(px(2.)));
        let failure = self.failure.clone().map(|failure| refusal(failure, cx));
        let guidance = self.guidance.clone().map(|guidance| {
            let guidance = note(guidance, cx).relative();
            guidance.named("guidance")
        });
        let add = (self.view != View::Settings).then(|| {
            let role = (self.view == View::Adding).then(|| self.draw_new_role(cx));
            row()
                .relative()
                .items_start()
                .gap(px(8.))
                .child(stands(self.field.read(cx).across.clone(), cx))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(self.field.clone())
                        .named("add-people"),
                )
                .children(role)
        });
        let body: Vec<AnyElement> = match self.view {
            View::People => self.draw_people(cx),
            View::Adding => self.draw_adding(cx),
            View::Settings => self.draw_settings(cx),
        };
        column()
            .children(warns)
            .children(failure)
            .children(guidance)
            .children(add)
            .children(body)
    }
}
