//! Who is offered for what is typed, out of what the address book, the organization and Chat answer.

use crate::access::{DEPARTMENT, ORGANIZATION_ROLE};
use gpui::{AnyElement, App, IntoElement};
use ows_api::{
    chat::recipient_search::Result as Recipient,
    contacts::{addressbook_resolve::Entry, addressbook_search::Result as Found},
    organization::{department_list::Department, role_list::Role},
};
use ows_ui::{
    Words,
    people::{Somebody, cover},
    pick::group_name,
    who::Card,
};
use std::collections::{HashMap, HashSet};

/// At most so many are offered under the field for new people, and so many departments and roles among them.
const MOST: usize = 10;
const MOST_OF_A_KIND: usize = 4;
pub const CHAT: &str = "conversation";

/// Somebody or something that may be chosen: a person as `user`, a group, a department, a role of the organization, or
/// a conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub picture: Option<String>,
    /// Who is in a conversation, for its picture.
    pub people: Vec<Somebody>,
    pub external: bool,
}
impl Pick {
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind, self.id)
    }
    pub fn person(id: impl Into<String>, name: impl Into<String>, email: Option<String>) -> Self {
        Self {
            kind: "user".into(),
            id: id.into(),
            name: name.into(),
            email,
            ..Self::default()
        }
    }
    pub fn is_person(&self) -> bool {
        self.kind == "user"
    }
    pub fn card(&self) -> Option<Card> {
        self.is_person().then(|| {
            Card::person(&self.id, &self.name)
                .picture(self.picture.clone())
                .email(self.email.clone())
        })
    }
    pub fn face(&self, size: f32, cx: &App) -> AnyElement {
        match (self.card(), self.kind.as_str()) {
            (Some(card), _) => super::look::face(&card, size, cx),
            (_, CHAT) => cover(&self.name, self.picture.as_deref(), &self.people, size, cx),
            (_, ORGANIZATION_ROLE) => {
                super::look::sign("admin_panel_settings", size, cx).into_any_element()
            }
            _ => super::look::sign("group", size, cx).into_any_element(),
        }
    }
}

/// A line of the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub pick: Pick,
    /// Where it was found, which its badge says.
    pub source: String,
    pub under: Option<String>,
    /// The members a label of contacts stands for.
    pub members: Vec<String>,
    /// A contact who is no member: they have to be invited first.
    pub outsider: bool,
    /// Why it cannot be chosen.
    pub refused: Option<String>,
    /// The department it is, and whether without those below it, where one may choose.
    pub direct: Option<(String, bool)>,
}

/// What was found for the field for new people, with the members behind the addresses of contacts.
#[derive(Clone, Debug, Default)]
pub struct Book {
    pub found: Vec<Found>,
    pub members: HashMap<String, Entry>,
}
/// What the organization has beside its people.
#[derive(Clone, Debug, Default)]
pub struct Organization {
    pub departments: Vec<Department>,
    pub roles: Vec<Role>,
}

/// Those who are offered for `typed`. `without` has the keys of who has the file or is chosen, `direct` the departments
/// that are to be taken without those below them.
pub fn offers(
    typed: &str,
    book: &Book,
    organization: &Organization,
    without: &HashSet<String>,
    direct: &[String],
    cx: &App,
) -> Vec<Line> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut lines = vec![];
    for found in departments(&book.found, direct) {
        let (found, choice) = found;
        lines.extend(line(found, choice, book, without, &mut seen, cx));
    }
    with_organization(lines, typed, organization, without)
}
/// Puts the roles behind the people, and the departments last. All of those have room.
fn with_organization(
    people: Vec<Line>,
    typed: &str,
    organization: &Organization,
    without: &HashSet<String>,
) -> Vec<Line> {
    let typed = typed.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&typed);
    let of = |kind: &str, id: &str, name: &str, source: &str| Line {
        pick: Pick {
            kind: kind.into(),
            id: id.into(),
            name: name.into(),
            ..Pick::default()
        },
        source: source.into(),
        ..Line::default()
    };
    let roles = organization.roles.iter();
    let roles = roles
        .filter(|role| has(&role.name) || has(&role.description))
        .map(|role| of(ORGANIZATION_ROLE, &role.id, &role.name, "role"))
        .filter(|line| !without.contains(&line.pick.key()))
        .take(MOST_OF_A_KIND);
    let departments = organization.departments.iter();
    let departments: Vec<_> = departments
        .filter(|one| has(path(one)))
        .map(|one| of(DEPARTMENT, &one.id, path(one), "department"))
        .filter(|line| !without.contains(&line.pick.key()))
        .take(MOST_OF_A_KIND)
        .collect();
    let mut lines = people;
    lines.extend(roles);
    lines.truncate(MOST - departments.len());
    lines.extend(departments);
    lines
}
pub fn path(department: &Department) -> &str {
    let path = department.display_path.as_deref();
    path.unwrap_or(&department.name)
}

