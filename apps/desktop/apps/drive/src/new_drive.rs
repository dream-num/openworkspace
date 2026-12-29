//! The dialog that makes a shared drive: its name, and who has it from the beginning. `NewSharedDrive` of the page. A new
//! drive has its maker alone. Who else has it is one of its rules, which are written once it is there: where that does
//! not work the drive stays, and the dialog goes on with the rules.

use crate::{
    Drive, departments, go,
    governance::{AUDIENCES, GIVEN},
    place::Place,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::{
    drive::{
        DriveCreate, DriveCreateInput, DriveGovernanceUpdate, DriveGovernanceUpdateInput,
        DriveUpdate, DriveUpdateInput, drive_create, drive_governance_update::Governance,
        drive_update::Settings,
    },
    organization::{DepartmentList, DepartmentListInput, department_list::Department},
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Named, Paints, Sides, Words,
    fields::hint,
    parts::{Off, Waits, bare, button, column, field, framed, input, row, waiting},
    pick::choice_field,
    written::Keeps,
};

const WIDE: f32 = 480.;

/// What the drive is to be.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    name: String,
    audience: String,
    role: String,
    /// The department it belongs to, whose people have it.
    department: String,
}
impl Wanted {
    fn is_of_department(&self) -> bool {
        self.audience == "departments"
    }
    /// The rules that let others in. Without them the drive has its maker alone.
    fn rules(&self) -> Option<Governance> {
        if self.audience == "none" {
            return None;
        }
        let department = self.is_of_department().then(|| self.department.clone());
        Some(Governance {
            default_audience: Some(self.audience.clone()),
            default_audience_role: Some(self.role.clone()),
            owner_department_id: Some(department.clone()),
            default_department_ids: Some(department.into_iter().collect()),
            ..Governance::default()
        })
    }

    /// Makes the drive, unless `made` is there from before, and writes its rules. What was made is kept in `made` with
    /// each step, for when a later one does not work.
    fn make(&self, api: &Api, made: &mut Option<drive_create::Drive>) -> Answer<()> {
        let mut drive = match made.clone() {
            Some(drive) => drive,
            None => api.call::<DriveCreate>(&DriveCreateInput {
                name: self.name.clone(),
            })?,
        };
        *made = Some(drive.clone());
        // Whoever makes a file would manage it, also after leaving the department. This comes before anybody is let in,
        // and where an administrator holds it as it is, it is not done.
        if self.is_of_department() && drive.settings.creators_manage {
            drive = api.call::<DriveUpdate>(&DriveUpdateInput {
                id: drive.id.clone(),
                expected_version: Some(drive.settings_version),
                settings: Some(Settings {
                    creators_manage: Some(false),
                    ..Settings::default()
                }),
                ..DriveUpdateInput::default()
            })?;
            *made = Some(drive.clone());
        }
        if let Some(governance) = self.rules() {
            api.call::<DriveGovernanceUpdate>(&DriveGovernanceUpdateInput {
                id: drive.id,
                expected_version: drive.settings_version,
                governance,
            })?;
        }
        Ok(())
    }
}

struct NewDrive {
    drive: Entity<Drive>,
    name: Entity<InputState>,
    wanted: Wanted,
    /// The departments of the organization, which are read once one of them is asked for.
    departments: Option<Vec<Department>>,
    /// Why they are not there.
    unread: Option<SharedString>,
    /// The drive that was made, whose rules are still to be written.
    made: Option<drive_create::Drive>,
    busy: bool,
    problem: Option<SharedString>,
    _typed: Subscription,
}

