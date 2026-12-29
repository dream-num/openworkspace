//! What those are called who have a file, as far as the person may see them.

use crate::{
    access::{AUDIENCE, Access, CONVERSATION, DEPARTMENT, ORGANIZATION_ROLE, Subject},
    file::File,
};
use gpui::{App, SharedString};
use ows_api::{
    chat::{ConversationList, ConversationListInput},
    contacts::{AddressbookResolve, AddressbookResolveInput, addressbook_resolve::Entry},
    organization::{
        DepartmentList, DepartmentListInput, audience_list::Audience, department_list::Department,
        role_list::Role,
    },
};
use ows_client::Api;
use ows_ui::{Words, pick::group_name, who::Card};
use std::collections::{HashMap, HashSet};

/// So many are looked up at once: what the workspace takes.
const AT_ONCE: usize = 100;

#[derive(Default)]
pub struct Names {
    /// People and groups, by their id.
    entries: HashMap<String, Entry>,
    /// A conversation, and what kind it is: a text's id ends with it.
    rooms: HashMap<String, (String, &'static str)>,
    folders: HashMap<String, String>,
    pub departments: Vec<Department>,
    pub roles: Vec<Role>,
    pub audiences: Vec<Audience>,
}

/// Those whose names are still to be found.
#[derive(Default)]
pub struct Unknown {
    entries: Vec<String>,
    rooms: Vec<String>,
    folders: Vec<String>,
}
impl Unknown {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.rooms.is_empty() && self.folders.is_empty()
    }
}

/// Somebody or something that has the file: how it is called, what stands under that, and the card of a person or a
/// group.
pub struct Holder {
    pub name: SharedString,
    pub under: Option<SharedString>,
    pub card: Option<Card>,
}

