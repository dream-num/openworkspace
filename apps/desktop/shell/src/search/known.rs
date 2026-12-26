//! What the client knows of the workspace before it asks: the conversations and the files of the person. It names
//! where something is, tells where the person was, and answers at once.

use super::line::{Face, Line, Someone};
use ows_api::{
    OrId,
    chat::{ConversationList, ConversationListInput, conversation_list::Conversation},
};
use ows_client::{Api, api::Answer};
use ows_ui::{Language, Route, kind, when::Clock};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Room {
    pub id: String,
    /// `direct`, `group`, `space`, `self` or `ephemeral`.
    pub kind: String,
    pub name: String,
    pub about: String,
    pub picture: Option<String>,
    /// Those whose faces stand for it, without the person: for a direct one the other.
    pub people: Vec<Someone>,
    pub active_at: i64,
}

/// A file as the page's list has it. Its other fields are left where they are.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Doc {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<String>,
    pub drive_id: Option<String>,
    pub modified_at: f64,
    pub opened_at: Option<f64>,
    pub trashed_at: Option<f64>,
    pub first_day_sample: Option<bool>,
    pub owner: Owner,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Owner {
    pub id: String,
    pub name: String,
    pub me: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Known {
    /// The modules that are on.
    pub modules: HashSet<String>,
    pub rooms: Vec<Room>,
    /// The files that are not in Trash, by their ids.
    pub files: HashMap<String, Doc>,
}

impl Room {
    fn of(room: Conversation, me: &str, language: Language) -> Self {
        let someone = |id: String, name: String, picture| Someone { id, name, picture };
        let all = room.people.unwrap_or_default().into_iter();
        let all = all.map(|one| someone(one.id, one.name, one.picture));
        let others: Vec<_> = all.filter(|one| one.id != me).collect();
        let shown = room.avatar_people.unwrap_or_default().into_iter();
        let shown: Vec<_> = shown
            .map(|one| someone(one.id, one.name, one.picture))
            .collect();
        let named = room.name.filter(|name| !name.is_empty());
        let name = named.unwrap_or_else(|| match others.is_empty() {
            true => language.text("shell.find.room.self").to_string(),
            false => {
                let names: Vec<_> = others.iter().map(|one| one.name.as_str()).collect();
                names.join(", ")
            }
        });
        let kind = room.kind.unwrap_or_default();
        let people = if kind == "direct" || shown.is_empty() {
            others
        } else {
            shown
        };
        Self {
            id: room.id,
            name,
            kind,
            about: super::line::plain(&room.description.unwrap_or_default()),
            picture: room.avatar_url.filter(|picture| !picture.is_empty()),
            people,
            active_at: room.last_activity_at.unwrap_or_default(),
        }
    }
    fn is_of_two(&self) -> bool {
        matches!(self.kind.as_str(), "direct" | "ephemeral")
    }
    pub fn face(&self) -> Face {
        match self.people.first() {
            Some(other) if self.is_of_two() => Face::Person(other.clone()),
            _ => Face::Room(self.picture.clone(), self.people.clone()),
        }
    }
    pub fn line(&self, clock: &Clock) -> Line {
        let kind = match self.kind.as_str() {
            "space" => "shell.find.room.space",
            "group" => "shell.find.room.group",
            _ => "shell.find.room.direct",
        };
        let route = Route::of(["chat", "c", &self.id]);
        let line = Line::at(
            format!("room {}", self.id),
            self.face(),
            self.name.clone(),
            route,
        );
        let line = line.lead([clock.language.text(kind).to_string(), self.about.clone()]);
        let line = if self.is_of_two() {
            line
        } else {
            line.about(self.people.iter().map(|one| one.name.clone()))
        };
        match self.active_at {
            0 => line,
            at => line.when(clock.short(at)),
        }
    }
}

impl Doc {
    /// Whether the workspace put it there for a start, and the person has not touched it.
    fn is_untouched_sample(&self) -> bool {
        self.first_day_sample == Some(true) && self.opened_at == Some(self.modified_at)
    }
    /// What type it is for the filter: an uploaded spreadsheet is a spreadsheet.
    pub fn type_of(&self) -> &str {
        match self.kind.as_str() {
            "folder" | "project" => "folder",
            own => kind::like(kind::of(own, &self.name)),
        }
    }
    pub fn line(&self, known: &Known) -> Line {
        let (key, route) = known.way(&self.kind, &self.id);
        let mark = kind::of(&self.kind, &self.name).to_owned();
        let line = Line::at(key, Face::File(mark), self.name.clone(), route);
        line.lead([self.owner.name.clone(), known.holds(self)])
    }
}

/// Whether files lie in what is of this kind.
pub fn is_folder(kind: &str) -> bool {
    matches!(kind, "folder" | "project")
}

impl Known {
    /// The key and the place of a file. A form, a site and a flow are files as well, under the same id: their apps find
    /// them too, and what is one thing is to be one line, which leads to its app whoever found it.
    pub fn way(&self, kind: &str, id: &str) -> (String, Route) {
        let has = |module: &str| self.modules.contains(module);
        let route = match kind {
            "form" if has("forms") => Route::of(["forms", id]),
            "site" if has("sites") => Route::of(["sites", id]),
            "flow" if has("automation") => Route::of(["flows", "f", id]),
            _ if is_folder(kind) => return (format!("file {id}"), Route::of(["folder", id])),
            _ => return (format!("file {id}"), Route::of(["file", id])),
        };
        (format!("{kind} {id}"), route)
    }
    /// What a file is in: the folder, or the shared drive at its top. Nothing for one that lies in the person's own.
    pub fn holds(&self, doc: &Doc) -> String {
        let parent = doc.parent_id.as_ref().or(doc.drive_id.as_ref());
        let parent = parent.and_then(|parent| self.files.get(parent));
        parent.map(|one| one.name.clone()).unwrap_or_default()
    }
    pub fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.iter().find(|room| room.id == id)
    }
    /// The conversation with one other person, where there is one.
    pub fn with(&self, person: &str) -> Option<&str> {
        let mut rooms = self.rooms.iter();
        let room = rooms.find(|room| {
            room.kind == "direct" && room.people.len() == 1 && room.people[0].id == person
        });
        room.map(|room| room.id.as_str())
    }
    /// The files the person opened, the last one first.
    pub fn opened(&self) -> Vec<(&Doc, i64)> {
        let opened = self.files.values().filter(|doc| !doc.is_untouched_sample());
        let mut opened: Vec<_> = opened
            .filter_map(|doc| Some((doc, doc.opened_at? as i64)))
            .collect();
        opened.sort_by_key(|(_, at)| -at);
        opened
    }
}

