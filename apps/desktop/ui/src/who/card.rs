//! What is known of somebody: what the place that names them has, or what the workspace answers.

use crate::{
    Language,
    parts::Avatar,
    people::{self, Face, Owner, Somebody, agent, cover, person},
    texts::Given,
};
use gpui::{AnyElement, App, IntoElement, SharedString};
use ows_api::{Value, contacts::addressbook_resolve::Entry, organization::people_get::PeopleItem};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Person,
    Group,
    Agent,
    Label,
}
impl Kind {
    fn of(kind: &str) -> Self {
        match kind {
            "group" => Self::Group,
            "agent" => Self::Agent,
            "label" => Self::Label,
            _ => Self::Person,
        }
    }
}

/// Somebody with a name, as the manager of a person or a group they are in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub id: String,
    pub name: String,
}

/// Somebody in a group, or a group in it with its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub picture: Option<String>,
    pub guest: bool,
    pub count: i64,
    pub members: Vec<Member>,
}
impl Member {
    fn read(value: &Value) -> Self {
        let text = |name: &str| value[name].as_str().map(str::to_owned);
        Self {
            kind: Kind::of(value["kind"].as_str().unwrap_or_default()),
            id: text("id").unwrap_or_default(),
            name: text("name").unwrap_or_default(),
            picture: text("picture"),
            guest: value["guest"] == true,
            count: value["memberCount"].as_i64().unwrap_or_default(),
            members: Self::all(value["members"].as_array().map(Vec::as_slice)),
        }
    }
    fn all(values: Option<&[Value]>) -> Vec<Self> {
        values.unwrap_or_default().iter().map(Self::read).collect()
    }
    pub(super) fn card(&self) -> Card {
        Card {
            kind: self.kind,
            id: self.id.clone(),
            name: self.name.clone(),
            picture: self.picture.clone(),
            members: self.members.clone(),
            ..Card::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub picture: Option<String>,
    pub face: Option<Face>,
    /// Where they are known from: `directory`, `contact`, `other`, `external`, `group`, `agent` or `label`. A place
    /// that names somebody does not say it.
    pub source: Option<String>,
    pub contact: Option<String>,
    pub in_contacts: bool,
    pub reading: Option<String>,
    pub title: Option<String>,
    pub bio: Option<String>,
    pub company: Option<String>,
    pub organization: Option<String>,
    pub phone: Option<String>,
    pub department: Option<String>,
    pub department_path: Option<String>,
    pub manager: Option<Link>,
    pub reports: i64,
    pub groups: Vec<Link>,
    pub zone: Option<String>,
    pub guest: bool,
    /// `active`, `departed` or `erased`.
    pub state: Option<String>,
    pub departed_at: Option<i64>,
    /// Whose agent it is.
    pub of: Option<Link>,
    pub of_state: Option<String>,
    pub of_picture: Option<String>,
    pub organization_agent: bool,
    pub count: i64,
    pub description: Option<String>,
    /// For the group that the workspace keeps for a department: whether the departments under it belong to it.
    pub department_group: Option<bool>,
    pub hides_members: bool,
    pub members: Vec<Member>,
    pub more_members: bool,
    pub administers: bool,
}

macro_rules! read {
    ($from:expr) => {{
        let from = $from;
        Card {
            kind: Kind::of(&from.kind),
            id: from.id,
            name: from.name,
            email: some(from.email),
            picture: some(from.picture),
            face: from.face.map(|face| Face {
                shape: face.shape,
                color: face.color,
                eyes: face.eyes,
            }),
            reading: some(from.reading),
            title: some(from.title),
            bio: some(from.bio),
            organization: some(from.organization_name),
            phone: some(from.phone),
            department: from.department_id,
            department_path: some(from.department_path),
            manager: from.manager.map(|one| Link {
                id: one.id,
                name: one.name,
            }),
            reports: from.direct_report_count.unwrap_or_default(),
            groups: from
                .groups
                .into_iter()
                .flatten()
                .map(|one| Link {
                    id: one.id,
                    name: one.name,
                })
                .collect(),
            zone: from.time_zone,
            guest: from.guest == Some(true),
            state: from.member_state,
            departed_at: from.departed_at.map(|at| at as i64),
            of: from.of.map(|id| Link {
                id,
                name: from.of_name.unwrap_or_default(),
            }),
            of_state: from.of_state,
            of_picture: from.of_picture,
            organization_agent: from.organization_agent == Some(true),
            description: some(from.description),
            department_group: from
                .include_descendants
                .filter(|_| from.group_kind.as_deref() == Some("department")),
            hides_members: from.members_visible == Some(false),
            more_members: from.members_more == Some(true),
            administers: from.administers == Some(true),
            ..Card::default()
        }
    }};
}
fn some(text: Option<String>) -> Option<String> {
    let text = text.map(|text| text.trim().to_owned());
    text.filter(|text| !text.is_empty())
}

impl From<Entry> for Card {
    fn from(mut from: Entry) -> Self {
        let phones = from.phones.take().into_iter().flatten();
        let first = phones.map(|phone| phone.value).next();
        from.phone = some(from.phone).or(first);
        let own = Self {
            source: Some(from.source.clone()),
            contact: from.contact_id.clone(),
            in_contacts: from.in_personal_contacts == Some(true),
            company: some(from.company.clone()),
            count: from.member_count.unwrap_or_default(),
            members: Member::all(from.members.as_deref()),
            ..Self::default()
        };
        let Self {
            source,
            contact,
            in_contacts,
            company,
            count,
            members,
            ..
        } = own;
        Self {
            source,
            contact,
            in_contacts,
            company,
            count,
            members,
            ..read!(from)
        }
    }
}
impl From<PeopleItem> for Card {
    fn from(from: PeopleItem) -> Self {
        let source = match from.kind.as_str() {
            "group" => "group",
            "agent" => "agent",
            _ => "directory",
        };
        let members = from.members.iter().flatten().map(|one| Member {
            kind: Kind::of(&one.kind),
            id: one.id.clone(),
            name: one.name.clone(),
            picture: one.picture.clone(),
            guest: one.guest == Some(true),
            count: one.member_count.unwrap_or_default() as i64,
            members: Member::all(one.members.as_deref()),
        });
        let (count, members) = (from.member_count, members.collect());
        Self {
            source: Some(source.into()),
            count: count.unwrap_or_default() as i64,
            members,
            ..read!(from)
        }
    }
}

impl Card {
    /// What it is read by: who has no id is known by an address.
    pub(super) fn asks(&self) -> Option<&str> {
        if people::meeting_visitor(&self.id) {
            return None;
        }
        let id = Some(self.id.as_str()).filter(|id| !id.is_empty());
        id.or(self.email.as_deref())
    }
    /// What tells it from another one. A name alone is enough to show.
    pub(super) fn key(&self) -> Option<&str> {
        let name = Some(self.name.as_ref()).filter(|name: &&str| !name.is_empty());
        self.asks().or(name)
    }
    /// Somebody, as a place that names them knows them.
    pub fn person(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }
    pub fn group(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            kind: Kind::Group,
            ..Self::person(id, name)
        }
    }
    pub fn agent(id: impl Into<String>, name: impl Into<String>, face: Option<Face>) -> Self {
        Self {
            kind: Kind::Agent,
            face,
            ..Self::person(id, name)
        }
    }
    pub fn picture(mut self, picture: Option<String>) -> Self {
        self.picture = some(picture);
        self
    }
    pub fn email(mut self, email: Option<String>) -> Self {
        self.email = some(email);
        self
    }
    /// Whose agent it is, for one that the directory may not show.
    pub fn of(mut self, id: impl Into<String>, name: impl Into<String>) -> Self {
        self.of = Some(Link {
            id: id.into(),
            name: name.into(),
        });
        self
    }

    pub fn departed(&self) -> bool {
        self.kind == Kind::Person && self.state.as_deref() == Some("departed")
    }
    pub fn erased(&self) -> bool {
        self.kind == Kind::Person && self.state.as_deref() == Some("erased")
    }
    /// They left, or their account is gone: nobody writes to them any more.
    pub fn former(&self) -> bool {
        self.departed() || self.erased()
    }
    /// Whether they are somebody of the organization, and not only in an address book.
    pub fn in_directory(&self) -> bool {
        self.kind == Kind::Person && self.source.as_deref() == Some("directory")
    }

    /// What they are called. The group of a department has the server's own words behind the department's name.
    pub fn called(&self, language: Language) -> SharedString {
        if self.erased() && (self.name.trim().is_empty() || self.name == "Former user") {
            return language.text("ui.who.deleted");
        }
        let group = self.department_group.map(|below| match below {
            true => (" and below", "ui.who.departmentSubtree"),
            false => (" (direct only)", "ui.who.departmentDirect"),
        });
        let named = group.and_then(|(suffix, id)| Some((self.name.strip_suffix(suffix)?, id)));
        match named {
            Some((department, id)) => language.text_with(id, &[("department", department.into())]),
            None => self.name.clone().into(),
        }
    }
    /// What a group is for, with the server's words for a department's in the reader's language.
    pub fn about(&self, language: Language) -> Option<SharedString> {
        let text = self.description.clone()?;
        let path = self.department_group.and_then(|below| {
            let (begins, ends, id) = match below {
                true => (
                    "Automatic department group for ",
                    " and sub-departments.",
                    "ui.who.subtreeDescription",
                ),
                false => (
                    "Automatic department group for direct members of ",
                    ".",
                    "ui.who.directDescription",
                ),
            };
            Some((text.strip_prefix(begins)?.strip_suffix(ends)?, id))
        });
        Some(match path {
            Some((path, id)) => language.text_with(id, &[("path", path.into())]),
            None => text.into(),
        })
    }
    /// What they do. Where they wrote more about it themselves, as `Engineer · Mobile`, that.
    pub fn role(&self) -> Option<&str> {
        let title = self.title.as_deref().filter(|_| !self.erased())?;
        let said = self.bio.as_deref().filter(|bio| {
            bio.strip_prefix(title)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(" \u{b7} "))
        });
        Some(said.unwrap_or(title))
    }
    /// What they say of themselves, where it does not stand beside the name already.
    pub fn motto(&self) -> Option<&str> {
        let bio = self.bio.as_deref().filter(|_| !self.erased())?;
        (self.role() != Some(bio)).then_some(bio)
    }
    /// Their groups. A department has one that the department itself stands for already.
    pub fn own_groups(&self) -> impl Iterator<Item = &Link> {
        let shown = self.in_directory() && !self.former();
        let groups = self.groups.iter().filter(move |_| shown);
        groups.filter(|group| !group.id.starts_with("dept-group:"))
    }

