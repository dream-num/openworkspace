//! Publishing a form: who may fill it in, its address, and closing it again.

use crate::{Forms, engine, link_of, link_to, model, model::Definition, place};
use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Window, div, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    menu::DropdownMenu,
    radio::Radio,
    scroll::ScrollableElement,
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
    Calls, Loaded, Named, Paints, Words, fields,
    parts::{
        self, Ask, Worded, banner, column, failed, field, menu_item, row, small_button, switch,
        symbol, tiny_icon_button, toast, toast_problem, waiting,
    },
    pick::People,
    route::encode,
};
use serde_json::{Value, json};
use std::rc::Rc;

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
    label: "forms.audience.departments",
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
    /// Whether the organization allows forms anyone on the internet may fill in.
    public: bool,
    accepting: bool,
    /// Whether it was to be published for people, and none was chosen.
    nobody: bool,
    /// What a link answers beforehand, by the question, while that is unfolded.
    beforehand: Option<Vec<(SharedString, String, Entity<InputState>)>>,
    _typing: Vec<Subscription>,
}

impl Forms {
    pub(crate) fn publish(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        let forms = cx.entity();
        let subject = Subject {
            id: form.id.clone(),
            published: form.status == "published",
            link: link_of(form, cx),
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
                        let link = ClipboardItem::new_string(link_to(&form, cx));
                        cx.write_to_clipboard(link);
                        toast(cx.text("forms.published"), window, cx);
                    }
                    Came::Closed(_) => toast(cx.text("forms.closed"), window, cx),
                    Came::Changed(_) => {}
                }
                this.read(cx);
            });
        };
        ask(subject, Rc::new(told), window, cx);
    }
}

/// Asks who may fill the form in, and tells what was done.
pub(crate) fn ask(form: Subject, told: Told, window: &mut Window, cx: &mut App) {
    let published = form.published;
    let dialog = cx.new(|cx| Publish::new(form, told, window, cx));
    let shown = dialog.clone();
    let action = if published {
        "forms.save"
    } else {
        "forms.publish"
    };
    Ask::new(cx.text("forms.publishAndShare"), cx.text(action))
        .icon(if published { "check" } else { "send" })
        .width(520.)
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| dialog.update(cx, |dialog, cx| dialog.publish(window, cx)),
            window,
            cx,
        );
}

impl Publish {
    fn new(form: Subject, told: Told, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (say_people, say_groups) = (cx.text("forms.findPeople"), cx.text("forms.findGroups"));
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
            this.public = answer.is_ok_and(|policy| policy.public_allowed["value"] == true);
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
            public: false,
            accepting: true,
            nobody: false,
            beforehand: None,
            _typing: vec![],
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
        let input = json!({ "id": self.form.id });
        cx.read::<model::Get>("", input, |this, answer, cx| {
            this.read.take(answer);
            let read = this.read.ready().and_then(|read| read.form.as_ref());
            if let Some(publishing) = read.map(|form| form.publishing.clone()) {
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

    /// Answers whether the dialog may close: it stays when nobody was chosen, or while the form is read.
    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.read.ready().is_none() {
            return false;
        }
        let audience = self.audience(cx);
        self.nobody = is_for_nobody(&audience);
        if self.nobody {
            cx.notify();
            return false;
        }
        let input = json!({ "id": self.form.id, "audience": audience });
        self.act::<model::Publish>(input, |answer| Came::Published(answer.form), window, cx);
        true
    }

    /// Does it and tells what came of it. The dialog closes meanwhile, and is kept until the answer is there.
    fn act<C: Capability<Input = Value>>(
        &mut self,
        input: Value,
        came: fn(C::Output) -> Came,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kept = cx.entity();
        cx.call_in::<C>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(answer) => {
                    let told = this.told.clone();
                    window.defer(cx, move |window, cx| told(came(answer), window, cx));
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            drop(kept);
        });
    }

    fn accept(&mut self, accepting: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.accepting = accepting;
        let input =
            json!({ "id": self.form.id, "publishing": { "acceptingResponses": accepting } });
        cx.call_in::<model::Update>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(form) => {
                    let told = this.told.clone();
                    window.defer(cx, move |window, cx| told(Came::Changed(form), window, cx));
                }
                Err(error) => {
                    this.accepting = !accepting;
                    toast_problem(&error, window, cx);
                }
            }
            cx.notify();
        });
    }

    fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = json!({ "id": self.form.id, "status": "closed", "lockRecords": true });
        self.act::<model::Unpublish>(input, |answer| Came::Closed(answer.form), window, cx);
        window.close_dialog(cx);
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
                .pl(px(10.))
                .pr(px(2.))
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
        let add = small_button(which.name)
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

    fn draw_link(&self, cx: &mut Context<Self>) -> AnyElement {
        let accepts = row()
            .justify_between()
            .child(cx.text("forms.accepting"))
            .child(place(
                "accepting",
                switch("accepting", cx)
                    .checked(self.accepting)
                    .on_click(cx.listener(|this, on: &bool, window, cx| {
                        this.accept(*on, window, cx);
                    })),
            ));
        let paint = cx.paint();
        let address = draw_address("copy", self.form.link.clone(), cx);
        let close = small_button("close-form")
            .text_color(cx.paint().error)
            .icon(symbol("lock").size(px(16.)))
            .worded(cx.text("forms.close"))
            .on_click(cx.listener(|this, _, window, cx| this.close_form(window, cx)))
            .named("close-form");
        column()
            .gap(px(16.))
            .pt(px(16.))
            .border_t_1()
            .border_color(paint.divider_soft)
            .child(field(cx.text("forms.link"), address, cx))
            .child(self.draw_beforehand(cx))
            .child(accepts)
            .child(row().child(close))
            .into_any_element()
    }

    /// Unfolds the questions that a link may answer beforehand, or folds them again.
    fn unfold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self._typing.clear();
        if self.beforehand.take().is_some() {
            return;
        }
        let Some(form) = self.read.ready().and_then(|read| read.form.clone()) else {
            return;
        };
        let named = form.publishing.prefillable_question_ids.as_deref();
        let asked = engine::prefillable(&form.questions, named).map(|question| {
            let field = cx.new(|cx| InputState::new(window, cx));
            let typed = cx.subscribe(&field, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            self._typing.push(typed);
            (question.title.clone().into(), question.id.clone(), field)
        });
        self.beforehand = Some(asked.collect());
    }

    /// The link with what it answers beforehand.
    fn draw_beforehand(&self, cx: &mut Context<Self>) -> gpui::Div {
        let is_open = self.beforehand.is_some();
        let icon = if is_open {
            "keyboard_arrow_down"
        } else {
            "chevron_right"
        };
        let head = small_button("beforehand")
            .ghost()
            .icon(symbol(icon).size(px(16.)))
            .worded(cx.text("forms.publish.prefillHeading"))
            .on_click(cx.listener(|this, _, window, cx| this.unfold(window, cx)))
            .named("beforehand");
        let body = self.beforehand.as_ref().map(|asked| {
            let fields = asked.iter().map(|(title, id, state)| {
                let given = parts::input(state, cx).aria_label(title.clone());
                field(title.clone(), given, cx).named(format!("beforehand {id}"))
            });
            let fields = column().gap(px(10.)).children(fields.collect::<Vec<_>>());
            let given = asked.iter().map(|(_, id, state)| {
                let value = state.read(cx).value();
                (id.as_str(), value.trim().to_owned())
            });
            let given = given.filter(|(_, value)| !value.is_empty());
            let link = answered(&self.form.link, given);
            // The link stands over the fields: what it takes in is seen at once, and nothing moves under the pointer.
            let link = link.unwrap_or_else(|| self.form.link.clone());
            column()
                .gap(px(12.))
                .child(draw_address("copy-beforehand", link, cx))
                .child(div().max_h(px(220.)).overflow_y_scrollbar().child(fields))
        });
        column()
            .gap(px(8.))
            .child(row().ml(px(-8.)).child(head))
            .children(body)
    }
}

