//! Who may open the project, and as what. Access for everyone and for a manager is asked about before it is given, and
//! so is taking it away.

use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Div, Entity, FontWeight, IntoElement,
    Render, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, scroll::ScrollableElement};
use ows_api::{
    Value,
    projects::{self as api, project_get::Project, project_share_list::Grant},
};
use ows_client::api::Answer;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, Words, Workspace,
    parts::{
        Ask, Worded, button, chip, column, confirm, failed, field, glyph, quiet, row, small_button,
        symbol, toast, toast_problem, waiting_rows,
    },
    pick::{Chosen, People, choice_button},
    pieces::{segment, segments},
};
use serde_json::json;

use crate::bits::{fold, whose};
use crate::goal::{Goal, Record, ShareGrant, ShareRevoke, name_of, role_text};

const DEPARTMENT: &str = "organization.department";
/// Whom access can be given to, with the texts of the tabs.
const WHOM: [(&str, &str); 4] = [
    ("user", "projects.workspace.shareTabUser"),
    ("group", "projects.workspace.shareTabGroup"),
    (DEPARTMENT, "projects.workspace.shareTabDepartment"),
    ("members", "projects.workspace.members"),
];
/// Reading what was published, and nothing else of the project.
const PUBLISHED: &str = "progress";
const ROLES: [(&str, &str); 5] = [
    (PUBLISHED, "projects.collab.only"),
    ("viewer", "projects.workspace.shareRoleViewer"),
    ("commenter", "projects.workspace.shareRoleCommenter"),
    ("editor", "projects.workspace.shareRoleEditor"),
    ("manager", "projects.workspace.shareManager"),
];

struct Share {
    goal: Entity<Goal>,
    grants: Loaded<Vec<Grant>>,
    whom: &'static str,
    people: Entity<People>,
    /// Groups and departments, by id and name.
    groups: Vec<(String, SharedString)>,
    departments: Vec<(String, SharedString)>,
    chosen: String,
    role: &'static str,
    /// Whether the group and the chat of the project are unfolded.
    shows_team: bool,
    busy: bool,
    _heard: [Subscription; 2],
}

pub fn open(goal: &Entity<Goal>, window: &mut Window, cx: &mut App) {
    let share = cx.new(|cx| Share::new(goal.clone(), window, cx));
    let of = goal.clone();
    let copy = move |_: &mut Window, cx: &mut App| {
        let id = of.read(cx).id.clone();
        let copy = small_button("copy-link")
            .icon(glyph("content_copy").size(px(16.)))
            .worded(cx.text("projects.workspace.shareCopyLink"))
            .on_click(move |_, window, cx| copy_link(&id, window, cx));
        row()
            .flex_1()
            .child(copy.named("copy-link"))
            .into_any_element()
    };
    Ask::new(
        cx.text("projects.workspace.shareHeading"),
        cx.text("projects.workspace.done"),
    )
    .width(620.)
    .closes()
    .aside(copy)
    .open(
        move |_, _| share.clone().into_any_element(),
        |_, _| true,
        window,
        cx,
    );
}

/// Puts the address of the project on the clipboard, for whoever may open it.
pub fn copy_link(id: &str, window: &mut Window, cx: &mut App) {
    let route = Route::of(["projects", "p", id]);
    let link = format!("{}/{route}", Workspace::of(cx).api.address());
    cx.write_to_clipboard(ClipboardItem::new_string(link));
    toast(cx.text("projects.workspace.shareLinkCopied"), window, cx);
}

fn named(answer: Answer<Value>, at: &str, name: &str) -> Vec<(String, SharedString)> {
    let all = answer.unwrap_or_default();
    let all = all.pointer(at).and_then(Value::as_array).cloned();
    let mut all = all
        .unwrap_or_default()
        .iter()
        .filter_map(|one| {
            let id = one["id"].as_str()?.to_owned();
            // The path of a department begins with a slash, which says nothing to a reader.
            let name = one[name].as_str().or(one["name"].as_str())?;
            Some((
                id,
                SharedString::from(name.trim_start_matches('/').to_owned()),
            ))
        })
        .collect::<Vec<_>>();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all
}

