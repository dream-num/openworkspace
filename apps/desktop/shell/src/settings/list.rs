//! What the settings have: the page's own list (`account-apps.ts` and the `accountPages` of its apps) in its groups and
//! its order, and after it what is about this computer. The client draws some of these itself, apps bring others, and
//! the rest are places of an app, which opens there.

use ows_ui::{Entry, Route, SettingsPart, Workspace, marks::STAR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Personal,
    Region,
    Notices,
    Computer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Own(Part),
    /// The page an app brings, by its id.
    Added(&'static str),
    /// An app, and a place in it where it is not the app as a whole.
    App(&'static str, &'static str),
}
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// What the tour and the search know it by, and the address of those that are drawn here: `settings/<id>`.
    pub id: &'static str,
    pub icon: &'static str,
    /// The text id of its name.
    pub name: &'static str,
    pub to: To,
}
impl Place {
    pub fn route(&self) -> Route {
        match self.to {
            To::App(app, "") => Route::of([app]),
            To::App(app, place) => Route::of([app, place]),
            To::Own(_) | To::Added(_) => Route::of(["settings", self.id]),
        }
    }
}

const fn place(id: &'static str, icon: &'static str, name: &'static str, to: To) -> Place {
    Place { id, icon, name, to }
}

/// What the settings open with.
pub const FIRST: Place = place(
    "personal",
    "contacts",
    "shell.settings.personal",
    To::Own(Part::Personal),
);
const ACCOUNT: &[Place] = &[
    FIRST,
    place(
        "connect",
        "link",
        "shell.settings.connect",
        To::App("connect", ""),
    ),
    place(
        "language",
        "language",
        "shell.settings.language",
        To::Own(Part::Region),
    ),
    place(
        "notices",
        "notifications-fill",
        "shell.settings.notices",
        To::Own(Part::Notices),
    ),
    place(
        "message-style",
        "chat",
        "shell.settings.style",
        To::Added("message-style"),
    ),
    place(
        "security",
        "admin_panel_settings-fill",
        "shell.settings.security",
        To::App("security", ""),
    ),
];
const AGENTS: &[Place] = &[
    place(
        "agent-profile",
        STAR,
        "shell.settings.agent.profile",
        To::App("agent", "profile"),
    ),
    place(
        "agent-instructions",
        "tune",
        "shell.settings.agent.instructions",
        To::App("agent", "instructions"),
    ),
    place(
        "agent-memory",
        "menu_book",
        "shell.settings.agent.memory",
        To::App("agent", "memory"),
    ),
    place(
        "agent-background",
        "schedule",
        "shell.settings.agent.background",
        To::App("agent", "background"),
    ),
    place(
        "agents",
        "admin_panel_settings",
        "shell.settings.agents",
        To::App("agents", ""),
    ),
    place(
        "agents-activity",
        "history",
        "shell.settings.agents.activity",
        To::App("agents", "activity"),
    ),
    place(
        "agent-voice",
        "mic",
        "shell.settings.agent.voice",
        To::App("agent", "voice"),
    ),
    place(
        SKILLS,
        "auto_awesome",
        "shell.settings.agent.skills",
        To::App("agent", "skills"),
    ),
];
const CONNECTIONS: &[Place] = &[
    place(
        SHARED,
        "group",
        "shell.settings.agents.shared",
        To::App("agents", "shared"),
    ),
    place(
        "connections",
        "link",
        "shell.settings.connections",
        To::Added("connections"),
    ),
    place(
        "agent-apps",
        "link",
        "shell.settings.agent.apps",
        To::App("agent", "apps"),
    ),
    place(
        "agent-models",
        "smart_toy",
        "shell.settings.agent.models",
        To::App("agent", "models"),
    ),
];
const MORE: &[Place] = &[place(
    LEARNING,
    "admin_panel_settings",
    "shell.settings.learning",
    To::App("my-learning", ""),
)];
const COMPUTER: Place = place(
    "computer",
    "computer",
    "shell.settings.computer",
    To::Own(Part::Computer),
);
const SKILLS: &str = "agent-skills";
const SHARED: &str = "agents-shared";
const LEARNING: &str = "my-learning";

/// The addresses that lead to one of these by another name: the page's, and those the client had before.
const ALSO: &[(&str, &str)] = &[
    ("", "language"),
    ("account", "personal"),
    ("look", "personal"),
    ("attention", "notices"),
    ("notifications", "notices"),
];
pub fn named(id: &str) -> &str {
    let also = ALSO.iter().find(|(name, _)| *name == id);
    also.map_or(id, |(_, id)| id)
}

/// Whether an app is nothing but settings, as the page has it: its places stand beside this list, and it is no app of its
/// own on the rail or among all of them.
pub fn among(app: &str) -> bool {
    every().any(|place| matches!(place.to, To::App(of, _) if of == app))
}
/// Which of these an address is, and else the one that the rest of its app belongs to.
pub fn at(route: &Route) -> Option<Place> {
    let (app, part) = (route.part(0)?, route.part(1).unwrap_or_default());
    let part = match (app, part) {
        ("agent", "own-model") => "models",
        ("agent", "permissions") => return every().find(|place| place.id == "agents").copied(),
        _ => part,
    };
    let of = |named: &str| {
        let place =
            every().find(|place| matches!(place.to, To::App(of, at) if (of, at) == (app, named)));
        place.copied()
    };
    of(part).or_else(|| of(""))
}
fn every() -> impl Iterator<Item = &'static Place> {
    let all = [ACCOUNT, AGENTS, CONNECTIONS, MORE];
    all.into_iter().flatten()
}

/// The page of an app that is drawn as the client's own part of the notices.
pub const ATTENTION: &str = "attention";