/// An address on one line, with the button that copies it.
fn draw_address(name: &'static str, link: String, cx: &App) -> gpui::Div {
    let copied = link.clone();
    row()
        .h(px(36.))
        .pl(px(12.))
        .pr(px(4.))
        .gap(px(8.))
        .rounded(px(6.))
        .bg(cx.paint().surface_container)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(ows_ui::cut::cut(link)),
        )
        .child(
            small_button(name)
                .ghost()
                .icon(symbol("content_copy").size(px(16.)))
                .worded(cx.text("forms.copyLink"))
                .on_click(move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    toast(cx.text("forms.linkCopied"), window, cx);
                })
                .named(name),
        )
}

/// The link that answers questions beforehand, as the page writes it. None while there is nothing to answer.
fn answered<'a>(link: &str, given: impl Iterator<Item = (&'a str, String)>) -> Option<String> {
    let given =
        given.map(|(id, value)| format!("{}={}", encode(&format!("q.{id}")), encode(&value)));
    let given: Vec<_> = given.collect();
    (!given.is_empty()).then(|| format!("{link}?{}", given.join("&")))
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
        let choices = column().gap(px(8.)).children(KINDS.map(|(kind, text)| {
            Radio::new(kind)
                .label(cx.text(text))
                .checked(self.kind == kind)
                .disabled(kind == "public" && !self.public && self.kind != "public")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.kind = kind.into();
                    this.nobody = false;
                    cx.notify();
                }))
                .named(format!("audience {kind}"))
        }));
        let whom = match self.kind.as_str() {
            "users" => Some(place("people", self.people.clone())),
            "groups" => Some(place("groups", self.groups.clone())),
            "org_roles" => Some(self.draw_units(&self.roles, ROLES, cx)),
            "departments" => {
                let this = cx.entity();
                let under = fields::tick(
                    "those-under",
                    cx.text("forms.publish.includeDescendants"),
                    self.those_under,
                    false,
                    move |on, _, cx| {
                        this.update(cx, |this, cx| {
                            this.those_under = on;
                            cx.notify();
                        });
                    },
                );
                Some(
                    self.draw_units(&self.departments, DEPARTMENTS, cx)
                        .child(under),
                )
            }
            _ => None,
        };
        let refused = (!self.public).then(|| {
            row()
                .items_start()
                .gap(px(8.))
                .mt(px(-6.))
                .text_color(cx.paint().on_surface_variant)
                .child(symbol("info").flex_none().size(px(16.)))
                .child(fields::hint(cx.text("forms.noPublic"), cx).min_w_0())
        });
        body.child(field(
            cx.text("forms.whoFills"),
            choices.pt(px(4.)).children(refused),
            cx,
        ))
        .children(whom)
        .children(
            self.nobody
                .then(|| banner("error", cx.text("forms.chooseSomeone"), cx).named("nobody")),
        )
        .children(self.form.published.then(|| self.draw_link(cx)))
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
