//! The workspaces this computer knows: those a person is signed in to, the last opened first, and the one that is
//! offered to them after they signed out. None of it is a secret; the sessions are in the keychain (`vault`).

use crate::{Address, Session, Store};
use serde::{Deserialize, Serialize};

const KNOWN: &str = "workspaces";
const LEFT: &str = "workspaceLeft";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Known {
    pub address: Address,
    /// The organization the person works in there. None where the workspace said none.
    #[serde(default)]
    pub organization: Option<String>,
    /// Who they are there. None where the workspace has no accounts.
    #[serde(default)]
    pub account: Option<String>,
    /// It runs on this computer, and the client starts it (docs/decisions/0154).
    #[serde(default)]
    pub local: bool,
}

impl Known {
    pub fn new(address: &Address, session: Option<&Session>) -> Self {
        let person = session.map(Session::person);
        Self {
            address: address.clone(),
            organization: person.and_then(|person| person.organization().map(str::to_owned)),
            account: person.map(|person| person.account().to_owned()),
            local: false,
        }
    }

    /// What it is called in a list: the organization, or the address where there is none.
    pub fn name(&self) -> String {
        let name = self.organization.clone();
        name.unwrap_or_else(|| self.address.name())
    }
}

/// The workspaces of this computer, the last opened first.
pub fn all(store: &Store) -> Vec<Known> {
    store.choice(KNOWN).unwrap_or_default()
}

pub fn of(store: &Store, address: &Address) -> Option<Known> {
    all(store).into_iter().find(|one| one.address == *address)
}

/// A workspace was opened: it is the first from now on, and the one the next start opens.
pub fn opened(store: &Store, known: Known) {
    let mut all = all(store);
    all.retain(|one| one.address != known.address && !(one.local && known.local));
    all.insert(0, known);
    store.choose(KNOWN, &all);
    store.choose(LEFT, &None::<Address>);
}

/// Nobody is signed in there any more. Its address is offered where it was the last, unless it ran on this computer:
/// nothing answers there once it is closed.
pub fn left(store: &Store, address: &Address) {
    let mut all = all(store);
    let was_here = all.iter().any(|one| one.local && one.address == *address);
    all.retain(|one| one.address != *address);
    store.choose(KNOWN, &all);
    let offered = all.is_empty() && !was_here;
    store.choose(LEFT, &offered.then_some(address));
}

/// The one that runs on this computer, where the person has opened it.
pub fn local(store: &Store) -> Option<Known> {
    all(store).into_iter().find(|one| one.local)
}

/// The address the person signed out of last, where they are signed in nowhere.
pub fn last(store: &Store) -> Option<Address> {
    store.choice(LEFT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(address: &str) -> Known {
        Known::new(&Address::parse(address).unwrap(), None)
    }
    fn names(store: &Store) -> Vec<String> {
        all(store).iter().map(Known::name).collect()
    }

    #[test]
    fn the_last_opened_is_first_and_a_workspace_is_there_once() {
        let store = Store::in_memory();
        assert!(all(&store).is_empty() && last(&store).is_none());
        for address in ["one.example", "two.example", "one.example"] {
            opened(&store, known(address));
        }
        assert_eq!(names(&store), ["one.example", "two.example"]);
        assert!(of(&store, &known("two.example").address).is_some());
        assert!(of(&store, &known("three.example").address).is_none());
    }

    #[test]
    fn what_was_left_last_is_offered_until_a_workspace_is_opened() {
        let store = Store::in_memory();
        opened(&store, known("one.example"));
        opened(&store, known("two.example"));
        left(&store, &known("two.example").address);
        assert_eq!(
            (names(&store), last(&store)),
            (vec!["one.example".into()], None)
        );
        left(&store, &known("one.example").address);
        assert_eq!(last(&store), Some(known("one.example").address));
        opened(&store, known("three.example"));
        assert_eq!(last(&store), None);
    }

    #[test]
    fn this_computer_has_one_workspace_of_its_own_whatever_its_port() {
        let store = Store::in_memory();
        for port in [3480, 3481] {
            let here = known(&format!("127.0.0.1:{port}"));
            opened(
                &store,
                Known {
                    local: true,
                    ..here
                },
            );
        }
        assert_eq!(names(&store), ["127.0.0.1:3481"]);
        left(&store, &known("127.0.0.1:3481").address);
        assert!(all(&store).is_empty() && last(&store).is_none());
    }
}
