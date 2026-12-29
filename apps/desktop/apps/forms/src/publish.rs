//! Publishing a form: who may fill it in, its address, and closing it again.

use crate::{
    Forms, engine, link_of, link_to, model,
    model::Definition,
    place,
    soft::{Strip, choice_of, field, panel, soft, strip},
};
use gpui::{
    App, AppContext, ClipboardItem, Context, Entity, FontWeight, IntoElement, Render, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt, button::ButtonVariants, input::InputState, menu::DropdownMenu,
};
use ows_api::{
    Capability,
    forms::{
        PolicyGet, PolicyGetInput,
        form_create::{Audience as Audience2, Department},
        form_list::Form,
    },
    organization::{DepartmentList, DepartmentListInput, RoleList, RoleListInput},
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Sides, Words, fields,
    parts::{
        self, Waits, Worded, button, column, failed, framed, menu_item, row, small_button, switch,
        symbol, tiny_icon_button, toast, toast_with, waiting,
    },
    pick::People,
    route::encode,
    share::{Shared, manage},
};
use serde_json::{Value, json};
use std::{rc::Rc, time::Duration};

/// So many questions can be answered beforehand here, as on the page.
const BEFOREHAND: usize = 6;
/// For so long a button says that it copied.
const COPIED: Duration = Duration::from_millis(1800);

/// Whom a form can be for, in the page's order, with their texts.
const KINDS: [(&str, &str); 6] = [
    ("organization", "forms.audience.organization"),
    ("users", "forms.audience.users"),
    ("groups", "forms.audience.groups"),
    ("org_roles", "forms.audience.orgRoles"),
    ("departments", "forms.audience.departments"),
    ("public", "forms.audience.public"),
];

/// Departments or roles: those there are, and those the form is for.
struct Units {
    offered: Loaded<Vec<(String, SharedString)>>,
    chosen: Vec<String>,
}
impl Default for Units {
    fn default() -> Self {
        Self {
            offered: Loaded::Waiting,
            chosen: vec![],
        }
    }
}
/// Which of the two, with the name and the texts of its field.
#[derive(Clone, Copy)]
struct Which {
    name: &'static str,
    label: &'static str,
    add: &'static str,
    icon: &'static str,
    of: fn(&mut Publish) -> &mut Units,
}
const ROLES: Which = Which {
    name: "pick-role",
    label: "forms.audience.orgRoles",
    add: "forms.publish.selectRole",
    icon: "admin_panel_settings",
    of: |publish| &mut publish.roles,
};
const DEPARTMENTS: Which = Which {
    name: "pick-department",
    label: "forms.publish.pickDepartments",
    add: "forms.publish.selectDepartment",
    icon: "corporate_fare",
    of: |publish| &mut publish.departments,
};

/// The form that is published, by whoever has it: the list, or the form while it is open.
pub(crate) struct Subject {
    pub id: String,
    pub published: bool,
    /// The address that is given to those who fill it in.
    pub link: String,
    /// The table of its answers, whose people are the ones who work on the form.
    pub base: Option<String>,
}
/// What the dialog did.
pub(crate) enum Came {
    Published(Definition),
    /// It takes answers again, or no more.
    Changed(Definition),
    Closed(Definition),
}
type Told = Rc<dyn Fn(Came, &mut Window, &mut App)>;

pub struct Publish {
    form: Subject,
    told: Told,
    read: Loaded<model::Read>,
    kind: String,
    people: Entity<People>,
    groups: Entity<People>,
    roles: Units,
    departments: Units,
    /// Whether the people of the departments under the chosen ones may fill it in too.
    those_under: bool,
    /// Whether the organization allows forms anyone on the internet may fill in, once that is known.
    public: Option<bool>,
    accepting: bool,
    /// Whether it was to be published for people, and none was chosen.
    nobody: bool,
    busy: bool,
    /// What was done, and what went wrong.
    message: Option<&'static str>,
    problem: Option<SharedString>,
    /// What a link answers beforehand, by the question, while that is unfolded.
    beforehand: Option<Vec<(SharedString, String, Entity<InputState>)>>,
    /// The link with those answers, once it was asked for.
    answered: Option<String>,
    /// Which of the two links was copied a moment ago.
    copied: Option<&'static str>,
}