/// What the organization has switched on of what models do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Models {
    /// Whether the workspace has a model: what only a model makes useful is not offered without one.
    pub there: bool,
    /// Whether the organization learns from the work done here.
    pub learn: bool,
}
/// Whom the list is for.
#[derive(Clone, Copy, Default)]
pub struct Whom {
    pub guest: bool,
    pub models: Models,
}
impl Whom {
    pub fn of(workspace: &Workspace, models: Models) -> Self {
        let here = workspace.me.workspace.as_ref();
        Self {
            guest: here.is_some_and(|here| here.role == "guest"),
            models,
        }
    }
}

/// The groups of the list, each with its title and what this person has of it.
pub fn groups(
    entries: &[Entry],
    added: &[SettingsPart],
    whom: Whom,
) -> Vec<(&'static str, Vec<Place>)> {
    let offered = |place: &Place| match place.to {
        To::Own(_) => true,
        To::Added(id) => added.iter().any(|part| part.id == id),
        To::App(app, _) => {
            let there = entries.iter().any(|entry| entry.routes.contains(&app));
            let own = matches!(app, "agent" | "my-learning") || place.id == SHARED;
            let on = match place.id {
                SKILLS => whom.models.there,
                LEARNING => whom.models.there && whom.models.learn,
                _ => true,
            };
            there && on && !(whom.guest && own)
        }
    };
    let of = |places: &'static [Place]| places.iter().filter(|place| offered(place)).copied();
    // What an app adds and the page has no place for is about this computer, as the folder is.
    let known =
        |id: &'static str| id == ATTENTION || every().any(|place| place.to == To::Added(id));
    let others = added.iter().filter(|part| !known(part.id));
    let others = others.map(|part| place(part.id, part.icon, part.name, To::Added(part.id)));
    let groups: [(_, Vec<_>); 5] = [
        ("shell.settings.section.account", of(ACCOUNT).collect()),
        ("shell.settings.section.agents", of(AGENTS).collect()),
        (
            "shell.settings.section.connections",
            of(CONNECTIONS).collect(),
        ),
        ("shell.settings.section.more", of(MORE).collect()),
        (
            "shell.settings.section.computer",
            [COMPUTER].into_iter().chain(others).collect(),
        ),
    ];
    let groups = groups.into_iter().filter(|(_, places)| !places.is_empty());
    groups.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AppContext;

    fn entry(id: &'static str, routes: &'static [&'static str]) -> Entry {
        Entry {
            id,
            name: id,
            module: "",
            routes,
            pinned: false,
            page: |_, _| unreachable!("nothing opens it"),
        }
    }
    fn part(id: &'static str) -> SettingsPart {
        SettingsPart {
            id,
            name: id,
            icon: "sync",
            module: "",
            view: |_, cx| cx.new(|_| gpui::Empty).into(),
        }
    }
    fn ids(groups: &[(&'static str, Vec<Place>)]) -> Vec<Vec<&'static str>> {
        let ids = |(_, places): &(_, Vec<Place>)| places.iter().map(|place| place.id).collect();
        groups.iter().map(ids).collect()
    }

    #[test]
    fn the_list_has_what_the_person_has() {
        let entries = [
            entry("agent", &["agent"]),
            entry("agents", &["agents"]),
            entry("security", &["security"]),
        ];
        let added = [
            part("sync"),
            part(ATTENTION),
            part("message-style"),
            part("connections"),
        ];
        let person = Whom {
            guest: false,
            models: Models {
                there: true,
                learn: false,
            },
        };
        let account = [
            "personal",
            "language",
            "notices",
            "message-style",
            "security",
        ];
        assert_eq!(
            ids(&groups(&entries, &added, person)),
            [
                account.to_vec(),
                vec![
                    "agent-profile",
                    "agent-instructions",
                    "agent-memory",
                    "agent-background",
                    "agents",
                    "agents-activity",
                    "agent-voice",
                    "agent-skills",
                ],
                vec!["agents-shared", "connections", "agent-apps", "agent-models"],
                vec!["computer", "sync"],
            ]
        );
        // What of their work was learned from is there where the organization learns.
        let mut learns = person;
        learns.models.learn = true;
        let learning = [entry("my-learning", &["my-learning"])];
        let shown = ids(&groups(&learning, &[], learns));
        assert!(shown.contains(&vec!["my-learning"]));
        assert!(!ids(&groups(&learning, &[], person)).contains(&vec!["my-learning"]));
        // A guest has no agent of their own, and nobody has skills without a model.
        let guest = Whom {
            guest: true,
            models: Models::default(),
        };
        assert_eq!(
            ids(&groups(&entries, &added[..1], guest)),
            [
                vec!["personal", "language", "notices", "security"],
                vec!["agents", "agents-activity"],
                vec!["computer", "sync"],
            ]
        );
    }

    #[test]
    fn a_page_of_an_agent_is_one_of_these() {
        let named = |link: &str| at(&Route::parse(link, "").unwrap()).map(|place| place.id);
        assert_eq!(named("#/agent/memory"), Some("agent-memory"));
        assert_eq!(named("#/agent/own-model"), Some("agent-models"));
        assert_eq!(named("#/agents/activity/one"), Some("agents-activity"));
        assert_eq!(named("#/agents/one"), Some("agents"));
        assert_eq!(named("#/security"), Some("security"));
        assert_eq!(named("#/agent/talk"), None);
        assert!(among("agents") && among("connect") && !among("flows") && !among("drive"));
    }

    #[test]
    fn an_older_address_still_leads_there() {
        for (from, to) in [("", "language"), ("look", "personal"), ("sync", "sync")] {
            assert_eq!(named(from), to);
        }
    }
}
