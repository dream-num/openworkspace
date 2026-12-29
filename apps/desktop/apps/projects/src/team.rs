//! Who takes part in the project and as what, and the groups and chats that go with it.

mod joining;

use crate::{
    bits::{face_of, section_head, tool, way, whose},
    goal::{self, Goal, Record, me, name_of, role_text},
    groups, share,
    sources::{GROUP, Kind},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, input::TextareaState};
use joining::{begin, join};
use ows_api::{
    Value,
    projects::{
        self as api,
        project_get::{Binding, Participant, Project},
    },
};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Off, Paints, Route, Sides, Words, Workspace, open,
    parts::{Ask, Worded, button, column, confirm, field, glyph, quiet, row, small_button, symbol},
    pick::{Chosen, People, choice_button},
    who::{self, Card},
};
use serde_json::json;
use std::{collections::HashMap, sync::Arc};

const ROLES: [&str; 3] = ["contributor", "decider", "observer"];
const EVERY: [&str; 4] = ["each", "digest", "abridged", "none"];

/// A group as the list of groups has it.
#[derive(Clone, Debug, Default)]
struct Group {
    id: String,
    name: String,
    email: Option<String>,
    members: i64,
}
fn group(value: &Value) -> Option<Group> {
    Some(Group {
        id: value["id"].as_str()?.to_owned(),
        name: value["name"].as_str()?.to_owned(),
        email: value["email"].as_str().map(str::to_owned),
        members: value["memberCount"].as_i64().unwrap_or_default(),
    })
}