impl NewDrive {
    fn new(drive: Entity<Drive>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let unnamed = cx.text("drive.teamDrives.unnamed");
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(unnamed));
        name.update(cx, |name, cx| name.focus(window, cx));
        let _typed = cx.subscribe_in(&name, window, |this, name, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.make(window, cx),
            InputEvent::Change => {
                this.wanted.name = name.read(cx).value().trim().to_owned();
                cx.notify();
            }
            _ => {}
        });
        Self {
            drive,
            name,
            wanted: Wanted {
                audience: AUDIENCES[0].into(),
                role: GIVEN[0].into(),
                ..Wanted::default()
            },
            departments: None,
            unread: None,
            made: None,
            busy: false,
            problem: None,
            _typed,
        }
    }

    fn choose_audience(&mut self, audience: &str, cx: &mut Context<Self>) {
        self.wanted.audience = audience.to_owned();
        self.unread = None;
        if self.wanted.is_of_department() && self.departments.is_none() {
            let input = DepartmentListInput::default();
            cx.call::<DepartmentList>(input, |this, answer, cx| match answer {
                Ok(all) => this.departments = Some(all.departments),
                Err(error) => this.unread = Some(cx.problem(&error)),
            });
        }
        cx.notify();
    }

    fn is_ready(&self) -> bool {
        let mut departments = self.departments.iter().flatten();
        !self.wanted.name.is_empty()
            && (!self.wanted.is_of_department()
                || departments.any(|one| one.id == self.wanted.department))
    }

    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_ready() || self.busy {
            return;
        }
        (self.busy, self.problem) = (true, None);
        cx.notify();
        let (wanted, mut made) = (self.wanted.clone(), self.made.clone());
        cx.work_in(
            window,
            move |api| {
                let answer = wanted.make(&api, &mut made);
                (made, answer)
            },
            |this, (made, answer), window, cx| {
                (this.busy, this.made) = (false, made);
                this.problem = answer.err().map(|error| cx.problem(&error));
                let made = this.made.clone().filter(|_| this.problem.is_none());
                if made.is_some() {
                    window.close_dialog(cx);
                }
                this.drive.update(cx, |drive, cx| {
                    if let Some(made) = made {
                        drive.say("drive.projectCreated", window, cx);
                        go(&Place::Folder(made.id), window, cx);
                    }
                    drive.read(cx);
                    // Its rules came after it.
                    drive.keep_roster(true, cx);
                });
                cx.notify();
            },
        );
    }

    fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        let is_made = self.made.is_some();
        let (leave, agree) = if is_made {
            ("ui.close", "drive.teamDrives.governance.save")
        } else {
            ("ui.cancel", "drive.create")
        };
        row()
            .w_full()
            .justify_to_end()
            .gap(px(8.))
            .child(
                bare(button("cancel"), cx)
                    .tab_index(1)
                    .label(cx.text(leave))
                    .disabled(self.busy)
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .named("cancel"),
            )
            .child(
                button("confirm")
                    .primary()
                    .label(cx.text(agree))
                    .waits(self.busy || !self.is_ready(), cx)
                    .on_click(cx.listener(|this, _, window, cx| this.make(window, cx)))
                    .named("confirm"),
            )
    }

    /// The department whose drive it is, or why none can be chosen.
    fn draw_department(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(unread) = &self.unread {
            return wrong(unread.clone(), cx)
                .named("departments-unread")
                .into_any_element();
        }
        let Some(all) = &self.departments else {
            // As high as the bar that runs through it.
            return div().h(px(4.)).child(waiting(cx)).into_any_element();
        };
        if all.is_empty() {
            let none = cx.text("drive.teamDrives.governance.noDepartments");
            return hint(none, cx)
                .relative()
                .named("no-departments")
                .into_any_element();
        }
        let none = cx.text("drive.approvals.selectDepartment");
        let offers = departments::offers(all, none).into_iter();
        let offers = offers.map(|one| (one.value, one.text)).collect();
        let view = cx.entity();
        let choice = choice_field(
            "department",
            &self.wanted.department,
            offers,
            move |id, _, cx| {
                view.update(cx, |this, cx| this.set(|wanted| wanted.department = id, cx))
            },
        );
        let label = cx.text("drive.teamDrives.governance.ownerDepartment");
        field(label, choice, cx).into_any_element()
    }

    /// Changes what is wanted, unless it is being made just now.
    fn set(&mut self, change: impl FnOnce(&mut Wanted), cx: &mut Context<Self>) {
        if !self.busy {
            change(&mut self.wanted);
            cx.notify();
        }
    }
}

/// What did not work, in the color of an error, where it would have been.
fn wrong(words: impl IntoElement, cx: &App) -> Div {
    let paint = cx.paint();
    div().relative().text_color(paint.error).child(words)
}

impl Render for NewDrive {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_made = self.made.is_some();
        let name = div()
            .relative()
            .child(input(&self.name, cx).off(self.busy || is_made, cx))
            .named("name");
        let audiences = AUDIENCES.map(|one| {
            let words = cx.text(&format!("drive.teamDrives.governance.audience.{one}"));
            (one.to_owned(), words)
        });
        let view = cx.entity();
        let audience = choice_field(
            "audience",
            &self.wanted.audience,
            audiences.to_vec(),
            move |audience, _, cx| {
                view.update(cx, |this, cx| {
                    if !this.busy {
                        this.choose_audience(&audience, cx);
                    }
                });
            },
        );
        let of_department = self.wanted.is_of_department();
        let department = of_department.then(|| self.draw_department(cx));
        let role = (self.wanted.audience != "none").then(|| {
            let roles = GIVEN.map(|one| (one.to_owned(), cx.text(&format!("drive.role.{one}"))));
            let view = cx.entity();
            let role = choice_field(
                "audience-role",
                &self.wanted.role,
                roles.to_vec(),
                move |role, _, cx| {
                    view.update(cx, |this, cx| this.set(|wanted| wanted.role = role, cx))
                },
            );
            field(cx.text("drive.teamDrives.governance.defaultRole"), role, cx).children(
                of_department.then(|| hint(cx.text("drive.teamDrives.departmentPermissions"), cx)),
            )
        });
        let problem = self.problem.clone().map(|problem| {
            let made = is_made.then(|| cx.text("drive.projectCreated"));
            let words = column().gap(px(8.)).children(made).says(problem);
            wrong(words, cx)
                .id("problem")
                .role(Role::Alert)
                .named("problem")
        });
        column()
            .gap(px(16.))
            .child(field(cx.text("drive.name.label"), name, cx))
            .child(field(
                cx.text("drive.teamDrives.governance.defaultAudience"),
                audience,
                cx,
            ))
            .children(department)
            .children(role)
            .children(problem)
    }
}

