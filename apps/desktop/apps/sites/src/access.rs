//! Who sees and changes a site: its draft, which is a file and is shared as one, and the published site, which has
//! viewers and publishers of its own.

use crate::{detail::Detail, place};
use gpui::{
    Anchor, AnyElement, App, AppContext, Context, Div, Entity, Focusable, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, menu::DropdownMenu};
use ows_api::{
    contacts::{AddressbookResolve, AddressbookResolveInput},
    sites::{ProjectUpdate, ProjectUpdateInput, project_get::Project},
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Route, Sides, Words, Workspace,
    checkbox::Checkbox,
    parts::{
        Worded, button, column, failed, framed, icon_button, menu_choice, quiet, row, small_button,
        symbol, toast_problem, waiting_rows,
    },
    pick::{People, Someone},
    who::{self, Card},
    workspace::open_in_browser,
};
use serde_json::{Value, json};
use std::collections::HashMap;

/// The size of a face before a name.
const FACE: f32 = 32.;

/// The people and groups that are kept by id only.
#[derive(Clone, Default)]
pub struct Names(HashMap<String, Someone>);

impl Names {
    /// Reads them from the address book into where `of` says the view keeps them.
    pub fn read<V: 'static>(
        ids: Vec<String>,
        cx: &mut Context<V>,
        of: impl FnOnce(&mut V) -> &mut Names + 'static,
    ) {
        if ids.is_empty() {
            return;
        }
        let input = AddressbookResolveInput {
            ids: Some(ids),
            ..Default::default()
        };
        cx.call::<AddressbookResolve>(input, |view, answer, cx| {
            let entries = answer.map(|answer| answer.entries).unwrap_or_default();
            let names = of(view);
            for entry in entries {
                let one = Someone {
                    kind: entry.kind,
                    id: entry.id.clone(),
                    name: entry.name,
                    email: entry.email,
                    picture: entry.picture,
                    ..Default::default()
                };
                names.0.insert(entry.id, one);
            }
            cx.notify();
        });
    }
}

/// The face and the name of a subject: a person, a group, or everyone in the organization.
pub fn name_of(
    kind: &str,
    id: Option<&str>,
    names: &Names,
    cx: &App,
) -> (AnyElement, SharedString) {
    let sign = |icon: &str| {
        let sign = row().flex_none().justify_center().size(px(FACE));
        sign.child(symbol(icon).size(px(18.))).into_any_element()
    };
    if kind == "members" {
        return (sign("corporate_fare"), organization(cx));
    }
    match id.and_then(|id| names.0.get(id)) {
        Some(one) if one.kind == "person" => {
            let card = Card::person(&one.id, &one.name).picture(one.picture.clone());
            let card = card.email(one.email.clone());
            let face = card.face(FACE, cx);
            let place = SharedString::from(format!("face {}", one.id));
            let known = who::known(place, card, face).into_any_element();
            (known, one.name.clone().into())
        }
        Some(one) => (one.face(FACE, cx), one.name.clone().into()),
        None if kind == "group" => (sign("group"), "\u{2026}".into()),
        None => (sign("person"), "\u{2026}".into()),
    }
}
fn organization(cx: &App) -> SharedString {
    let organization = &Workspace::of(cx).me.workspace;
    match organization {
        Some(organization) => organization.name.clone().into(),
        None => cx.text("sites.organization"),
    }
}

/// What is shared: the draft or the published site.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Draft,
    Published,
}
impl Part {
    fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
        }
    }
    /// The roles somebody can be given, the first of them to begin with.
    fn roles(self) -> &'static [&'static str] {
        match self {
            Self::Draft => &["editor", "manager"],
            Self::Published => &["viewer", "editor"],
        }
    }
    fn capability(self, act: &str) -> String {
        match self {
            Self::Draft => format!("drive.access.{act}"),
            Self::Published => format!("sites.access.{act}"),
        }
    }
    fn of(self, site: &str) -> Value {
        match self {
            Self::Draft => json!({ "id": site }),
            Self::Published => json!({ "site": site }),
        }
    }
}