impl Forms {
    pub(crate) fn publish(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        let forms = cx.entity();
        let subject = Subject {
            id: form.id.clone(),
            published: form.status == "published",
            link: link_of(form, cx),
            base: form.base_file_id.clone(),
        };
        let told = move |came, window: &mut Window, cx: &mut App| {
            forms.update(cx, |this, cx| {
                let (Came::Published(form) | Came::Closed(form) | Came::Changed(form)) = &came;
                // The line says so at once: what is asked of the form next goes by it.
                let known = this.forms.ready_mut().into_iter().flatten();
                if let Some(known) = known.into_iter().find(|known| known.id == form.id) {
                    known.status = form.status.word().to_owned();
                }
                match came {
                    Came::Published(form) => {
                        say_published(link_to(&form, cx), window, cx);
                    }
                    Came::Closed(_) => toast(cx.text("forms.publish.closedNotice"), window, cx),
                    Came::Changed(_) => {}
                }
                this.read(cx);
            });
        };
        ask(subject, Rc::new(told), window, cx);
    }
}

/// Says that a form can be filled in now, with its address to be copied.
pub(crate) fn say_published(link: String, window: &mut Window, cx: &mut App) {
    let copies = move |window: &mut Window, cx: &mut App| {
        cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
        toast(cx.text("forms.action.copied"), window, cx);
    };
    let (said, copy) = ("forms.publish.publishedNotice", "forms.publish.copyLink");
    toast_with(cx.text(said), cx.text(copy), copies, window, cx);
}

/// Asks who may fill the form in, and tells what was done.
pub(crate) fn ask(form: Subject, told: Told, window: &mut Window, cx: &mut App) {
    let published = form.published;
    let publish = cx.new(|cx| Publish::new(form, told, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let of = publish.read(cx);
        let (busy, ready) = (of.busy, of.read.ready().is_some());
        let (closes, publishes) = (publish.clone(), publish.clone());
        let paint = cx.paint();
        let close = published.then(|| {
            soft(button("close-form"), cx)
                .text_color(paint.error)
                .label(cx.text("forms.publish.closeForm"))
                .disabled(busy || !ready)
                .on_click(move |_, window, cx| {
                    closes.update(cx, |this, cx| this.close_form(window, cx));
                })
                .named("close-form")
        });
        let cancel = button("cancel")
            .ghost()
            .label(cx.text("forms.action.close"))
            .disabled(busy)
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("cancel");
        let publish_it = button("confirm")
            .primary()
            .label(cx.text("forms.publish.publishButton"))
            .waits(busy || !ready, cx)
            .on_click(move |_, window, cx| {
                publishes.update(cx, |this, cx| this.publish(window, cx));
            })
            .named("confirm");
        framed(dialog, cx.text("forms.publish.title"), 580.)
            .child(publish.clone())
            .footer(
                row()
                    .w_full()
                    .gap(px(8.))
                    .children(close)
                    .child(div().flex_1())
                    .child(cancel)
                    .child(publish_it),
            )
    });
}