/// The conversations, the ones with the newest messages first.
pub fn rooms(api: &Api, me: &str, language: Language) -> Answer<Vec<Room>> {
    let all = api.call::<ConversationList>(&ConversationListInput::default())?;
    let all = all.into_iter().filter_map(OrId::whole);
    let mut rooms: Vec<_> = all.map(|room| Room::of(room, me, language)).collect();
    rooms.sort_by_key(|room| -room.active_at);
    Ok(rooms)
}
/// Every file the person may read, outside of Trash: whatever lies in a folder that is there, is there too.
pub fn files(api: &Api) -> Answer<HashMap<String, Doc>> {
    let all: Vec<Doc> = api.get("/workspace-api/files")?;
    Ok(outside_trash(all))
}
fn outside_trash(all: Vec<Doc>) -> HashMap<String, Doc> {
    let all: HashMap<_, _> = all.into_iter().map(|doc| (doc.id.clone(), doc)).collect();
    let is_there = |doc: &Doc| {
        let mut at = Some(doc);
        // As deep as folders go. One that holds itself would be followed for ever.
        for _ in 0..64 {
            let Some(doc) = at else { return true };
            if doc.trashed_at.is_some() {
                return false;
            }
            at = doc.parent_id.as_ref().and_then(|parent| all.get(parent));
        }
        true
    };
    let there: Vec<_> = all.values().filter(|doc| is_there(doc)).cloned().collect();
    there.into_iter().map(|doc| (doc.id.clone(), doc)).collect()
}

/// What is known, for the threads that ask. It is replaced as a whole.
pub type Kept = Arc<Known>;

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(id: &str, parent: Option<&str>) -> Doc {
        Doc {
            id: id.into(),
            name: id.to_uppercase(),
            kind: "doc".into(),
            parent_id: parent.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn what_lies_in_trash_is_not_known() {
        let gone = Doc {
            trashed_at: Some(1.),
            ..doc("gone", None)
        };
        let all = vec![gone, doc("inside", Some("gone")), doc("there", None)];
        let there = outside_trash(all);
        assert_eq!(there.keys().collect::<Vec<_>>(), ["there"]);
    }

    #[test]
    fn a_file_says_what_it_lies_in() {
        let folder = Doc {
            kind: "folder".into(),
            ..doc("plans", None)
        };
        let mine = Doc {
            owner: Owner {
                name: "Ada".into(),
                ..Default::default()
            },
            ..doc("budget", Some("plans"))
        };
        let known = Known {
            files: outside_trash(vec![folder, mine.clone()]),
            ..Default::default()
        };
        assert_eq!(mine.line(&known).lead, "Ada \u{b7} PLANS");
        assert_eq!(known.holds(&doc("loose", Some("elsewhere"))), "");
    }

    #[test]
    fn what_has_an_app_of_its_own_is_opened_there() {
        let mut known = Known::default();
        let file = ("file f".to_owned(), Route::of(["file", "f"]));
        assert_eq!(known.way("flow", "f"), file);
        known.modules.insert("automation".into());
        let flow = ("flow f".to_owned(), Route::of(["flows", "f", "f"]));
        assert_eq!(known.way("flow", "f"), flow);
        assert_eq!(known.way("doc", "f"), file);
        assert_eq!(known.way("folder", "f").1, Route::of(["folder", "f"]));
    }

    #[test]
    fn the_last_opened_file_is_first() {
        let at = |id: &str, opened| Doc {
            opened_at: opened,
            ..doc(id, None)
        };
        let all = vec![at("a", Some(1.)), at("b", None), at("c", Some(3.))];
        let known = Known {
            files: outside_trash(all),
            ..Default::default()
        };
        let opened: Vec<_> = known
            .opened()
            .iter()
            .map(|(doc, _)| doc.id.as_str())
            .collect();
        assert_eq!(opened, ["c", "a"]);
    }

    #[test]
    fn an_uploaded_spreadsheet_is_a_spreadsheet() {
        let upload = |name: &str| Doc {
            kind: "upload".into(),
            name: name.into(),
            ..Default::default()
        };
        assert_eq!(upload("Budget.xlsx").type_of(), "sheet");
        assert_eq!(upload("Minutes.md").type_of(), "doc");
        assert_eq!(doc("x", None).type_of(), "doc");
    }
}