/// Who has a role. Drive and Sites answer it alike.
#[derive(Clone, Default)]
struct List {
    owner: String,
    /// Kind, id and role of each, without what a folder above gives.
    grants: Vec<(String, Option<String>, String)>,
}
impl List {
    fn of(answer: &Value) -> Self {
        let grants = answer["grants"].as_array().into_iter().flatten();
        let text = |value: &Value| value.as_str().map(str::to_owned);
        Self {
            owner: text(&answer["owner"]).unwrap_or_default(),
            grants: grants
                .filter(|grant| grant["inherited"].is_null())
                .filter_map(|grant| {
                    let subject = &grant["subject"];
                    let kind = text(&subject["kind"])?;
                    Some((kind, text(&subject["id"]), text(&grant["role"])?))
                })
                .collect(),
        }
    }
    /// Whether the whole organization is in it.
    fn is_open(&self) -> bool {
        self.grants.iter().any(|(kind, ..)| kind == "members")
    }
}

/// Whether the whole organization sees the published site, or nothing where that is not for the caller to know.
pub(crate) fn is_open(api: &Api, site: &str) -> Option<bool> {
    let part = Part::Published;
    let access = api.call_value(&part.capability("get"), &part.of(site));
    access.ok().map(|access| List::of(&access).is_open())
}

/// What the dialog shows: the people of the draft with what everybody may, those of the published site, or what else
/// there is to set.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    People,
    Published,
    Settings,
}

struct Access {
    detail: Entity<Detail>,
    shown: Shown,
    /// What those who are being added to the published site may do there.
    role: &'static str,
    project: Project,
    lists: Loaded<(List, List)>,
    names: Names,
    editors: Entity<People>,
    viewers: Entity<People>,
    busy: bool,
}

pub fn open(detail: Entity<Detail>, project: Project, window: &mut Window, cx: &mut App) {
    let name: SharedString = project.name.clone().into();
    let view = cx.new(|cx| Access::new(detail, project, window, cx));
    window.open_dialog(cx, move |dialog, window, cx| {
        let shown = view.read(cx).shown;
        let to = |shown: Shown| {
            let view = view.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.shown = shown;
                    cx.notify();
                });
            }
        };
        let title = match shown {
            Shown::People => cx.text_with("sites.shareNamed", &[("name", name.as_ref().into())]),
            Shown::Published => cx.text("sites.part.published"),
            Shown::Settings => cx.text("sites.share.settingsTitle"),
        };
        let back = (shown != Shown::People).then(|| {
            let back = icon_button("back", "arrow_back", cx.text("sites.share.back"));
            place("back-to-people", back.on_click(to(Shown::People)))
        });
        let settings = (shown == Shown::People).then(|| {
            let label = cx.text("sites.share.settings");
            let settings = icon_button("share-settings", "settings", label);
            place("share-settings", settings.on_click(to(Shown::Settings)))
        });
        let head = row()
            .w_full()
            .gap(px(8.))
            .children(back)
            .child(div().flex_1().min_w_0().says(title))
            .children(settings);
        let done = button("done").primary().label(cx.text("sites.share.done"));
        let done = match shown {
            Shown::People => {
                Some(done.on_click(|_, window: &mut Window, cx| window.close_dialog(cx)))
            }
            Shown::Published => Some(done.on_click(to(Shown::People))),
            Shown::Settings => None,
        };
        // As high as the window lets it, and scrolling inside.
        let most = ows_ui::frame::inner(window).size.height - px(240.);
        framed(dialog, head, 560.)
            .child(
                div()
                    .id("access")
                    .max_h(most)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
            .when_some(done, |dialog, done| {
                dialog.footer(row().w_full().justify_to_end().child(place("done", done)))
            })
    });
}

impl Access {
    fn new(
        detail: Entity<Detail>,
        project: Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The frame around the names and the words is drawn here, as high as the page's.
        let both = |field: People| {
            field
                .inline()
                .finds(&["person", "group"], &["directory", "group"])
        };
        let (say_editors, say_viewers) = (cx.text("sites.addEditors"), cx.text("sites.addViewers"));
        let editors = cx.new(|cx| both(People::new(say_editors, window, cx)));
        let viewers = cx.new(|cx| both(People::new(say_viewers, window, cx)));
        cx.observe(&editors, |_, _, cx| cx.notify()).detach();
        cx.observe(&viewers, |_, _, cx| cx.notify()).detach();
        let mut this = Self {
            detail,
            shown: Shown::People,
            role: Part::Published.roles()[0],
            project,
            lists: Loaded::Waiting,
            names: Names::default(),
            editors,
            viewers,
            busy: false,
        };
        this.read(cx);
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let site = self.project.id.clone();
        cx.work(
            move |api| -> Answer<(List, List)> {
                let list = |part: Part| {
                    let answer = api.call_value(&part.capability("get"), &part.of(&site));
                    answer.map(|answer| List::of(&answer))
                };
                Ok((list(Part::Draft)?, list(Part::Published)?))
            },
            |this: &mut Self, answer, cx| {
                this.lists.take(answer);
                let ids: Vec<_> = this
                    .lists
                    .ready()
                    .into_iter()
                    .flat_map(|(draft, published)| [draft, published])
                    .flat_map(|list| {
                        let named = list.grants.iter().filter_map(|(_, id, _)| id.clone());
                        named.chain([list.owner.clone()])
                    })
                    .collect();
                Names::read(ids, cx, |this| &mut this.names);
            },
        );
    }