    /// For whom the agent speaks.
    fn owner(&self) -> Option<Owner> {
        if self.organization_agent {
            return Some(Owner::Organization);
        }
        let of = self.of.as_ref()?;
        let owner = Owner::person(&of.id, &of.name);
        Some(owner.with(self.of_picture.clone(), self.of_state.clone()))
    }
    /// The face alone. An agent's holds still in a list.
    pub fn face(&self, size: f32, cx: &App) -> AnyElement {
        self.drawn_face(size, false, cx)
    }
    pub(super) fn drawn_face(&self, size: f32, lives: bool, cx: &App) -> AnyElement {
        let plain = |avatar: Avatar| avatar.plain().into_any_element();
        match self.kind {
            Kind::Agent => {
                let face = self.face.clone();
                let face = agent(&self.id, self.name.clone(), face, "idle", size);
                let face = if lives { face } else { face.still() };
                plain(face.owned(self.owner()))
            }
            Kind::Group | Kind::Label => {
                let mut people = vec![];
                collect(&self.members, &mut people);
                cover(&self.name, self.picture.as_deref(), &people, size, cx)
            }
            Kind::Person => plain(person(
                &self.id,
                self.name.clone(),
                self.picture.clone(),
                size,
                cx,
            )),
        }
    }
}

/// The people of a group, and then those of the groups in it: as many as a picture of them holds.
fn collect(members: &[Member], people: &mut Vec<Somebody>) {
    for member in members {
        if people.len() >= people::TOGETHER_MOST {
            return;
        }
        match member.kind {
            Kind::Person if people.iter().all(|one| one.id != member.id) => people.push(Somebody {
                id: member.id.clone(),
                name: member.name.clone(),
                picture: member.picture.clone(),
                gone: false,
            }),
            Kind::Group => collect(&member.members, people),
            _ => {}
        }
    }
}