impl Share {
    fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.team.find");
        let people = cx.new(|cx| People::new(hint, window, cx).one().patient());
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.subscribe(&people, |_, _, _: &Chosen, cx| cx.notify()),
        ];
        let read = |api: ows_client::Api| {
            let groups = api.call_value("organization.group.list", &json!({}));
            let input = json!({ "includeArchived": false });
            let departments = api.call_value("organization.department.list", &input);
            (
                named(groups, "", "name"),
                named(departments, "/departments", "displayPath"),
            )
        };
        cx.work(read, |this, (groups, departments), _| {
            (this.groups, this.departments) = (groups, departments);
        });
        let mut share = Self {
            goal,
            grants: Loaded::Waiting,
            whom: "user",
            people,
            groups: vec![],
            departments: vec![],
            chosen: String::new(),
            role: "viewer",
            shows_team: false,
            busy: false,
            _heard: heard,
        };
        share.read(cx);
        share
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::ProjectShareListInput {
            project_id: self.goal.read(cx).id.clone(),
        };
        cx.call::<api::ProjectShareList>(input, |this, answer, _| {
            this.grants.take(answer.map(|answer| answer.grants));
        });
    }
    fn name(&self, grant: &Grant, cx: &App) -> SharedString {
        let id = grant.subject.id.as_deref().unwrap_or_default();
        let known = |all: &[(String, SharedString)]| {
            all.iter().find(|one| one.0 == id).map(|one| one.1.clone())
        };
        let found = match grant.subject.kind.as_str() {
            "members" => return cx.text("projects.workspace.members"),
            "group" => known(&self.groups),
            _ => known(&self.departments),
        };
        let label = grant.label.clone().unwrap_or_else(|| id.to_owned());
        found.unwrap_or_else(|| label.into())
    }

    fn change(
        &mut self,
        subject: Value,
        role: Option<&'static str>,
        published: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.goal.read(cx).id.clone();
        self.busy = true;
        let mut input = json!({ "projectId": id, "subject": subject, "progressOnly": published });
        match role {
            Some(role) => {
                input["role"] = role.into();
                cx.call_in::<ShareGrant>(window, input, |this, answer, window, cx| {
                    this.changed(answer.map(|answer| answer.grants), window, cx);
                });
            }
            None => cx.call_in::<ShareRevoke>(window, input, |this, answer, window, cx| {
                this.changed(answer.map(|answer| answer.grants), window, cx);
            }),
        }
        cx.notify();
    }
    fn changed(&mut self, answer: Answer<Vec<Grant>>, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        match answer {
            Ok(grants) => {
                self.grants = Loaded::Ready(grants);
                self.people
                    .update(cx, |people, cx| people.clear(window, cx));
                (self.chosen, self.role) = (String::new(), "viewer");
                toast(cx.text("projects.workspace.shareUpdatedNotice"), window, cx);
                self.goal.update(cx, |goal, cx| goal.read(cx));
            }
            Err(error) => toast_problem(&error, window, cx),
        }
    }
    fn give(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((subject, name)) = self.subject(cx) else {
            return;
        };
        let role = if self.whom == "members" {
            "viewer"
        } else {
            self.role
        };
        let (title, lead) = match (self.whom, role) {
            ("members", _) => ("projects.head.shareAll", "projects.workspace.allNotice"),
            (_, "manager") => ("projects.head.grant", "projects.head.confirmManager"),
            (_, PUBLISHED) => return self.change(subject, Some("viewer"), true, window, cx),
            _ => return self.change(subject, Some(role), false, window, cx),
        };
        let view = cx.entity();
        let words = format!("{name}\n{}", cx.text(lead));
        confirm(
            cx.text(title),
            words,
            cx.text(title),
            false,
            move |window, cx| {
                view.update(cx, |this, cx| {
                    this.change(subject.clone(), Some(role), false, window, cx);
                });
            },
            window,
            cx,
        );
    }
    /// Who is chosen, and how they are called.
    fn subject(&self, cx: &App) -> Option<(Value, SharedString)> {
        let all = match self.whom {
            "members" => {
                let words = cx.text("projects.workspace.members");
                return Some((json!({ "kind": "members" }), words));
            }
            "user" => {
                let one = self.people.read(cx).chosen().first()?;
                let subject = json!({ "kind": "user", "id": one.id });
                return Some((subject, one.name.clone().into()));
            }
            "group" => &self.groups,
            _ => &self.departments,
        };
        let (id, name) = all.iter().find(|one| one.0 == self.chosen)?;
        Some((json!({ "kind": self.whom, "id": id }), name.clone()))
    }
    fn take_away(&mut self, grant: Grant, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name(&grant, cx);
        let view = cx.entity();
        let subject = json!(grant.subject);
        let published = grant.progress_only.unwrap_or(false);
        let remove = cx.text("projects.head.remove");
        let ask = Ask::new(remove.clone(), remove).width(440.);
        let mut ask = ask.keeps(cx.text("projects.head.maintain"));
        ask.danger = true;
        ask.sure(
            format!("{name}\n{}", cx.text("projects.head.revoke")),
            move |window, cx| {
                view.update(cx, |this, cx| {
                    this.change(subject.clone(), None, published, window, cx);
                });
            },
            window,
            cx,
        );
    }

    fn draw_give(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = WHOM.map(|(whom, label)| {
            segment(whom, cx.text(label), self.whom == whom, cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    (this.whom, this.chosen, this.role) = (whom, String::new(), "viewer");
                    cx.notify();
                }))
                .named(format!("share with {whom}"))
        });
        let open_to_all = self
            .grants
            .ready()
            .is_some_and(|all| all.iter().any(|grant| grant.subject.kind == "members"));
        let this = cx.entity().downgrade();
        let who = match self.whom {
            "members" => {
                let words = if open_to_all {
                    "projects.head.already"
                } else {
                    "projects.workspace.allNotice"
                };
                quiet(cx.text(words), cx)
                    .flex_1()
                    .min_w_0()
                    .into_any_element()
            }
            "user" => div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(self.people.clone())
                .named("share-person")
                .into_any_element(),
            whom => {
                let (all, none) = if whom == "group" {
                    (&self.groups, "projects.workspace.shareSelectGroup")
                } else {
                    (
                        &self.departments,
                        "projects.workspace.shareSelectDepartment",
                    )
                };
                let mut choices = vec![(String::new(), cx.text(none))];
                choices.extend(all.iter().cloned());
                let this = this.clone();
                let choose =
                    choice_button("share-chosen", &self.chosen, choices, move |id, _, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.chosen = id;
                            cx.notify();
                        });
                    });
                row().flex_1().min_w_0().child(choose).into_any_element()
            }
        };
        let role = (self.whom != "members").then(|| {
            let choices = ROLES.map(|(role, label)| (role, cx.text(label))).to_vec();
            choice_button("share-role", &self.role, choices, move |role, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.role = role;
                    cx.notify();
                });
            })
        });
        let asks = self.whom == "members" || self.role == "manager";
        let none = self.subject(cx).is_none() || (self.whom == "members" && open_to_all);
        let give = button("give-access")
            .label(cx.text(if asks {
                "projects.head.next"
            } else {
                "projects.workspace.addParticipantSubmit"
            }))
            .disabled(self.busy || none)
            .on_click(cx.listener(|this, _, window, cx| this.give(window, cx)))
            .named("give-access");
        column()
            .gap(px(8.))
            .child(row().child(segments(cx).children(tabs)))
            .child(
                row()
                    .items_start()
                    .gap(px(8.))
                    .child(who)
                    .children(role)
                    .child(give),
            )
            .into_any_element()
    }
    fn draw_grant(
        &self,
        at: usize,
        grant: &Grant,
        manages: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let name = self.name(grant, cx);
        let id = grant.subject.id.clone().unwrap_or_default();
        let subject = match grant.subject.kind.as_str() {
            "user" => {
                let who = whose(("subject", at), (&id, &name), None, 24., cx);
                // Its face stands in the middle of the signs of the others.
                row().flex_1().min_w_0().child(who)
            }
            kind => {
                let icon = if kind == DEPARTMENT {
                    "corporate_fare"
                } else {
                    "group"
                };
                let sign = symbol(icon).size(px(20.));
                let name = ows_ui::cut::cut(name.clone());
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(row().w(px(28.)).justify_center().child(sign))
                    .child(div().flex_1().min_w_0().truncate().child(name))
            }
        };
        let role = if grant.progress_only.unwrap_or(false) {
            PUBLISHED
        } else {
            grant.role.as_str()
        };
        let role = ROLES.iter().find(|one| one.0 == role);
        let gone = grant.clone();
        let remove = manages.then(|| {
            small_button(("take-access", at))
                .ghost()
                .worded(cx.text("projects.workspace.removeParticipant"))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.take_away(gone.clone(), window, cx);
                }))
                .named(format!("take access {name}"))
        });
        row()
            .flex_none()
            .h(px(40.))
            .gap(px(8.))
            .child(subject)
            .children(role.map(|role| {
                chip(
                    cx.text(role.1),
                    paint.primary_container,
                    paint.on_primary_container,
                )
            }))
            .children(remove)
            .into_any_element()
    }
}