    /// Does one change or several in a row, and shows who has access then.
    fn act(
        &mut self,
        act: impl FnOnce(&Api) -> Answer<()> + Send + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.notify();
        let handle = window.window_handle();
        cx.work(
            move |api| act(&api),
            move |this: &mut Self, answer, cx| {
                this.busy = false;
                this.read(cx);
                this.detail.update(cx, |detail, cx| detail.read(cx));
                if let Err(error) = answer {
                    cx.defer(move |cx| {
                        let _ =
                            handle.update(cx, |_, window, cx| toast_problem(&error, window, cx));
                    });
                }
            },
        );
    }

    fn grant(
        &mut self,
        part: Part,
        subjects: Vec<Value>,
        role: &'static str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let site = self.project.id.clone();
        let act = move |api: &Api| {
            for subject in subjects {
                let mut input = part.of(&site);
                input["subject"] = subject;
                input["role"] = role.into();
                api.call_value(&part.capability("grant"), &input)?;
            }
            Ok(())
        };
        self.act(act, window, cx);
    }

    fn revoke(&mut self, part: Part, subject: Value, window: &Window, cx: &mut Context<Self>) {
        let site = self.project.id.clone();
        let act = move |api: &Api| {
            let mut input = part.of(&site);
            input["subject"] = subject;
            api.call_value(&part.capability("revoke"), &input)
                .map(|_| ())
        };
        self.act(act, window, cx);
    }

    /// Who opens the published site without being named: nobody, the organization, or everyone on the web.
    fn open_to(&mut self, whom: &'static str, window: &Window, cx: &mut Context<Self>) {
        let site = self.project.id.clone();
        let was_public = self.project.public_access == Some(true);
        let was_open = self
            .lists
            .ready()
            .is_some_and(|(_, published)| published.is_open());
        self.project.public_access = Some(whom == "public");
        let act = move |api: &Api| {
            let public = |on: bool| {
                api.call::<ProjectUpdate>(&ProjectUpdateInput {
                    site: site.clone(),
                    public_access: Some(on),
                    ..Default::default()
                })
                .map(|_| ())
            };
            let members =
                json!({ "site": site, "subject": { "kind": "members" }, "role": "viewer" });
            if whom == "public" {
                return public(true);
            }
            if was_public {
                public(false)?;
            }
            if whom == "members" {
                api.call_value(&Part::Published.capability("grant"), &members)?;
            } else if was_open {
                let input = json!({ "site": site, "subject": { "kind": "members" } });
                api.call_value(&Part::Published.capability("revoke"), &input)?;
            }
            Ok(())
        };
        self.act(act, window, cx);
    }

    fn let_editors_publish(&mut self, window: &Window, cx: &mut Context<Self>) {
        let on = !self.project.editors_publish;
        self.project.editors_publish = on;
        let input = ProjectUpdateInput {
            site: self.project.id.clone(),
            editors_publish: Some(on),
            ..Default::default()
        };
        let act = move |api: &Api| api.call::<ProjectUpdate>(&input).map(|_| ());
        self.act(act, window, cx);
    }

    fn may_change(&self, part: Part) -> bool {
        let access = &self.project.access;
        !self.busy
            && match part {
                Part::Draft => access.can_manage,
                Part::Published => access.can_share,
            }
    }