/// The words of a text before and after the one thing it is given.
pub(super) fn around(language: Language, id: &str, name: &str) -> (String, String) {
    const PLACE: &str = "\u{1}";
    let text = language.text_with(id, &[(name, Given::from(PLACE))]);
    let (before, after) = text.split_once(PLACE).unwrap_or((&text, ""));
    (before.to_owned(), after.to_owned())
}
/// What a line such as `Department: Engineering` says of what stands behind it.
pub(super) fn label(language: Language, id: &str, name: &str) -> SharedString {
    let (before, after) = around(language, id, name);
    format!("{before}{after}").trim().to_owned().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meeting_visitor_is_known_only_by_name() {
        let visitor = Card::person("meet-visitor:seat", "Jordan");
        assert_eq!(visitor.asks(), None);
        assert_eq!(visitor.key(), Some("Jordan"));
        assert_eq!(Card::person("member", "Jordan").asks(), Some("member"));
    }

    #[test]
    fn what_they_do_is_said_once() {
        let card = |title: &str, bio: &str| Card {
            title: some(Some(title.into())),
            bio: some(Some(bio.into())),
            ..Card::person("ada", "Ada")
        };
        let said = |card: &Card| {
            let own = |text: Option<&str>| text.map(str::to_owned);
            (own(card.role()), own(card.motto()))
        };
        let longer = "Engineer \u{b7} Mobile";
        assert_eq!(
            said(&card("Engineer", longer)),
            (Some(longer.into()), None),
            "their own words say more"
        );
        assert_eq!(
            said(&card("Engineer", "Engineer")),
            (Some("Engineer".into()), None)
        );
        assert_eq!(
            said(&card("Engineer", "Engineering is fun")),
            (Some("Engineer".into()), Some("Engineering is fun".into()))
        );
        assert_eq!(said(&card("", "Hello")), (None, Some("Hello".into())));
        let erased = Card {
            state: Some("erased".into()),
            ..card("Engineer", "Hello")
        };
        assert_eq!(said(&erased), (None, None));
    }

    #[test]
    fn a_departments_group_is_called_in_the_readers_words() {
        let group = |name: &str, below: Option<bool>| Card {
            department_group: below,
            ..Card::group("g", name)
        };
        let called = |card: &Card| card.called(Language::Chinese).to_string();
        assert_eq!(
            called(&group("Sales and below", Some(true))),
            "Sales\u{ff08}\u{542b}\u{4e0b}\u{7ea7}\u{90e8}\u{95e8}\u{ff09}"
        );
        // A group that somebody named so keeps its name.
        assert_eq!(called(&group("Sales and below", None)), "Sales and below");
        let about = Card {
            description: Some(
                "Automatic department group for direct members of /Sales/East.".into(),
            ),
            ..group("East (direct only)", Some(false))
        };
        let about = about.about(Language::Chinese).unwrap().to_string();
        assert!(!about.contains("Automatic") && about.contains("/Sales/East"));
    }

    #[test]
    fn a_line_has_its_label_apart() {
        for (language, says) in [
            (Language::English, "Department:"),
            (Language::Chinese, "\u{90e8}\u{95e8}\u{ff1a}"),
        ] {
            let label = label(language, "ui.who.department", "department");
            assert_eq!(label.as_ref(), says);
        }
    }

    #[test]
    fn a_group_shows_the_people_of_the_groups_in_it() {
        let one = |id: &str| Member {
            id: id.into(),
            ..Member::default()
        };
        let inner = Member {
            kind: Kind::Group,
            members: vec![one("ada"), one("alan")],
            ..one("inner")
        };
        let mut people = vec![];
        collect(&[one("ada"), inner, one("grace")], &mut people);
        let ids: Vec<_> = people.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(ids, ["ada", "alan", "grace"]);
    }
}