pub struct Team {
    goal: Entity<Goal>,
    groups: Loaded<Vec<Group>>,
    /// Whether the person may make a group here.
    may_make: bool,
    /// What the directory says of somebody: what they do, where, and their address.
    cards: HashMap<String, String>,
    /// The people the directory was asked for, and the linked groups the list was last read for: a new one is not in
    /// it yet.
    known: (Vec<String>, Vec<String>),
    _heard: [Subscription; 2],
}
/// Who takes part in the project, and the groups it is linked with.
fn known(goal: &Project) -> (Vec<String>, Vec<String>) {
    let people = goal.participants.iter().map(|one| one.user_id.clone());
    let groups = goal.bindings.iter();
    let groups = groups.filter(|one| one.resource.r#type == GROUP);
    let groups = groups.map(|one| one.resource.id.clone());
    (people.collect(), groups.collect())
}
impl Team {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        let heard = [
            cx.observe(&goal, |this, goal, cx| {
                let now = goal.read(cx).ready().map(|goal| known(&goal));
                if let Some(now) = now.filter(|now| *now != this.known) {
                    let (people, groups) = std::mem::replace(&mut this.known, now);
                    if people != this.known.0 {
                        this.ask_cards(cx);
                    }
                    if groups != this.known.1 {
                        this.read(cx);
                    }
                }
                cx.notify();
            }),
            cx.follow(&["organization.group."], |this, cx| this.read(cx)),
        ];
        let now = goal.read(cx).ready().map(|goal| known(&goal));
        let mut team = Self {
            goal,
            groups: Loaded::Waiting,
            may_make: false,
            cards: HashMap::new(),
            known: now.unwrap_or_default(),
            _heard: heard,
        };
        team.ask_cards(cx);
        team.read(cx);
        team
    }
    fn ask_cards(&mut self, cx: &mut Context<Self>) {
        let ids = self.known.0.clone();
        cx.work(
            move |api| {
                let asked = ids.chunks(100).filter_map(|ids| {
                    let input = json!({ "ids": ids });
                    api.call_value("organization.people.get", &input).ok()
                });
                let people = asked.flat_map(|mut answer| {
                    let people = answer["people"].take();
                    people.as_array().cloned().unwrap_or_default()
                });
                let told = people.filter_map(|one| {
                    let parts = ["title", "departmentPath", "email"];
                    let parts = parts.iter().filter_map(|part| one[*part].as_str());
                    let parts = parts.filter(|part| !part.is_empty()).collect::<Vec<_>>();
                    Some((one["id"].as_str()?.to_owned(), parts.join(" \u{b7} ")))
                });
                told.collect::<HashMap<_, _>>()
            },
            |this, cards, _| this.cards = cards,
        );
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| {
                let may = api.call_value("organization.group.creation", &json!({}));
                let may = may.is_ok_and(|may| may["allowed"].as_bool() == Some(true));
                (groups::browse(&api), may)
            },
            |this, (answer, may), _| {
                this.may_make = may;
                this.groups
                    .take(answer.map(|all| all.iter().filter_map(group).collect()));
            },
        );
    }

    fn draw_person(
        &self,
        goal: &Arc<Project>,
        one: &Participant,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = name_of(one);
        let told = self.cards.get(&one.user_id).cloned();
        let told = told.or(one.email.clone().filter(|email| *email != name));
        let told = told.filter(|told| !told.is_empty());
        let duty = one.responsibility.clone().filter(|duty| !duty.is_empty());
        let manages = goal.manages() && goal.active();
        let mine = me(cx);
        let edit = manages.then(|| {
            let (goal, one) = (self.goal.clone(), one.clone());
            let id = SharedString::from(format!("edit {}", one.user_id));
            tool(id, "", cx.text("projects.team.edit"), cx)
                .on_click(move |_, window, cx| member(&goal, Some(one.clone()), window, cx))
                .named(format!("edit {name}"))
        });
        let hands = (manages && goal.owner_id == mine && one.user_id != mine).then(|| {
            let (goal, one) = (self.goal.clone(), one.clone());
            let id = SharedString::from(format!("transfer {}", one.user_id));
            tool(id, "", cx.text("projects.team.transfer"), cx)
                .on_click(move |_, window, cx| transfer(&goal, &one, window, cx))
                .named(format!("transfer {name}"))
        });
        let who = row()
            .min_w_0()
            .gap(px(8.))
            .child(face_of("face", (&one.user_id, &name), None, 32., cx))
            .child(row().min_w_0().font_weight(MEDIUM).child(who::name(
                "name",
                Card::person(&one.user_id, &name),
                cx,
            )));
        let about = column()
            .flex_1()
            .min_w(px(200.))
            .gap(px(2.))
            .child(who)
            .children(told.map(|told| quiet(told, cx).text_size(px(13.))))
            .children(duty.map(|duty| quiet(duty, cx).text_size(px(13.))));
        listed(cx)
            .id(SharedString::from(one.user_id.clone()))
            .child(about)
            .child(div().flex_none().child(role_text(&one.role, cx)))
            .child(row().gap(px(6.)).children(edit).children(hands))
            .named(format!("person {name}"))
            .into_any_element()
    }
    fn draw_group(&self, binding: &Binding, manages: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let id = binding.resource.id.clone();
        let is_chat = binding.resource.r#type != GROUP;
        let (name, words, email) = if is_chat {
            let rows = self.goal.read(cx).all();
            let row = rows.iter().find(|row| row.binding.id == binding.id);
            let name = row.and_then(|row| row.item.as_ref().map(|item| item.title.clone()));
            (name, None, None)
        } else {
            let mut all = self.groups.ready().into_iter().flatten();
            let group = all.find(|group| group.id == id).cloned();
            let words = group.as_ref().map(|group| {
                cx.text_with("projects.team.members", &[("count", group.members.into())])
            });
            let email = group.as_ref().and_then(|group| group.email.clone());
            (group.map(|group| group.name), words, email)
        };
        let title = name
            .clone()
            .unwrap_or_else(|| cx.text("projects.team.restricted").to_string());
        let named = match name {
            Some(name) => {
                let to = if is_chat {
                    Route::of(["chat", "c", id.as_str()])
                } else {
                    Route::of(["groups", id.as_str()])
                };
                way(SharedString::from(format!("group {id}")), name, to, cx)
                    .font_weight(MEDIUM)
                    .named(format!("group {title}"))
                    .into_any_element()
            }
            None => div()
                .font_weight(MEDIUM)
                .says(title.clone())
                .into_any_element(),
        };
        let write = email.map(|email| {
            let id = SharedString::from(format!("write {id}"));
            let to = Route::of(["mail"]).with("composeTo", &email);
            tool(id, "", email, cx).on_click(move |_, window, cx| open(to.clone(), window, cx))
        });
        let unlink = manages.then(|| {
            let (goal, binding) = (self.goal.clone(), binding.clone());
            let id = SharedString::from(format!("unlink {}", binding.id));
            tool(id, "", cx.text("projects.unlink"), cx)
                .disabled(self.goal.read(cx).busy)
                .on_click(move |_, window, cx| {
                    goal.update(cx, |goal, cx| goal.unlink(&binding, window, cx));
                })
                .named(format!("unlink {title}"))
        });
        let sign = if is_chat { "chat" } else { "group" };
        listed(cx)
            .child(
                symbol(sign)
                    .size(px(20.))
                    .flex_none()
                    .text_color(paint.primary),
            )
            .child(
                column()
                    .flex_1()
                    .min_w(px(160.))
                    .child(row().min_w_0().child(named))
                    .children(words.map(|words| quiet(words, cx).text_size(px(13.)))),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(write)
                    .children(unlink),
            )
            .into_any_element()
    }
}
/// A line of a list, parted from the one before.
fn listed(cx: &App) -> Div {
    row()
        .relative()
        .flex_wrap()
        .justify_between()
        .gap_x(px(16.))
        .gap_y(px(6.))
        .px(px(10.))
        .py(px(14.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
}
impl Render for Team {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let manages = goal.manages() && goal.active();
        let is_busy = self.goal.read(cx).busy;
        let first = |id: &'static str, icon: &str, words: &str, cx: &App| {
            let button = button(id).primary();
            let button = if icon.is_empty() {
                button
            } else {
                button.icon(glyph(icon).size(px(18.)))
            };
            button.label(cx.text(words)).disabled(is_busy)
        };
        let acts = manages.then(|| {
            let (shown, access) = (self.goal.clone(), self.goal.clone());
            let words = cx.text("projects.workspace.participantsHeading");
            let access = tool("open-access", "", words, cx)
                .disabled(is_busy)
                .on_click(move |_, window, cx| share::open(&access, window, cx))
                .named("open-access");
            let add = first("add-person", "person_add", "projects.team.add", cx)
                .on_click(move |_, window, cx| member(&shown, None, window, cx))
                .named("add-person");
            row().gap(px(8.)).child(access).child(add)
        });
        let team = goal.team_members.iter().flatten().map(|one| {
            let name = one.name.clone().or(one.email.clone()).unwrap_or_default();
            let who = whose(
                SharedString::from(format!("team {}", one.user_id)),
                (&one.user_id, &name),
                None,
                24.,
                cx,
            );
            listed(cx)
                .child(who)
                .child(quiet(cx.text("projects.collab.team"), cx))
                .named(format!("team {name}"))
                .into_any_element()
        });
        let team = team.collect::<Vec<_>>();
        let people = goal.participants.iter();
        let people = people.map(|one| self.draw_person(&goal, one, cx));
        let people = people.collect::<Vec<_>>();
        let title = section_head(cx.text("projects.team.title"), row().children(acts));
        let people = column()
            .child(title.mb(px(12.)))
            .children(team)
            .children(people);
        let links = goal.bindings.iter().filter(|binding| {
            let kind = binding.resource.r#type.as_str();
            kind == GROUP || kind == Kind::Conversation.resource().0
        });
        let links = links.map(|one| self.draw_group(one, manages, cx));
        let links = links.collect::<Vec<_>>();
        let workspace = Workspace::of(cx);
        let role = workspace.me.workspace.as_ref().map(|one| one.role.as_str());
        let has_groups = workspace.has("organization") && role != Some("guest");
        if !has_groups && links.is_empty() {
            return people;
        }
        let acts = (manages && has_groups).then(|| {
            let (goal, group) = (self.goal.clone(), self.goal.clone());
            let is_read = self.groups.ready().is_some();
            let all = self.groups.ready().cloned().unwrap_or_default();
            let known = all.clone();
            let link = tool("link-group", "", cx.text("projects.team.link"), cx)
                .disabled(!is_read || is_busy)
                .on_click(move |_, window, cx| join(&goal, &all, window, cx))
                .named("link-group");
            let make = self.may_make.then(|| {
                first("make-group", "", "projects.team.create", cx)
                    .disabled(!is_read || is_busy)
                    .on_click(move |_, window, cx| begin(&group, known.clone(), window, cx))
                    .named("make-group")
            });
            row().flex_wrap().gap(px(6.)).child(link).children(make)
        });
        let title = section_head(cx.text("projects.team.groups"), row().children(acts));
        let note = quiet(cx.text("projects.team.independent"), cx);
        people
            .child(title.mt(px(32.)).mb(px(10.)))
            .child(note.text_size(px(13.)).mb(px(12.)))
            .children(links)
    }
}