    /// The field in which people are added, and once some are chosen what they may do.
    fn draw_adding(&self, part: Part, window: &Window, cx: &mut Context<Self>) -> Div {
        let field = match part {
            Part::Draft => &self.editors,
            Part::Published => &self.viewers,
        };
        let adding = column().gap(px(12.));
        if !self.may_change(part) {
            return adding;
        }
        let paint = cx.paint();
        let writes = field.focus_handle(cx).contains_focused(window, cx);
        // The words have a space of their own before them, and the names have none.
        let left = match field.read(cx).chosen().is_empty() {
            true => 2.,
            false => 11.,
        };
        let frame = row()
            .min_h(px(56.))
            .rounded(px(4.))
            .pe(px(11.))
            .py(px(6.))
            .border_color(paint.line())
            .border_1()
            .ps(px(left))
            .when(writes, |frame| {
                let frame = frame.border_2().border_color(paint.primary);
                frame.ps(px(left - 1.)).pe(px(10.)).py(px(5.))
            })
            .child(field.clone());
        let adding = adding.child(place(format!("add-{}", part.name()), frame));
        if field.read(cx).chosen().is_empty() {
            return adding;
        }
        let role = match part {
            Part::Draft => part.roles()[0],
            Part::Published => self.role,
        };
        let as_what = cx.text(&format!("sites.role.{role}"));
        let as_what = match part {
            Part::Draft => quiet(as_what, cx).into_any_element(),
            Part::Published => {
                let this = cx.entity();
                let choice = small_button("new-role")
                    .ghost()
                    .worded(as_what)
                    .dropdown_caret(true)
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                        part.roles().iter().fold(menu, |menu, one| {
                            let (this, name) = (this.clone(), format!("as {one}"));
                            let label = cx.text(&format!("sites.role.{one}"));
                            let item = menu_choice(name, label, *one == role);
                            menu.item(item.on_click(move |_, _, cx| {
                                this.update(cx, |this, cx| {
                                    this.role = one;
                                    cx.notify();
                                });
                            }))
                        })
                    });
                place("new-role", choice).into_any_element()
            }
        };
        let (add, drop) = (field.clone(), field.clone());
        let cancel = button("drop")
            .ghost()
            .text_color(paint.primary)
            .label(cx.text("sites.cancel"))
            .on_click(move |_, window, cx| drop.update(cx, |field, cx| field.clear(window, cx)));
        let send = button("send")
            .primary()
            .label(cx.text("sites.send"))
            .on_click(cx.listener(move |this, _, window, cx| {
                let subjects = add.read(cx).chosen().iter().map(|one| {
                    let kind = if one.kind == "group" { "group" } else { "user" };
                    json!({ "kind": kind, "id": one.id })
                });
                let subjects = subjects.collect();
                add.update(cx, |field, cx| field.clear(window, cx));
                this.grant(part, subjects, role, window, cx);
            }));
        let line = row()
            .justify_to_end()
            .gap(px(8.))
            .child(as_what)
            .child(cancel)
            .child(place(format!("send {}", part.name()), send));
        adding.child(line)
    }

    /// Somebody with their address, and at the end of the line what they may do.
    fn draw_person(
        &self,
        kind: &str,
        id: Option<&str>,
        end: impl FnOnce(&SharedString, &mut Context<Self>) -> AnyElement,
        cx: &mut Context<Self>,
    ) -> Div {
        let (face, name) = name_of(kind, id, &self.names, cx);
        let known = id.and_then(|id| self.names.0.get(id));
        let email = known.and_then(|one| one.email.clone());
        let me = id == Some(Workspace::of(cx).me.user.id.as_str());
        let called = match me {
            true => format!("{name} {}", cx.text("sites.share.you")).into(),
            false => name.clone(),
        };
        let words = column()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(ows_ui::cut::cut(called)),
            )
            .children(email.map(|email| quiet(email, cx).truncate()));
        let end = end(&name, cx);
        let face = div().flex_none().child(face);
        row()
            .py(px(8.))
            .gap(px(12.))
            .child(face)
            .child(words)
            .child(end)
            .relative()
            .named(format!("has {name}"))
    }

    /// Those who were named, each with what they may do.
    fn draw_named(&self, part: Part, list: &List, cx: &mut Context<Self>) -> Vec<Div> {
        let named = list.grants.iter().filter(|(kind, ..)| kind != "members");
        named
            .map(|(kind, id, role)| {
                let subject = json!({ "kind": kind, "id": id });
                let end = |name: &SharedString, cx: &mut Context<Self>| {
                    self.draw_role(part, subject, role, name, cx)
                };
                self.draw_person(kind, id.as_deref(), end, cx)
            })
            .collect()
    }

    fn draw_people(
        &self,
        draft: &List,
        published: &List,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let end = |_: &SharedString, cx: &mut Context<Self>| {
            quiet(cx.text("sites.role.owner"), cx).into_any_element()
        };
        let owner = self.draw_person("user", Some(&draft.owner), end, cx);
        column()
            .gap(px(20.))
            .child(self.draw_adding(Part::Draft, window, cx))
            .child(
                section(cx.text("sites.share.people"))
                    .child(owner)
                    .children(self.draw_named(Part::Draft, draft, cx)),
            )
            .child(
                section(cx.text("sites.share.general"))
                    .child(self.draw_general(Part::Draft, draft, cx))
                    .child(self.draw_general(Part::Published, published, cx)),
            )
    }
    fn draw_published(&self, published: &List, window: &Window, cx: &mut Context<Self>) -> Div {
        let named = self.draw_named(Part::Published, published, cx);
        let nobody = named.is_empty();
        let nobody = nobody.then(|| quiet(cx.text("sites.share.nobody"), cx).py(px(8.)));
        column()
            .gap(px(20.))
            .child(self.draw_adding(Part::Published, window, cx))
            .child(
                section(cx.text("sites.share.publishedPeople"))
                    .children(nobody)
                    .children(named),
            )
    }
    fn draw_settings(&self, cx: &mut Context<Self>) -> Div {
        let manages = self.project.access.can_manage;
        let editors = Checkbox::new("editors-publish")
            .label(cx.text("sites.editorsPublish"))
            .checked(self.project.editors_publish)
            .disabled(self.busy || !manages)
            .on_click(cx.listener(|this, _, window, cx| this.let_editors_publish(window, cx)));
        column()
            .gap(px(12.))
            .child(place("editors-publish", editors))
            .children((!manages).then(|| quiet(cx.text("sites.share.onlyOwners"), cx)))
    }

    fn draw_role(
        &self,
        part: Part,
        subject: Value,
        role: &str,
        name: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = cx.text(&format!("sites.role.{role}"));
        if !self.may_change(part) || !self.project.access.can_manage {
            return quiet(label, cx).into_any_element();
        }
        let (this, role) = (cx.entity(), role.to_owned());
        let id = format!("role {} {name}", part.name());
        let button = small_button(SharedString::from(id.clone()))
            .ghost()
            .worded(label)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, cx| {
                for choice in part.roles() {
                    let (this, subject) = (this.clone(), subject.clone());
                    let label = cx.text(&format!("sites.role.{choice}"));
                    let item = menu_choice(format!("as {choice}"), label, role == *choice);
                    menu = menu.item(item.on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.grant(part, vec![subject.clone()], choice, window, cx);
                        });
                    }));
                }
                let (this, subject) = (this.clone(), subject.clone());
                let remove = menu_choice("remove-access", cx.text("sites.removeAccess"), false);
                menu.item(remove.on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.revoke(part, subject.clone(), window, cx);
                    });
                }))
            });
        place(id, button).into_any_element()
    }

    /// Who has access without being named.
    fn draw_general(&self, part: Part, list: &List, cx: &mut Context<Self>) -> Div {
        let public = part == Part::Published && self.project.public_access == Some(true);
        let at = if public {
            "public"
        } else if list.is_open() {
            "members"
        } else {
            "restricted"
        };
        let choices: &[&str] = match part {
            Part::Draft => &["restricted", "members"],
            Part::Published => &["restricted", "members", "public"],
        };
        let icon = match at {
            "public" => "language",
            "members" => "corporate_fare",
            _ => "lock",
        };
        let say = move |whom: &str, cx: &App| match whom {
            "members" => organization(cx),
            _ => cx.text(&format!("sites.general.{whom}")),
        };
        let name = format!("general {}", part.name());
        let (this, manages) = (cx.entity(), self.project.access.can_manage);
        // As wide as its room, with the arrow at the far end.
        let chosen = say(at, cx);
        let button = small_button(SharedString::from(name.clone()))
            .ghost()
            .w_full()
            .h(px(36.))
            .px(px(0.))
            .accessibility_label(chosen.clone())
            .child(
                row()
                    .w_full()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(ows_ui::cut::cut(chosen)))
                    .child(symbol("arrow_drop_down").size(px(16.))),
            )
            .disabled(!self.may_change(part))
            .dropdown_menu(move |mut menu, _, cx| {
                for &whom in choices {
                    let this = this.clone();
                    let item = menu_choice(format!("open to {whom}"), say(whom, cx), whom == at);
                    // Only those who manage the site open it to everyone on the web.
                    let item = item.disabled(whom == "public" && !manages);
                    menu = menu.item(item.on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            let members = json!({ "kind": "members" });
                            match (part, whom) {
                                (Part::Published, _) => this.open_to(whom, window, cx),
                                (_, "members") => {
                                    this.grant(part, vec![members], "editor", window, cx);
                                }
                                _ => this.revoke(part, members, window, cx),
                            }
                        });
                    }));
                }
                menu
            });
        let lead = match (part, at) {
            (Part::Published, "restricted") => {
                let named = list.grants.iter().filter(|(kind, ..)| kind != "members");
                cx.text_with(
                    "sites.lead.published.restricted",
                    &[("count", named.count().into())],
                )
            }
            _ => cx.text(&format!("sites.lead.{}.{at}", part.name())),
        };
        let paint = cx.paint();
        let (ground, ink) = match at {
            "restricted" => (paint.secondary_container, paint.on_secondary_container),
            _ => (paint.success_container, paint.on_success_container),
        };
        let sign = row()
            .flex_none()
            .justify_center()
            .size(px(FACE))
            .rounded_full()
            .bg(ground)
            .text_color(ink)
            .child(symbol(icon).size(px(20.)));
        let words = column()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .says(cx.text(&format!("sites.part.{}", part.name()))),
            )
            .child(place(name, button))
            .child(quiet(lead, cx).whitespace_normal())
            .children(public_link(&self.project).filter(|_| public).map(|to| {
                let look = small_button("open-public-link")
                    .ghost()
                    .px(px(0.))
                    .text_color(paint.primary)
                    .worded(cx.text("sites.share.openPublicLink"))
                    .on_click(move |_, _, cx| open_in_browser(&to, cx));
                row().child(place("open-public-link", look))
            }));
        let manage = (part == Part::Published).then(|| {
            let manage = small_button("manage")
                .ghost()
                .text_color(paint.primary)
                .worded(cx.text("sites.share.manage"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.shown = Shown::Published;
                    cx.notify();
                }));
            place("manage", manage).flex_none()
        });
        row()
            .py(px(8.))
            .gap(px(12.))
            .child(sign)
            .child(words)
            .children(manage)
    }
}

