//! What is looked through: everything, or one kind of thing.

use gpui::App;
use ows_ui::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    All,
    People,
    Rooms,
    Messages,
    Files,
    Mail,
    Events,
    Tasks,
    /// What stands inside of anything the workspace can read: files, minutes, transcripts and the others.
    Contents,
    Approvals,
    Projects,
    Sites,
    Forms,
    Flows,
    Meetings,
}

impl Scope {
    /// The kinds in the order they stand in, both as scopes and as groups of what was found everywhere.
    const KINDS: [Self; 14] = [
        Self::People,
        Self::Rooms,
        Self::Messages,
        Self::Files,
        Self::Mail,
        Self::Events,
        Self::Tasks,
        Self::Contents,
        Self::Projects,
        Self::Approvals,
        Self::Sites,
        Self::Forms,
        Self::Flows,
        Self::Meetings,
    ];

    /// The module it belongs to, and its name in the tours.
    fn told(self) -> (&'static [&'static str], &'static str) {
        match self {
            Self::All => (&[], "all"),
            Self::People => (&["contacts"], "people"),
            Self::Rooms => (&["chat"], "rooms"),
            Self::Messages => (&["chat"], "messages"),
            Self::Files => (&["drive", "files"], "files"),
            Self::Mail => (&["mail"], "mail"),
            Self::Events => (&["calendar"], "events"),
            Self::Tasks => (&["todos"], "tasks"),
            Self::Contents => (&["knowledge"], "contents"),
            Self::Approvals => (&["approvals"], "approvals"),
            Self::Projects => (&["projects"], "projects"),
            Self::Sites => (&["sites"], "sites"),
            Self::Forms => (&["forms"], "forms"),
            Self::Flows => (&["automation"], "flows"),
            Self::Meetings => (&["meet"], "meetings"),
        }
    }
    pub fn id(self) -> &'static str {
        self.told().1
    }
    /// The text id of its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::All => "shell.find.scope.all",
            Self::People => "shell.find.scope.people",
            Self::Rooms => "shell.find.scope.rooms",
            Self::Messages => "shell.find.scope.messages",
            Self::Files => "shell.find.scope.files",
            Self::Mail => "shell.find.scope.mail",
            Self::Events => "shell.find.scope.events",
            Self::Tasks => "shell.find.scope.tasks",
            Self::Contents => "shell.find.scope.contents",
            Self::Approvals => "shell.find.scope.approvals",
            Self::Projects => "shell.find.scope.projects",
            Self::Sites => "shell.find.scope.sites",
            Self::Forms => "shell.find.scope.forms",
            Self::Flows => "shell.find.scope.flows",
            Self::Meetings => "shell.find.scope.meetings",
        }
    }
    /// The sign it has in the menu of the others.
    pub fn sign(self) -> &'static str {
        match self {
            Self::Contents => "manage_search",
            Self::Approvals => "app-approvals",
            Self::Projects => "app-projects",
            Self::Sites => "app-sites",
            Self::Forms => "app-forms",
            Self::Flows => "app-flows",
            Self::Meetings => "app-meet",
            _ => "search",
        }
    }

    /// Everything, and the kinds whose modules are on.
    pub fn there(cx: &App) -> Vec<Self> {
        let workspace = Workspace::of(cx);
        let kinds = Self::KINDS.into_iter();
        let there = kinds.filter(|kind| kind.told().0.iter().any(|module| workspace.has(module)));
        std::iter::once(Self::All).chain(there).collect()
    }
    /// Whether it stands beside the others at all times. The rest is behind "More".
    pub fn is_first(self) -> bool {
        !matches!(
            self,
            Self::Contents
                | Self::Approvals
                | Self::Projects
                | Self::Sites
                | Self::Forms
                | Self::Flows
                | Self::Meetings
        )
    }
    /// Whether its things are part of what is found everywhere. What stands inside of them has a scope alone: it would
    /// tell most of them a second time.
    pub fn is_in_all(self) -> bool {
        !matches!(self, Self::All | Self::Contents)
    }
    /// Whether its things go by a name, so that typing the name leads there first. A message has none.
    pub fn is_named(self) -> bool {
        !matches!(self, Self::Messages | Self::Mail | Self::Contents)
    }
    /// Whether the workspace gives them all at once and has no search for them. They are read once, and looked through
    /// here.
    pub fn is_listed(self) -> bool {
        matches!(
            self,
            Self::Rooms | Self::Tasks | Self::Sites | Self::Forms | Self::Flows | Self::Meetings
        )
    }
}

/// The scope beside `at` in `all`, `by` places on, around the ends.
pub fn beside(all: &[Scope], at: Scope, by: isize) -> Scope {
    let place = all.iter().position(|scope| *scope == at).unwrap_or(0) as isize;
    all[(place + by).rem_euclid(all.len().max(1) as isize) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scopes_go_round() {
        let all = [Scope::All, Scope::People, Scope::Files];
        assert_eq!(beside(&all, Scope::All, 1), Scope::People);
        assert_eq!(beside(&all, Scope::Files, 1), Scope::All);
        assert_eq!(beside(&all, Scope::All, -1), Scope::Files);
        // One that is not there any more begins at the start.
        assert_eq!(beside(&all, Scope::Mail, 1), Scope::People);
    }

    #[test]
    fn every_kind_has_its_place() {
        let first: Vec<_> = Scope::KINDS
            .into_iter()
            .take_while(|it| it.is_first())
            .collect();
        let rest = Scope::KINDS.into_iter().skip(first.len());
        assert!(first.contains(&Scope::Tasks));
        assert!(rest.clone().count() > 0 && rest.clone().all(|kind| !kind.is_first()));
    }
}