/// A department is two groups, with those below it and without. Where both may be chosen it is offered once.
fn departments<'a>(
    all: &'a [Found],
    direct: &[String],
) -> Vec<(&'a Found, Option<(String, bool)>)> {
    let part = |found: &'a Found| {
        let id = found.id.strip_prefix("dept-group:")?;
        let (id, depth) = id.split_once(':')?;
        matches!(depth, "direct" | "subtree").then_some((id, depth == "direct"))
    };
    let has = |id: &str, alone: bool| all.iter().find(|one| part(one) == Some((id, alone)));
    let mut lines = vec![];
    for found in all {
        let pair =
            part(found).and_then(|(id, alone)| Some((id, alone, has(id, true)?, has(id, false)?)));
        match pair {
            None => lines.push((found, None)),
            // It stands where the other does.
            Some((_, true, ..)) => {}
            Some((id, false, only, whole)) => {
                let chosen = direct.iter().any(|one| one == id);
                let shown = if chosen { only } else { whole };
                lines.push((shown, Some((id.to_owned(), chosen))));
            }
        }
    }
    lines
}

fn line(
    found: &Found,
    direct: Option<(String, bool)>,
    book: &Book,
    without: &HashSet<String>,
    seen: &mut HashSet<String>,
    cx: &App,
) -> Option<Line> {
    let person = |id: &str, name: &str, email: Option<String>, picture: Option<String>| Pick {
        picture,
        ..Pick::person(id, name, email)
    };
    let mut line = Line {
        source: found.source.clone(),
        direct,
        ..Line::default()
    };
    match (found.kind.as_str(), found.source.as_str()) {
        ("person", "directory") => {
            let picture = found.picture.clone();
            line.pick = person(&found.id, &found.name, found.email.clone(), picture);
        }
        ("person", "contact" | "other" | "external") => {
            let more = found.emails.iter().flatten();
            let emails: Vec<_> = found.email.iter().chain(more).collect();
            let member = emails
                .iter()
                .find_map(|email| book.members.get(&plain(email)));
            let email = emails.first().map(|email| email.to_string());
            line.pick = match member {
                Some(member) => {
                    let name = Some(&member.name).filter(|name| !name.is_empty());
                    let email = member.email.clone().or(email);
                    let picture = member.picture.clone();
                    person(&member.id, name.unwrap_or(&found.name), email, picture)
                }
                None => person(&found.id, &found.name, email, found.picture.clone()),
            };
            line.outsider = member.is_none();
        }
        ("group", _) => {
            line.source = "group".into();
            line.pick = Pick {
                kind: "group".into(),
                id: found.id.clone(),
                name: group_name(&found.id, &found.name, cx),
                email: found.email.clone(),
                ..Pick::default()
            };
        }
        ("label", _) => {
            let members = found.member_user_ids.iter().flatten();
            let members = members.filter(|id| !without.contains(&format!("user:{id}")));
            line.members = members.cloned().collect();
            if line.members.is_empty() {
                return None;
            }
            let count = [("count", (line.members.len() as i64).into())];
            line.under = Some(cx.text_with("ui.who.contacts", &count).to_string());
            line.pick = Pick {
                kind: "label".into(),
                id: found.id.clone(),
                name: found.name.clone(),
                ..Pick::default()
            };
            return Some(line);
        }
        _ => return None,
    }
    let key = line.pick.key();
    if !line.outsider && (without.contains(&key) || !seen.insert(key)) {
        return None;
    }
    line.under = line.pick.email.clone();
    Some(line)
}
/// An address as it is compared.
pub fn plain(address: &str) -> String {
    address.trim().to_lowercase()
}