/// Adds someone, or changes what they do here. The server takes the whole list, so it is read again right before.
struct Member {
    goal: Entity<Goal>,
    of: Option<Participant>,
    people: Entity<People>,
    role: String,
    duty: Entity<TextareaState>,
    busy: bool,
    _heard: Subscription,
}
fn member(goal: &Entity<Goal>, of: Option<Participant>, window: &mut Window, cx: &mut App) {
    let Some(record) = goal.read(cx).ready() else {
        return;
    };
    let title = if of.is_some() {
        "projects.team.edit"
    } else {
        "projects.team.add"
    };
    let member = cx.new(|cx| {
        let hint = cx.text("projects.team.find");
        let known = record.participants.iter().map(|one| one.user_id.clone());
        let known = known.collect::<Vec<_>>();
        let people = cx.new(|cx| People::new(hint, window, cx).one().patient().without(known));
        let duty = of.as_ref().and_then(|one| one.responsibility.clone());
        let duty = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .default_value(duty.unwrap_or_default())
        });
        Member {
            goal: goal.clone(),
            role: of
                .as_ref()
                .map_or("contributor".into(), |one| one.role.clone()),
            of,
            _heard: cx.subscribe(&people, |_: &mut Member, _, _: &Chosen, cx| cx.notify()),
            people,
            duty,
            busy: false,
        }
    });
    let (shown, asked) = (member.clone(), member.clone());
    Ask::new(cx.text(title), cx.text("projects.save"))
        .width(520.)
        .ready(move |cx| asked.read(cx).who(cx).is_some())
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                member.update(cx, |member, cx| member.save(false, window, cx));
                false
            },
            window,
            cx,
        );
}
impl Member {
    /// Whom it is about: the one it was opened for, or who was chosen.
    fn who(&self, cx: &App) -> Option<String> {
        let known = self.of.as_ref().map(|one| one.user_id.clone());
        known.or_else(|| {
            let one = self.people.read(cx).chosen().first()?;
            (!one.guest).then(|| one.id.clone())
        })
    }
    /// Whether somebody was chosen who can be no part of a project.
    fn is_guest(&self, cx: &App) -> bool {
        let people = self.people.read(cx);
        self.of.is_none() && people.chosen().first().is_some_and(|one| one.guest)
    }
    fn save(&mut self, gone: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(who) = self.who(cx).filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        cx.notify();
        let id = self.goal.read(cx).id.clone();
        let one = json!({
            "userId": who, "role": self.role,
            "responsibility": self.duty.read(cx).value().trim().chars().take(500).collect::<String>(),
        });
        let work = move |api: ows_client::Api| {
            let now = crate::sources::record(&api, &id)?;
            let mut all = now
                .participants
                .iter()
                .filter(|known| known.user_id != who)
                .map(|known| {
                    let mut one = json!({ "userId": known.user_id, "role": known.role });
                    if let Some(duty) = &known.responsibility {
                        one["responsibility"] = duty.clone().into();
                    }
                    one
                })
                .collect::<Vec<_>>();
            if !gone {
                all.push(one);
            }
            api.call::<goal::People>(&json!({ "projectId": id, "participants": all }))
                .map(|_| ())
        };
        cx.work_in(window, work, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(()) => window.close_dialog(cx),
                Err(error) => ows_ui::parts::toast_problem(&error, window, cx),
            }
            this.goal.update(cx, |goal, cx| goal.read(cx));
            cx.notify();
        });
    }
}
impl Render for Member {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owns = self.of.as_ref().is_some_and(|one| one.role == "owner");
        let who = match &self.of {
            Some(one) => row()
                .child(whose(
                    "member",
                    (&one.user_id, &name_of(one)),
                    None,
                    24.,
                    cx,
                ))
                .into_any_element(),
            None => div()
                .relative()
                .child(self.people.clone())
                .named("find-person")
                .into_any_element(),
        };
        let this = cx.entity().downgrade();
        let role = (!owns).then(|| {
            let choices = ROLES
                .map(|role| (role.to_owned(), role_text(role, cx)))
                .to_vec();
            let choose = choice_button("person-role", &self.role, choices, move |role, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.role = role;
                    cx.notify();
                });
            });
            field(cx.text("projects.team.role"), row().child(choose), cx)
        });
        let remove = (self.of.is_some() && !owns).then(|| {
            row().child(
                small_button("remove-person")
                    .ghost()
                    .icon(glyph("person_remove").size(px(16.)))
                    .worded(cx.text("projects.team.remove"))
                    .text_color(cx.paint().error)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.save(true, window, cx)))
                    .named("remove-person"),
            )
        });
        let duty = div()
            .relative()
            .child(ows_ui::parts::area(&self.duty, cx).off(self.busy, cx))
            .named("person-duty");
        column()
            .gap(px(16.))
            .child(who)
            .children(self.is_guest(cx).then(|| {
                div()
                    .relative()
                    .text_color(cx.paint().error)
                    .says(cx.text("projects.team.guest"))
                    .named("guest-chosen")
            }))
            .children(role)
            .child(quiet(cx.text("projects.team.visibility"), cx))
            .child(field(cx.text("projects.team.note"), duty, cx))
            .children(remove)
    }
}

fn transfer(goal: &Entity<Goal>, to: &Participant, window: &mut Window, cx: &mut App) {
    let Some(record) = goal.read(cx).ready() else {
        return;
    };
    let words = cx.text_with(
        "projects.team.confirmTransfer",
        &[
            ("name", name_of(to).into()),
            ("title", record.title.clone().into()),
        ],
    );
    let input = api::ProjectTransferInput {
        project_id: record.id.clone(),
        new_owner_id: to.user_id.clone(),
        expected_version: record.version,
    };
    let goal = goal.clone();
    confirm(
        cx.text("projects.team.transfer"),
        words,
        cx.text("projects.team.transfer"),
        true,
        move |window, cx| {
            goal.update(cx, |goal, cx| {
                goal.change::<api::ProjectTransfer>(input.clone(), window, cx, |_, _, _, _| {});
            });
        },
        window,
        cx,
    );
}