impl Share {
    /// Which group works on the project, and in which chat its progress is talked about.
    fn choose_team(
        &mut self,
        team: Option<String>,
        room: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(goal) = self.goal.read(cx).ready().filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        let some = |id: Option<String>| id.filter(|id| !id.is_empty());
        let input = api::ProgressChangeInput {
            project_id: goal.id.clone(),
            version: goal.progress.as_ref().map_or(0, |one| one.version),
            action: "team".into(),
            team_id: some(team),
            room_id: some(room),
            ..Default::default()
        };
        cx.call_in::<api::ProgressChange>(window, input, |this, answer, window, cx| {
            this.busy = false;
            if let Err(error) = answer {
                toast_problem(&error, window, cx);
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
        cx.notify();
    }
    fn draw_team(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let button = fold(
            "project-team",
            cx.text("projects.team.groups"),
            self.shows_team,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.shows_team = !this.shows_team;
            cx.notify();
        }))
        .named("project-team");
        let part = column()
            .pt(px(8.))
            .gap(px(10.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(row().child(button));
        if !self.shows_team {
            return part;
        }
        let progress = goal.progress.as_ref();
        let now = progress.and_then(|one| one.team_id.clone());
        let room = progress.and_then(|one| one.room_id.clone());
        let mut teams = vec![(String::new(), cx.text("projects.collab.direct"))];
        let grants = self.grants.ready().into_iter().flatten();
        let grants = grants.filter(|grant| {
            grant.subject.kind == "group" && matches!(grant.role.as_str(), "editor" | "manager")
        });
        teams.extend(grants.filter_map(|grant| {
            let id = grant.subject.id.clone()?;
            Some((id, self.name(grant, cx)))
        }));
        let mut rooms = vec![(String::new(), cx.text("projects.collab.choose"))];
        rooms.extend(goal.bindings.iter().filter_map(|one| {
            let space = one.space.as_ref()?;
            Some((one.resource.id.clone(), space.name.clone().into()))
        }));
        let (this, kept) = (cx.entity().downgrade(), room.clone());
        let team = choice_button(
            "team-chosen",
            &now.clone().unwrap_or_default(),
            teams,
            move |id: String, window, cx| {
                let room = kept.clone();
                let _ = this.update(cx, |this, cx| {
                    this.choose_team(Some(id), room, window, cx);
                });
            },
        );
        let this = cx.entity().downgrade();
        let room = choice_button(
            "room-chosen",
            &room.unwrap_or_default(),
            rooms,
            move |id: String, window, cx| {
                let team = now.clone();
                let _ = this.update(cx, |this, cx| {
                    this.choose_team(team, Some(id), window, cx);
                });
            },
        );
        part.child(field(
            cx.text("projects.collab.team"),
            row().child(team),
            cx,
        ))
        .child(field(
            cx.text("projects.collab.room"),
            row().child(room),
            cx,
        ))
        .child(quiet(cx.text("projects.collab.accessHint"), cx).mb(px(6.)))
    }
}

/// What the dialog has above and below its list.
const AROUND: f32 = 420.;
/// Someone who has access already.
fn line(cx: &App) -> Div {
    row()
        .flex_none()
        .h(px(42.))
        .gap(px(12.))
        .border_b_1()
        .border_color(cx.paint().divider_soft)
}
impl Render for Share {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let inner = f32::from(ows_ui::frame::inner(window).size.height);
        let paint = cx.paint();
        let manages = goal.manages();
        let groups = manages.then(|| self.draw_team(&goal, cx));
        let team = goal.participants.iter().enumerate().map(|(at, one)| {
            let name = name_of(one);
            let who = whose(("team", at), (&one.user_id, &name), None, 24., cx);
            line(cx).child(row().min_w_0().child(who)).child(chip(
                role_text(&one.role, cx),
                paint.surface_container_high,
                paint.on_surface_variant,
            ))
        });
        let title = |text: &str| div().font_weight(FontWeight::BOLD).says(cx.text(text));
        let others = goal.team_members.iter().flatten().enumerate();
        let others = others.map(|(at, one)| {
            let name = one.name.clone().or(one.email.clone()).unwrap_or_default();
            let who = whose(("other", at), (&one.user_id, &name), None, 24., cx);
            line(cx).child(row().min_w_0().child(who)).child(chip(
                cx.text("projects.collab.team"),
                paint.surface_container_high,
                paint.on_surface_variant,
            ))
        });
        let others = others.collect::<Vec<_>>();
        let team = column()
            .child(title("projects.head.memberList"))
            .children(team.collect::<Vec<_>>())
            .children(others);

        let shared = match &self.grants {
            Loaded::Waiting => waiting_rows(2).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(grants) if grants.is_empty() => div().into_any_element(),
            Loaded::Ready(grants) => {
                let head = title("projects.workspace.shareGroupsHeading");
                let lines = grants
                    .iter()
                    .enumerate()
                    .map(|(at, grant)| self.draw_grant(at, grant, manages, cx))
                    .collect::<Vec<_>>();
                column().child(head).children(lines).into_any_element()
            }
        };
        column()
            .gap(px(16.))
            .child(quiet(cx.text("projects.workspace.shareLead"), cx))
            .children(manages.then(|| self.draw_give(cx)))
            .child(
                // Where more follows than fits, the line says that the list goes on below it.
                div()
                    .border_b_1()
                    .border_color(cx.paint().divider_soft)
                    .child(
                        column()
                            .max_h(px((inner - AROUND).clamp(240., 620.)))
                            .overflow_y_scrollbar()
                            .gap(px(16.))
                            .child(team)
                            .children(groups)
                            .child(shared),
                    ),
            )
    }
}