/// What Chat found for a message.
pub fn recipient(found: Recipient, cx: &App) -> Option<Line> {
    let id = found.id.clone()?;
    let under = match found.kind.as_str() {
        "member" => {
            let guest = found.external == Some(true);
            let guest = guest.then(|| cx.text("ui.who.guest").to_string());
            let parts: Vec<_> = found.detail.clone().into_iter().chain(guest).collect();
            parts.join(" \u{b7} ")
        }
        "conversation" => {
            let count = [("count", found.member_count.unwrap_or_default().into())];
            let is_space = found.conversation_kind.as_deref() == Some("space");
            let id = if is_space {
                "drive.share.send.space"
            } else {
                "drive.share.send.group"
            };
            cx.text_with(id, &count).to_string()
        }
        _ => return None,
    };
    let refused = found.unavailable.map(|refused| match refused.why.as_str() {
        "encrypted" => cx.text("drive.share.send.encrypted").to_string(),
        _ => refused.reason,
    });
    let people = found.avatar_people.into_iter().flatten();
    Some(Line {
        pick: Pick {
            kind: if found.kind == "member" { "user" } else { CHAT }.into(),
            id,
            name: found.name,
            email: None,
            picture: found.picture,
            people: people
                .map(|one| Somebody {
                    id: one.id,
                    name: one.name,
                    picture: one.picture,
                    gone: false,
                })
                .collect(),
            external: found.external == Some(true),
        },
        under: refused
            .clone()
            .or(Some(under))
            .filter(|under| !under.is_empty()),
        refused,
        ..Line::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(kind: &str, source: &str, id: &str) -> Found {
        Found {
            kind: kind.into(),
            source: source.into(),
            id: id.into(),
            name: id.into(),
            ..Found::default()
        }
    }
    fn person(id: &str) -> Line {
        Line {
            pick: Pick::person(id, id, None),
            ..Line::default()
        }
    }

    #[test]
    fn a_department_is_offered_once_where_it_is_two_groups() {
        let all = [
            found("group", "group", "dept-group:a:direct"),
            found("group", "group", "crew"),
            found("group", "group", "dept-group:a:subtree"),
            found("group", "group", "dept-group:b:direct"),
        ];
        let ids = |direct: &[String]| {
            let lines = departments(&all, direct);
            let ids = lines
                .iter()
                .map(|(one, choice)| (one.id.clone(), choice.is_some()));
            ids.collect::<Vec<_>>()
        };
        let line = |id: &str, choice: bool| (id.to_owned(), choice);
        let b = line("dept-group:b:direct", false);
        let crew = line("crew", false);
        let whole = line("dept-group:a:subtree", true);
        assert_eq!(ids(&[]), [crew.clone(), whole, b.clone()]);
        let only = line("dept-group:a:direct", true);
        assert_eq!(ids(&["a".to_owned()]), [crew, only, b]);
    }

    #[test]
    fn departments_always_have_room_and_who_has_the_file_is_left_out() {
        let department = |id: &str, path: &str| Department {
            id: id.into(),
            name: id.into(),
            display_path: Some(path.into()),
            ..Department::default()
        };
        let role = |id: &str| Role {
            id: id.into(),
            name: format!("Engineering {id}"),
            ..Role::default()
        };
        let organization = Organization {
            departments: vec![
                department("one", "/Engineering"),
                department("two", "/Sales"),
                department("three", "/Engineering/Platform"),
            ],
            roles: vec![role("lead"), role("head")],
        };
        let without = HashSet::from([format!("{ORGANIZATION_ROLE}:head")]);
        let people = (0..12).map(|at| person(&at.to_string())).collect();
        let lines = with_organization(people, " engin", &organization, &without);
        assert_eq!(lines.len(), 10);
        let last: Vec<_> = lines[8..].iter().map(|line| &line.pick.name).collect();
        assert_eq!(last, ["/Engineering", "/Engineering/Platform"]);
        let few = with_organization(vec![person("a")], "ENGIN", &organization, &without);
        let sources: Vec<_> = few.iter().map(|line| line.source.as_str()).collect();
        assert_eq!(sources, ["", "role", "department", "department"]);
    }
}