/// Where anyone on the web sees the site, once it is published for them: `sitesAddresses.publicView` of
/// modules/sites/contracts/index.ts.
fn public_link(project: &Project) -> Option<Route> {
    let open = project.public_access == Some(true) && project.published.is_some();
    let address = project.address.as_ref().filter(|_| open)?;
    Some(Route::of(["public-sites", address]))
}

/// A title inside the dialog, with what stands under it.
pub(crate) fn section(title: SharedString) -> Div {
    column().child(
        div()
            .pb(px(4.))
            .text_size(px(16.))
            .line_height(px(24.))
            .font_weight(ows_ui::MEDIUM)
            .says(title),
    )
}

impl Render for Access {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = column().named("access-dialog");
        let (draft, published) = match &self.lists {
            Loaded::Waiting => return body.child(waiting_rows(6)),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.lists = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                return body.child(failed(error, retry, cx));
            }
            Loaded::Ready(lists) => lists.clone(),
        };
        body.child(match self.shown {
            Shown::People => self.draw_people(&draft, &published, window, cx),
            Shown::Published => self.draw_published(&published, window, cx),
            Shown::Settings => self.draw_settings(cx),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_leaves_out_what_a_folder_gives() {
        let answer = json!({ "owner": "u1", "grants": [
            { "subject": { "kind": "user", "id": "u2" }, "role": "editor" },
            { "subject": { "kind": "group", "id": "g1" }, "role": "viewer", "inherited": "f1" },
            { "subject": { "kind": "members" }, "role": "viewer" },
        ] });
        let list = List::of(&answer);
        assert_eq!(list.owner, "u1");
        assert_eq!(list.grants.len(), 2);
        assert!(list.is_open());
        assert!(!List::of(&json!({ "owner": "u1", "grants": [] })).is_open());
    }
    #[test]
    fn the_public_link_leads_to_what_anyone_may_see() {
        let mut project = Project {
            address: Some("hub".into()),
            public_access: Some(true),
            ..Default::default()
        };
        // Nothing is out yet.
        assert_eq!(public_link(&project), None);
        project.published = Some(Default::default());
        assert_eq!(
            public_link(&project),
            Some(Route::of(["public-sites", "hub"]))
        );
        project.public_access = Some(false);
        assert_eq!(public_link(&project), None);
    }
}