impl Publish {
    fn new(form: Subject, told: Told, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let say_people = cx.text("forms.publish.pickUsersPlaceholder");
        let say_groups = cx.text("forms.publish.pickGroupsPlaceholder");
        let people = cx.new(|cx| People::new(say_people, window, cx));
        let groups = cx.new(|cx| People::new(say_groups, window, cx).finds(&["group"], &["group"]));
        for field in [&people, &groups] {
            cx.observe(field, |this, field, cx| {
                if this.nobody && !field.read(cx).chosen().is_empty() {
                    this.nobody = false;
                    cx.notify();
                }
            })
            .detach();
        }
        cx.read::<PolicyGet>("", PolicyGetInput {}, |this: &mut Self, answer, cx| {
            let policy = answer.ok();
            this.public = policy.map(|policy| policy.public_allowed["value"] == true);
            cx.notify();
        });
        let mut this = Self {
            form,
            told,
            read: Loaded::Waiting,
            kind: "organization".into(),
            people,
            groups,
            roles: Units::default(),
            departments: Units::default(),
            those_under: true,
            public: None,
            accepting: true,
            nobody: false,
            busy: false,
            message: None,
            problem: None,
            beforehand: None,
            answered: None,
            copied: None,
        };
        this.read(cx);
        this.read_units(cx);
        this
    }

    fn read_units(&mut self, cx: &mut Context<Self>) {
        self.roles.offered = Loaded::Waiting;
        self.departments.offered = Loaded::Waiting;
        cx.read::<RoleList>("", RoleListInput::default(), |this, answer, cx| {
            this.roles.offered.take(answer.map(|answer| {
                let roles = answer.roles.into_iter();
                roles.map(|one| (one.id, one.name.into())).collect()
            }));
            cx.notify();
        });
        let input = DepartmentListInput {
            include_archived: Some(false),
            ..Default::default()
        };
        cx.read::<DepartmentList>("", input, |this, answer, cx| {
            this.departments.offered.take(answer.map(|answer| {
                let all = answer.departments.into_iter().map(|one| {
                    // The path of a department begins with a slash, which says nothing to a reader.
                    let path = one.display_path.unwrap_or(one.name);
                    let name = path.trim_start_matches('/').to_owned();
                    (one.id, SharedString::from(name))
                });
                let mut all: Vec<_> = all.collect();
                all.sort_by(|one, other| one.1.cmp(&other.1));
                all
            }));
            cx.notify();
        });
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let id = self.form.id.clone();
        let input = json!({ "id": id });
        cx.read::<model::Get>(&id, input, |this, answer, cx| {
            this.read.take(answer);
            let read = this.read.ready().and_then(|read| read.form.as_ref());
            let known = read.map(|form| (form.publishing.clone(), link_to(form, cx)));
            if let Some((publishing, link)) = known {
                // The list does not know whom the form is for: it can keep the address of a time when it was public.
                this.form.link = link;
                this.accepting = publishing.accepting_responses;
                this.take(publishing.audience, cx);
            }
            cx.notify();
        });
    }

    fn take(&mut self, audience: model::Audience, cx: &mut Context<Self>) {
        let (people, groups) = (audience.user_ids, audience.group_ids);
        self.people.update(cx, |field, cx| {
            field.set_ids("person", people.unwrap_or_default(), cx);
        });
        self.groups.update(cx, |field, cx| {
            field.set_ids("group", groups.unwrap_or_default(), cx);
        });
        self.roles.chosen = audience.org_role_ids.unwrap_or_default();
        let departments = audience.departments.unwrap_or_default();
        // The page has one answer for all of them, the first one's.
        self.those_under = departments
            .first()
            .is_none_or(|department| department.include_descendants);
        let ids = departments.into_iter().map(|one| one.department_id);
        self.departments.chosen = ids.collect();
        self.kind = audience.kind;
    }

