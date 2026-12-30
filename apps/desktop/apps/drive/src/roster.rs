//! Who has each shared drive: everybody, whoever is in a department, or those who were invited, and how many these are.
//! Also whether files can be published into one of them. `memberLabel` and `canPublish` of the page.

use crate::{Drive, file::File, place::Place};
use gpui::{App, Context, SharedString};
use ows_api::{
    drive::{DriveList, DriveListInput, drive_list},
    organization::{DepartmentList, DepartmentListInput},
};
use ows_ui::{Calls, Words};
use std::collections::HashMap;

/// What changes who has a shared drive: the drive and its rules, who is in the organization, and its departments.
pub const CHANGES: [&str; 3] = [
    "drive.drive.",
    "organization.member.",
    "organization.department.",
];

#[derive(Default)]
pub struct Roster {
    /// The shared drives it was asked for, and whether with how many people each has.
    of: Vec<String>,
    counted: bool,
    /// How often it was asked for: an answer to an earlier question may come after a later one's.
    turn: usize,
    drives: HashMap<String, drive_list::Drive>,
    /// What the departments are called, once that is known.
    departments: Option<HashMap<String, String>>,
}

/// Who has a shared drive.
#[derive(Debug, PartialEq)]
enum Who {
    /// Everybody in the organization.
    Members,
    /// Whoever is in this department or in one below it.
    Department(String),
    Departments,
    /// So many people, who were invited.
    People(i64),
}

impl Roster {
    fn who(&self, id: &str) -> Option<Who> {
        let drive = self.drives.get(id)?;
        let rules = drive.governance.as_ref();
        // Those who have it by being in the organization are not in the count: it says nothing about such a drive.
        match rules.map(|rules| &*rules.default_audience) {
            Some("members") => Some(Who::Members),
            Some("departments") => {
                let names = self.departments.as_ref()?;
                let name = match rules?.default_department_ids.as_slice() {
                    [one] => names.get(one),
                    _ => None,
                };
                Some(name.map_or(Who::Departments, |name| Who::Department(name.clone())))
            }
            _ => drive.member_count.map(Who::People),
        }
    }

    /// Whether a shared drive takes files that somebody has to approve first.
    fn takes_published(&self) -> bool {
        let mut rules = self
            .drives
            .values()
            .filter_map(|drive| drive.governance.as_ref());
        rules.any(|rules| rules.publish_approval.enabled)
    }
}

impl Drive {
    /// Reads who has the shared drives that are listed now. How many people that is takes the workspace longer, and is
    /// asked for only where it is shown.
    pub fn keep_roster(&mut self, again: bool, cx: &mut Context<Self>) {
        let counted = self.place == Place::Drives || self.folder().is_some_and(File::is_drive);
        let Some(files) = self.files() else {
            return;
        };
        let drives = files.all().iter();
        let drives = drives.filter(|file| file.is_drive() && !files.in_trash(&file.id));
        let mut of: Vec<_> = drives.map(|file| file.id.clone()).collect();
        of.sort_unstable();
        let known = self.roster.of == of && (self.roster.counted || !counted);
        if known && !again {
            return;
        }
        if of.is_empty() {
            let turn = self.roster.turn + 1;
            self.roster = Roster {
                turn,
                ..Roster::default()
            };
            return;
        }
        (self.roster.of, self.roster.counted) = (of, counted);
        self.roster.turn += 1;
        let turn = self.roster.turn;
        let input = DriveListInput {
            include_member_counts: Some(counted),
        };
        let name = if counted { "counted" } else { "" };
        cx.read::<DriveList>(name, input, move |this, answer, cx| {
            // What is there stays when the workspace does not answer.
            if let (Ok(drives), true) = (answer, this.roster.turn == turn) {
                this.take_roster(drives, cx);
            }
        });
    }