impl Drive {
    /// Asks what a shared drive is to be, and makes it.
    pub fn new_drive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drive = cx.entity();
        let asked = cx.new(|cx| NewDrive::new(drive, window, cx));
        window.open_dialog(cx, move |dialog, _, cx| {
            let foot = asked.update(cx, |asked, cx| asked.draw_foot(cx));
            let closing = asked.clone();
            framed(dialog, cx.text("drive.newProject"), WIDE)
                .leaves(move |_, cx| !closing.read(cx).busy)
                .child(asked.clone())
                .footer(foot)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::Capability;
    use ows_client::{
        Client,
        testing::{answer, workspace},
    };
    use serde_json::{Value, json};

    fn wanted(audience: &str) -> Wanted {
        Wanted {
            name: "Handbook".into(),
            audience: audience.into(),
            role: "contributor".into(),
            department: "sales".into(),
        }
    }
    /// What the workspace says of the drive.
    fn drive(version: i64, creators_manage: bool) -> String {
        let drive = json!({
            "id": "one", "name": "Handbook", "settingsVersion": version, "locks": {},
            "settings": {
                "allowGuests": false, "allowNonMembers": false, "allowViewerCopies": true,
                "creatorsManage": creators_manage,
            },
        });
        answer("200 OK", "", &drive.to_string())
    }
    /// Which capability was called, and with what.
    fn called(request: &str) -> (String, Value) {
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        let path = head.split(' ').nth(1).unwrap();
        let id = path.rsplit('/').next().unwrap();
        // It comes in pieces, each after a line that says how long it is.
        let (from, to) = (body.find('{').unwrap(), body.rfind('}').unwrap());
        (
            id.to_owned(),
            serde_json::from_str(&body[from..=to]).unwrap(),
        )
    }

    #[test]
    fn a_drive_for_invited_people_has_no_rules_to_write() {
        let (address, asked) = workspace(vec![drive(1, true)]);
        let mut made = None;
        let api = Api::new(&Client::default(), address, None, "en-US");
        wanted("none").make(&api, &mut made).unwrap();
        assert_eq!(made.unwrap().id, "one");
        let (id, input) = called(&asked.recv().unwrap());
        assert_eq!(
            (&*id, input),
            (DriveCreate::ID, json!({ "name": "Handbook" }))
        );
    }

    #[test]
    fn the_rules_say_who_has_it() {
        let rules = |audience| serde_json::to_value(wanted(audience).rules()).unwrap();
        assert_eq!(rules("none"), Value::Null);
        assert_eq!(
            rules("members"),
            json!({
                "defaultAudience": "members", "defaultAudienceRole": "contributor",
                "ownerDepartmentId": null, "defaultDepartmentIds": [],
            })
        );
        assert_eq!(
            rules("departments"),
            json!({
                "defaultAudience": "departments", "defaultAudienceRole": "contributor",
                "ownerDepartmentId": "sales", "defaultDepartmentIds": ["sales"],
            })
        );
    }

    #[test]
    fn what_was_made_is_not_made_again_when_its_rules_were_refused() {
        let refusal = r#"{"code":"conflict","message":"Somebody was faster."}"#;
        let refused = answer("409 Conflict", "", refusal);
        let done = || drive(3, false);
        let (address, asked) = workspace(vec![drive(1, true), drive(2, false), refused, done()]);
        let api = Api::new(&Client::default(), address, None, "en-US");
        let mut made = None;
        assert!(wanted("departments").make(&api, &mut made).is_err());
        // Whoever makes a file there does not manage it for ever: that is settled before anybody is let in.
        let ids: Vec<_> = (0..3).map(|_| called(&asked.recv().unwrap())).collect();
        assert_eq!(ids[0].0, DriveCreate::ID);
        assert_eq!(ids[1].0, DriveUpdate::ID);
        assert_eq!(ids[1].1["expectedVersion"], 1);
        assert_eq!(ids[1].1["settings"], json!({ "creatorsManage": false }));
        assert_eq!(ids[2].0, DriveGovernanceUpdate::ID);
        assert_eq!(ids[2].1["expectedVersion"], 2);
        // The second time only the rules are left.
        wanted("departments").make(&api, &mut made).unwrap();
        let (id, input) = called(&asked.recv().unwrap());
        assert_eq!(id, DriveGovernanceUpdate::ID);
        assert_eq!(
            (&input["id"], &input["expectedVersion"]),
            (&json!("one"), &json!(2))
        );
    }
}