    fn audience(&self, cx: &gpui::App) -> Audience2 {
        let mut audience = Audience2 {
            kind: self.kind.clone(),
            ..Default::default()
        };
        match self.kind.as_str() {
            "users" => audience.user_ids = Some(self.people.read(cx).ids()),
            "groups" => audience.group_ids = Some(self.groups.read(cx).ids()),
            "org_roles" => audience.org_role_ids = Some(self.roles.chosen.clone()),
            "departments" => {
                let chosen = self.departments.chosen.iter().map(|id| Department {
                    department_id: id.clone(),
                    include_descendants: self.those_under,
                });
                audience.departments = Some(chosen.collect());
            }
            _ => {}
        }
        audience
    }

    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let audience = self.audience(cx);
        self.nobody = is_for_nobody(&audience);
        if self.nobody {
            return cx.notify();
        }
        let input = json!({ "id": self.form.id, "audience": audience });
        self.act::<model::Publish>(input, |answer| Came::Published(answer.form), window, cx);
    }

    /// Does it, tells what came of it, and closes the dialog. What went wrong is said where it was asked for.
    fn act<C: Capability<Input = Value>>(
        &mut self,
        input: Value,
        came: fn(C::Output) -> Came,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        (self.busy, self.message, self.problem) = (true, None, None);
        cx.call_in::<C>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    let told = this.told.clone();
                    window.close_dialog(cx);
                    window.defer(cx, move |window, cx| told(came(answer), window, cx));
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }

    fn accept(&mut self, accepting: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.accepting = accepting;
        (self.busy, self.message, self.problem) = (true, None, None);
        let input =
            json!({ "id": self.form.id, "publishing": { "acceptingResponses": accepting } });
        cx.call_in::<model::Update>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(form) => {
                    this.message = Some(match accepting {
                        true => "forms.responses.acceptingOn",
                        false => "forms.responses.acceptingOff",
                    });
                    let told = this.told.clone();
                    window.defer(cx, move |window, cx| told(Came::Changed(form), window, cx));
                }
                Err(error) => {
                    this.accepting = !accepting;
                    this.problem = Some(cx.problem(&error));
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = json!({ "id": self.form.id, "status": "closed", "lockRecords": true });
        self.act::<model::Unpublish>(input, |answer| Came::Closed(answer.form), window, cx);
    }

    /// Those chosen, each with a way to take it out again, and a menu of the others.
    fn draw_units(&self, units: &Units, which: Which, cx: &mut Context<Self>) -> gpui::Div {
        let paint = cx.paint();
        let body = column().gap(px(8.));
        let offered = match &units.offered {
            Loaded::Waiting => return body.child(waiting(cx)),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.read_units(cx);
                    cx.notify();
                });
                return body.child(failed(error, retry, cx));
            }
            Loaded::Ready(offered) => offered,
        };
        let chosen = units.chosen.iter().map(|id| {
            // One that was put away since is still among those the form is for: its id says that it is there.
            let known = offered.iter().find(|one| one.0 == *id);
            let name = known.map_or_else(|| id.clone().into(), |one| one.1.clone());
            let gone = id.clone();
            row()
                .gap(px(6.))
                .h(px(28.))
                .ps(px(10.))
                .pe(px(2.))
                .max_w_full()
                .rounded_full()
                .bg(paint.surface_container_high)
                .child(symbol(which.icon).flex_none().size(px(16.)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(name.clone())),
                )
                .child(
                    tiny_icon_button(
                        SharedString::from(format!("without {id}")),
                        "close",
                        cx.text("forms.publish.takeOut"),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        (which.of)(this).chosen.retain(|id| *id != gone);
                        cx.notify();
                    })),
                )
                .named(format!("chosen {name}"))
        });
        let chosen: Vec<_> = chosen.collect();
        let others = offered.iter().filter(|one| !units.chosen.contains(&one.0));
        let others: Vec<_> = others.cloned().collect();
        let this = cx.entity();
        let add = soft(small_button(which.name), cx)
            .icon(symbol("add").size(px(16.)))
            .worded(cx.text(which.add))
            .disabled(others.is_empty())
            .dropdown_menu(move |menu, _, _| {
                let menu = menu.max_h(px(320.)).scrollable(true);
                others.iter().fold(menu, |menu, (id, name)| {
                    let (this, id) = (this.clone(), id.clone());
                    let item = menu_item(format!("choose {name}"), which.icon, name.clone());
                    menu.item(item.on_click(move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            (which.of)(this).chosen.push(id.clone());
                            this.nobody = false;
                            cx.notify();
                        });
                    }))
                })
            });
        let add = div().relative().child(add).named(which.name);
        let all = row().flex_wrap().gap(px(8.)).children(chosen).child(add);
        body.child(field(cx.text(which.label), all, cx))
    }

    /// Whether it takes answers, and its address.
    fn draw_link(&self, cx: &mut Context<Self>) -> gpui::Div {
        let accepts = row()
            .justify_between()
            .py(px(6.))
            .child(
                div()
                    .font_weight(ows_ui::MEDIUM)
                    .says(cx.text("forms.responses.acceptingLabel")),
            )
            .child(place(
                "accepting",
                switch("accepting", cx)
                    .checked(self.accepting)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        this.accept(*on, window, cx);
                    })),
            ));
        let address = self.draw_address("copy", self.form.link.clone(), cx);
        column().gap(px(16.)).child(accepts).child(field(
            cx.text("forms.publish.linkLabel"),
            address,
            cx,
        ))
    }

    /// Who else may change the form: that is said of the file its answers go to.
    fn draw_others(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let base = self.form.base.clone()?;
        let share = soft(small_button("share-form"), cx)
            .bg(cx.paint().surface)
            .icon(symbol("person_add").size(px(16.)))
            .worded(cx.text("forms.action.shareCollaborators"))
            .disabled(self.busy)
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                let shared = Shared::new(&base, "base", "");
                window.defer(cx, move |window, cx| manage(shared, window, cx));
            })
            .named("share-form");
        let words = column()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .says(cx.text("forms.publish.manageCollaborators")),
            )
            .child(fields::hint(cx.text("forms.publish.collaboratorsHint"), cx));
        let line = row().gap(px(12.)).child(words).child(share);
        Some(panel(cx).child(line))
    }

    /// Unfolds the questions that a link may answer beforehand, or folds them again.
    fn unfold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.answered = None;
        if self.beforehand.take().is_some() {
            return;
        }
        let Some(form) = self.read.ready().and_then(|read| read.form.clone()) else {
            return;
        };
        let named = form.publishing.prefillable_question_ids.as_deref();
        let asked = engine::prefillable(&form.questions, named).take(BEFOREHAND);
        let asked = asked.map(|question| {
            let field = cx.new(|cx| InputState::new(window, cx));
            (question.title.clone().into(), question.id.clone(), field)
        });
        self.beforehand = Some(asked.collect());
    }
    /// Writes the link with what it answers.
    fn answer_beforehand(&mut self, cx: &mut Context<Self>) {
        let asked = self.beforehand.iter().flatten();
        let given = asked.map(|(_, id, state)| {
            let value = state.read(cx).value();
            (id.as_str(), value.trim().to_owned())
        });
        let given = given.filter(|(_, value)| !value.is_empty());
        let link = answered(&self.form.link, given);
        self.answered = Some(link.unwrap_or_else(|| self.form.link.clone()));
        cx.notify();
    }

    /// The link with what it answers beforehand.
    fn draw_beforehand(&self, cx: &mut Context<Self>) -> gpui::Div {
        let icon = match &self.beforehand {
            Some(_) => "keyboard_arrow_down",
            None => "chevron_right",
        };
        let hover = cx.paint().state_hover;
        let head = row()
            .id("beforehand")
            .role(gpui::Role::Button)
            .aria_label(cx.text("forms.publish.prefillHeading"))
            .tab_index(0)
            .cursor_pointer()
            .gap(px(4.))
            .text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .rounded(px(4.))
            .focus_visible(move |head| head.bg(hover))
            .child(symbol(icon).size(px(16.)))
            .says(cx.text("forms.publish.prefillHeading"))
            .on_click(cx.listener(|this, _, window, cx| this.unfold(window, cx)))
            .named("beforehand");
        let body = self.beforehand.as_ref().map(|asked| {
            let fields = asked.iter().map(|(title, id, state)| {
                let given = soft(parts::input(state, cx), cx).aria_label(title.clone());
                field(title.clone(), given, cx).named(format!("beforehand {id}"))
            });
            let fields: Vec<_> = fields.collect();
            let write = soft(small_button("write-link"), cx)
                .bg(cx.paint().surface)
                .icon(symbol("link").size(px(16.)))
                .worded(cx.text("forms.publish.generatePrefill"))
                .on_click(cx.listener(|this, _, _, cx| this.answer_beforehand(cx)))
                .named("write-link");
            let link = self.answered.clone();
            column()
                .gap(px(10.))
                .children(fields)
                .child(row().child(write))
                .children(link.map(|link| self.draw_address("copy-beforehand", link, cx)))
        });
        panel(cx).child(head).children(body)
    }

    /// An address on one line, with the button that copies it.
    fn draw_address(&self, name: &'static str, link: String, cx: &mut Context<Self>) -> gpui::Div {
        let paint = cx.paint();
        let (icon, label) = match self.copied == Some(name) {
            true => ("check", "forms.action.copied"),
            false => ("content_copy", "forms.action.copy"),
        };
        let shown = div()
            .flex_1()
            .min_w_0()
            .h(px(36.))
            .px(px(12.))
            .along()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .child(div().min_w_0().child(ows_ui::cut::cut(link.clone())));
        let copy = soft(button(name), cx)
            .bg(paint.surface)
            .icon(symbol(icon).size(px(16.)))
            .worded(cx.text(label))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                this.copied = Some(name);
                cx.notify();
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COPIED).await;
                    let _ = this.update(cx, |this, cx| {
                        if this.copied == Some(name) {
                            this.copied = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }))
            .named(name);
        row().gap(px(8.)).child(shown).child(copy)
    }
}