impl Names {
    pub fn unknown(&self, access: &Access, more: &[String]) -> Unknown {
        let of = |kinds: &'static [&'static str]| {
            let subjects = access.grants.iter().map(|grant| &grant.subject);
            let subjects = subjects.filter(|subject| kinds.contains(&subject.kind.as_str()));
            subjects.map(|subject| subject.id().to_owned())
        };
        let people = [access.owner.clone()].into_iter();
        let people = people.chain(of(&["user", "group"])).chain(more.to_vec());
        let folders = access.grants.iter().filter_map(|one| one.inherited.clone());
        let settings = access.settings.iter().filter_map(|one| one.folder.clone());
        let once = |ids: &mut dyn Iterator<Item = String>, known: &dyn Fn(&str) -> bool| {
            let mut seen = HashSet::new();
            let ids = ids.filter(|id| !id.is_empty() && !known(id) && seen.insert(id.clone()));
            ids.collect::<Vec<_>>()
        };
        Unknown {
            entries: once(&mut { people }, &|id| self.entries.contains_key(id)),
            rooms: once(&mut of(&[CONVERSATION]), &|id| self.rooms.contains_key(id)),
            folders: once(&mut folders.chain(settings), &|id| {
                self.folders.contains_key(id)
            }),
        }
    }
    /// Asks for them. What the person may not see stays unknown.
    pub fn find(api: &Api, unknown: &Unknown, me: &str) -> Self {
        let mut names = Self::default();
        for ids in unknown.entries.chunks(AT_ONCE) {
            let input = AddressbookResolveInput {
                ids: Some(ids.to_vec()),
                ..Default::default()
            };
            let answer = api.call::<AddressbookResolve>(&input);
            for one in answer.map(|answer| answer.entries).unwrap_or_default() {
                names.entries.insert(one.id.clone(), one);
            }
        }
        if !unknown.rooms.is_empty() {
            let answer = api.call::<DepartmentList>(&DepartmentListInput::default());
            let departments = answer.map(|answer| answer.departments).unwrap_or_default();
            let linked: HashSet<_> = departments
                .into_iter()
                .filter_map(|one| one.chat_space_id)
                .collect();
            for ids in unknown.rooms.chunks(AT_ONCE) {
                let input = ConversationListInput {
                    ids: Some(ids.to_vec()),
                    ..Default::default()
                };
                let answer = api.call::<ConversationList>(&input).unwrap_or_default();
                for room in answer.into_iter().filter_map(|one| one.whole()) {
                    let people = room.people.into_iter().flatten();
                    let people = people.filter(|one| one.id != me).map(|one| one.name);
                    let name = room.name.filter(|name| !name.is_empty());
                    let name = name.unwrap_or_else(|| people.collect::<Vec<_>>().join(", "));
                    let kind = match (linked.contains(&room.id), room.kind.as_deref()) {
                        (true, _) => "department",
                        (_, Some("direct")) => "person",
                        _ => "room",
                    };
                    if !name.is_empty() {
                        names.rooms.insert(room.id, (name, kind));
                    }
                }
            }
        }
        for id in &unknown.folders {
            let folder = api.get::<File>(&format!("/workspace-api/files/{id}"));
            if let Ok(folder) = folder {
                names.folders.insert(id.clone(), folder.name);
            }
        }
        names
    }
    pub fn learn(&mut self, more: Self) {
        self.entries.extend(more.entries);
        self.rooms.extend(more.rooms);
        self.folders.extend(more.folders);
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.get(id)
    }
    pub fn folder(&self, id: &str, cx: &App) -> SharedString {
        match self.folders.get(id) {
            Some(name) => name.clone().into(),
            None => cx.text("drive.share.aFolder"),
        }
    }
    pub fn audience(&self, id: &str, cx: &App) -> SharedString {
        let known = self.audiences.iter().find(|one| one.id == id);
        known.map_or_else(
            || id.to_owned().into(),
            |one| {
                let name = [("name", (&one.name).into())];
                cx.text_with("drive.share.anyoneInAudience", &name)
            },
        )
    }
    pub fn holder(&self, subject: &Subject, cx: &App) -> Holder {
        let id = subject.id();
        let other = |name: SharedString, under: Option<SharedString>| Holder {
            name,
            under,
            card: None,
        };
        match subject.kind.as_str() {
            "user" | "group" => {
                let known = self.entry(id);
                let name = known.map_or(id, |one| &one.name);
                let email = known.and_then(|one| one.email.clone());
                let (name, card) = if subject.kind == "group" {
                    let name = group_name(id, name, cx);
                    (name.clone(), Card::group(id, name))
                } else {
                    let picture = known.and_then(|one| one.picture.clone());
                    (name.to_owned(), Card::person(id, name).picture(picture))
                };
                Holder {
                    name: name.into(),
                    under: email.clone().map(Into::into),
                    card: Some(card.email(email)),
                }
            }
            DEPARTMENT => {
                let known = self.departments.iter().find(|one| one.id == id);
                let name = known.map_or(id, super::found::path).to_owned();
                other(name.into(), Some(cx.text("drive.share.departmentAccess")))
            }
            ORGANIZATION_ROLE => {
                let known = self.roles.iter().find(|one| one.id == id);
                let name = known.map_or(id, |one| &one.name).to_owned();
                other(name.into(), Some(cx.text("drive.share.source.role")))
            }
            CONVERSATION => match self.rooms.get(id) {
                Some((name, kind)) => {
                    let kind = cx.text(&format!("drive.share.send.{kind}"));
                    other(name.clone().into(), Some(kind))
                }
                None => {
                    let count = id.chars().count();
                    let last: String = id.chars().skip(count.saturating_sub(6)).collect();
                    let last = [("id", last.into())];
                    other(cx.text_with("drive.share.send.unknownChat", &last), None)
                }
            },
            AUDIENCE => other(self.audience(id, cx), None),
            _ => other(cx.text("drive.share.moduleSubject"), None),
        }
    }
}