    fn take_roster(&mut self, drives: Vec<drive_list::Drive>, cx: &mut Context<Self>) {
        let of_departments = |drive: &drive_list::Drive| {
            let rules = drive.governance.as_ref();
            rules.is_some_and(|rules| rules.default_audience == "departments")
        };
        let names = self.roster.counted && drives.iter().any(of_departments);
        let drives = drives.into_iter().map(|drive| (drive.id.clone(), drive));
        self.roster.drives = drives.collect();
        cx.notify();
        if !names {
            return;
        }
        let input = DepartmentListInput::default();
        cx.read::<DepartmentList>("", input, |this, answer, _| match answer {
            Ok(all) => {
                let names = all.departments.into_iter().map(|one| (one.id, one.name));
                this.roster.departments = Some(names.collect());
            }
            // A drive then says that it is for departments, without which.
            Err(_) => {
                this.roster.departments.get_or_insert_default();
            }
        });
    }

    /// Who has a shared drive, in words. None until the workspace has said it.
    pub fn members_of(&self, drive: &File, cx: &App) -> Option<SharedString> {
        let words = match self.roster.who(&drive.id)? {
            Who::Members => cx.text("drive.teamDrives.governance.audience.members"),
            Who::Department(name) => cx.text_with(
                "drive.teamDrives.departmentTree",
                &[("name", name.as_str().into())],
            ),
            Who::Departments => cx.text("drive.teamDrives.governance.audience.departments"),
            Who::People(count) => {
                cx.text_with("drive.teamDrives.peopleCount", &[("count", count.into())])
            }
        };
        Some(words)
    }

    /// Whether there is a shared drive that files can be published into.
    pub fn can_publish(&self) -> bool {
        self.roster.takes_published()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn drive(id: &str, audience: &str, departments: &[&str], publishes: bool) -> drive_list::Drive {
        let approval = |more: serde_json::Value| {
            let mut all = json!({
                "approverSource": "drive_managers", "requiredApprovals": 1, "approverUserIds": [],
                "allowCrossDepartmentRequests": false, "allowCrossOrganizationRequests": false,
                "lockOnPublish": false,
            });
            let more = more.as_object().unwrap().clone();
            all.as_object_mut().unwrap().extend(more);
            all
        };
        let given = json!({
            "id": id, "name": id, "settingsVersion": 1, "memberCount": 2, "locks": {},
            "settings": {
                "allowGuests": false, "allowNonMembers": false, "allowViewerCopies": false,
                "creatorsManage": false,
            },
            "governance": {
                "defaultAudience": audience, "defaultAudienceRole": "viewer",
                "defaultDepartmentIds": departments,
                "accessApproval": approval(json!({})),
                "publishApproval": approval(json!({ "enabled": publishes })),
            },
        });
        serde_json::from_value(given).unwrap()
    }
    fn roster(drives: Vec<drive_list::Drive>) -> Roster {
        let names = [("sales", "Sales"), ("care", "Customer care")];
        let names = names.map(|(id, name)| (id.to_owned(), name.to_owned()));
        Roster {
            drives: drives
                .into_iter()
                .map(|one| (one.id.clone(), one))
                .collect(),
            departments: Some(names.into()),
            ..Roster::default()
        }
    }

    #[test]
    fn only_a_drive_of_invited_people_says_how_many_they_are() {
        let mut roster = roster(vec![
            drive("invited", "none", &[], false),
            drive("all", "members", &[], false),
            drive("one", "departments", &["sales"], false),
            drive("two", "departments", &["sales", "care"], false),
            drive("gone", "departments", &["closed"], false),
        ]);
        assert_eq!(roster.who("invited"), Some(Who::People(2)));
        assert_eq!(roster.who("all"), Some(Who::Members));
        assert_eq!(roster.who("one"), Some(Who::Department("Sales".into())));
        assert_eq!(roster.who("two"), Some(Who::Departments));
        assert_eq!(roster.who("gone"), Some(Who::Departments));
        assert_eq!(roster.who("another"), None);
        // Until the departments have names, nothing is said that would change a moment later.
        roster.departments = None;
        assert_eq!(roster.who("one"), None);
        assert_eq!(roster.who("all"), Some(Who::Members));
        // It was read without the counts.
        roster.drives.get_mut("invited").unwrap().member_count = None;
        assert_eq!(roster.who("invited"), None);
    }

    #[test]
    fn files_are_published_where_one_drive_takes_them() {
        assert!(!roster(vec![]).takes_published());
        let closed = || drive("closed", "none", &[], false);
        assert!(!roster(vec![closed()]).takes_published());
        let open = drive("open", "members", &[], true);
        assert!(roster(vec![closed(), open]).takes_published());
    }
}