/// The link that answers questions beforehand, as the page writes it. None while there is nothing to answer.
fn answered<'a>(link: &str, given: impl Iterator<Item = (&'a str, String)>) -> Option<String> {
    let given =
        given.map(|(id, value)| format!("{}={}", encode(&format!("q.{id}")), encode(&value)));
    let given: Vec<_> = given.collect();
    (!given.is_empty()).then(|| format!("{link}?{}", given.join("&")))
}

/// Whether nobody can fill the form in without being signed in, by what it asks and how it takes answers.
pub fn needs_sign_in(form: &Definition) -> bool {
    let how = &form.publishing;
    how.limit_one_response
        || how.allow_edit_after_submit
        || how.anonymous_internal
        || how.collect_identity == model::Identity::Verified
        || form.questions.iter().any(|question| {
            matches!(
                question.sort,
                model::Sort::FileUpload | model::Sort::Person | model::Sort::Department
            )
        })
}

/// Whether somebody is still to be chosen: it was to be for some, and none of them is named.
fn is_for_nobody(audience: &Audience2) -> bool {
    let none = |ids: &Option<Vec<String>>| ids.as_ref().is_some_and(Vec::is_empty);
    let no_department = audience.departments.as_ref().is_some_and(Vec::is_empty);
    none(&audience.user_ids)
        || none(&audience.group_ids)
        || none(&audience.org_role_ids)
        || no_department
}

impl Render for Publish {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = column().gap(px(16.)).named("publish");
        match &self.read {
            Loaded::Waiting => return body.child(waiting(cx)),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.read = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                return body.child(failed(error, retry, cx));
            }
            Loaded::Ready(_) => {}
        }
        let kinds = KINDS.map(|(kind, text)| (kind.to_owned(), cx.text(text)));
        let (this, public) = (cx.entity(), self.public);
        let kind = choice_of(
            "audience",
            &self.kind,
            kinds.into(),
            move |kind| kind != "public" || public != Some(false),
            cx,
            move |kind, _, cx| {
                this.update(cx, |this, cx| {
                    this.kind = kind;
                    this.nobody = false;
                    cx.notify();
                });
            },
        );
        let whom = match self.kind.as_str() {
            "users" => {
                let people = place("people", self.people.clone());
                Some(field(cx.text("forms.publish.pickUsers"), people, cx))
            }
            "groups" => {
                let groups = place("groups", self.groups.clone());
                Some(field(cx.text("forms.publish.pickGroups"), groups, cx))
            }
            "org_roles" => Some(self.draw_units(&self.roles, ROLES, cx)),
            "departments" => {
                let under = switch("those-under", cx)
                    .checked(self.those_under)
                    .label(cx.text("forms.publish.includeDescendants"))
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.those_under = *on;
                        cx.notify();
                    }));
                let units = self.draw_units(&self.departments, DEPARTMENTS, cx);
                Some(units.child(row().child(place("those-under", under))))
            }
            _ => None,
        };
        let refused = (self.public == Some(false)).then(|| {
            let words = cx.text("forms.publish.publicPolicyDisabledHint");
            strip(Strip::Quiet, Some("info"), words, cx)
        });
        let form = self.read.ready().and_then(|read| read.form.as_ref());
        let asks_who = self.kind == "public" && form.is_some_and(needs_sign_in);
        let says = |text: Option<SharedString>, kind, icon, name: &'static str, cx: &App| {
            text.map(|text| strip(kind, icon, text, cx).relative().named(name))
        };
        let asks_who = asks_who.then(|| cx.text("forms.publish.signInRequiredWarning"));
        let asks_who = says(asks_who, Strip::Bad, Some("lock"), "needs-sign-in", cx);
        let nobody = self.nobody.then(|| cx.text("forms.chooseSomeone"));
        let nobody = says(nobody, Strip::Bad, None, "nobody", cx);
        let said = self.message.map(|text| cx.text(text));
        let said = says(said, Strip::Good, None, "said", cx);
        let problem = says(self.problem.clone(), Strip::Bad, None, "problem", cx);
        body.child(field(cx.text("forms.publish.audienceLabel"), kind, cx))
            .children(refused)
            .children(whom)
            .children(nobody)
            .children(asks_who)
            .children(self.form.published.then(|| self.draw_link(cx)))
            .children(self.draw_others(cx))
            .child(self.draw_beforehand(cx))
            .children(said)
            .children(problem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_carries_its_answers() {
        let link = "https://work.example.com/#/forms/one/respond";
        assert_eq!(answered(link, [].into_iter()), None);
        let given = [
            ("name", "Ada & Grace".to_owned()),
            ("day", "2027-01-02".to_owned()),
        ];
        let whole = answered(link, given.into_iter()).unwrap();
        assert_eq!(
            whole,
            format!("{link}?q.name=Ada%20%26%20Grace&q.day=2027-01-02")
        );
        let route = ows_ui::Route::parse(&whole, "https://work.example.com").unwrap();
        assert_eq!(route.get("q.name"), Some("Ada & Grace"));
    }

    #[test]
    fn a_form_for_some_names_at_least_one_of_them() {
        let of = |kind: &str| Audience2 {
            kind: kind.into(),
            ..Default::default()
        };
        assert!(!is_for_nobody(&of("organization")) && !is_for_nobody(&of("public")));
        let mut departments = of("departments");
        departments.departments = Some(vec![]);
        assert!(is_for_nobody(&departments));
        departments.departments = Some(vec![Department::default()]);
        assert!(!is_for_nobody(&departments));
        let mut roles = of("org_roles");
        roles.org_role_ids = Some(vec![]);
        assert!(is_for_nobody(&roles));
        roles.org_role_ids = Some(vec!["r1".into()]);
        assert!(!is_for_nobody(&roles));
    }
}
