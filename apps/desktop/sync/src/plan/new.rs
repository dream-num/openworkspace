//! What only one side has: it goes to the other, or two that mean the same meet.

use super::{Act, Planner, name_here};
use crate::{
    files,
    known::{Kind, TOP},
    link, names,
    remote::{Id, Kept, Sort},
    report::Why,
    tree::Inner,
    view::Where,
};
use std::collections::{HashMap, HashSet};

impl Planner<'_, '_> {
    pub(super) fn new_there(&mut self) {
        let facts = self.facts;
        let mut folders: Vec<(&str, Option<usize>)> = vec![(TOP, None)];
        folders.extend(facts.known.values().filter_map(|entry| {
            let (at, _) = self.node(&entry.id)?;
            (entry.sort == Kind::Folder).then_some((entry.id.as_str(), Some(at)))
        }));
        folders.sort_unstable();
        for (folder, at) in folders {
            if at.is_some_and(|at| facts.unread.contains(&facts.nodes.all[at].path)) {
                continue;
            }
            // New ones here, by the name they would share.
            let mut fresh: HashMap<String, usize> = HashMap::new();
            for node in facts.nodes.of(at) {
                if !facts.found.id_of.contains_key(node) {
                    let name = &facts.nodes.all[*node].name;
                    fresh.insert(names::key(name, facts.system), *node);
                }
            }
            for entry in facts.view.of(folder) {
                let id = entry.id.as_str();
                if facts.known.contains_key(id) {
                    continue;
                }
                if facts.becoming.contains_key(id) {
                    continue;
                }
                let name = name_here(entry, self.facts.system);
                if self.passes_over(entry) {
                    self.trouble(self.path_of(id), Some(id), Why::TemporaryName);
                    continue;
                }
                if let Some(kept) = entry.kept_there {
                    let why = match kept {
                        Kept::Protected => Why::Protected,
                        Kept::NoCopies => Why::NoCopies,
                    };
                    self.trouble(self.path_of(id), Some(id), why);
                    continue;
                }
                if !facts.rules.is_empty() && facts.rules.hold_back(&self.path_of(id)) {
                    self.trouble(self.path_of(id), Some(id), Why::Ignored);
                    continue;
                }
                let is_folder = entry.sort == Sort::Folder;
                self.plan.waiting += usize::from(!is_folder);
                let kind = if is_folder {
                    files::Kind::Folder
                } else {
                    files::Kind::File
                };
                let twin = fresh
                    .get(&names::key(&name, facts.system))
                    .copied()
                    .filter(|node| facts.nodes.all[*node].seen.kind == kind)
                    .filter(|node| !self.met.contains(node));
                if (facts.busy)(id) {
                    // Its bytes are compared or on their way. The file here is this one, and no new one.
                    self.met.extend(twin);
                    continue;
                }
                match twin {
                    Some(node) if is_folder => {
                        self.met.insert(node);
                        self.plan.acts.push(Act::AgreeFolder {
                            id: id.into(),
                            node,
                        });
                    }
                    Some(at) => {
                        self.met.insert(at);
                        let node = &facts.nodes.all[at];
                        if (facts.busy)(&node.path) {
                            continue;
                        }
                        if (facts.hash)(node).is_some() {
                            self.plan.acts.push(Act::Meet {
                                id: id.into(),
                                node: at,
                            });
                        } else {
                            self.examine(node, at);
                        }
                    }
                    None if is_folder => self.folder_here(entry, folder),
                    None => self.take(entry, folder),
                }
            }
        }
    }

    pub(super) fn new_here(&mut self) {
        let facts = self.facts;
        // Files that Drive has already, though nobody here heard of it yet. What the person says now is too late for
        // these: they are on both sides.
        let is_there = |id: &Id| matches!(facts.view.find(id), Where::In(..));
        let arrived = facts.becoming.iter().filter(|(id, _)| is_there(id));
        let arrived: HashSet<&Inner> = arrived.map(|(_, path)| path).collect();
        // New folders that a rule keeps out, with everything in them.
        let mut ignored: HashSet<usize> = HashSet::new();
        for (at, node) in facts.nodes.all.iter().enumerate() {
            if node.over || facts.found.id_of.contains_key(&at) || self.met.contains(&at) {
                continue;
            }
            if node.parent.is_some_and(|above| ignored.contains(&above)) {
                ignored.insert(at);
                continue;
            }
            let Some(parent) = facts.found.parent(node) else {
                // In a new folder. It waits for it, and for the reason the folder waits.
                self.plan.waiting += usize::from(node.seen.kind == files::Kind::File);
                continue;
            };
            if parent == TOP {
                self.trouble(node.path.clone(), None, Why::OutsidePlaces);
                continue;
            }
            let arrived = arrived.contains(&node.path);
            if !arrived && facts.rules.hold_back(&node.path) {
                ignored.insert(at);
                self.trouble(node.path.clone(), None, Why::Ignored);
                continue;
            }
            if matches!(node.seen.kind, files::Kind::Link | files::Kind::Other) {
                self.trouble(node.path.clone(), None, Why::NoFile);
                continue;
            }
            let add = match facts.view.find(parent) {
                Where::In(folder, _) | Where::Away(folder) => folder.rights.add,
                Where::Gone => {
                    self.plan.held.push(node.path.clone());
                    continue;
                }
            };
            if !add {
                self.trouble(node.path.clone(), None, Why::NoRightToAdd);
                continue;
            }
            if node.seen.kind == files::Kind::File {
                if link::may_be(&node.name, node.seen.size) && (facts.links)(node) {
                    self.trouble(node.path.clone(), None, Why::CopyOfLink);
                    continue;
                }
                self.plan.waiting += 1;
                if let Some(wake) = self.patience.rested(node, facts.now) {
                    self.wake(wake);
                    continue;
                }
            }
            let key = |name: &str| names::key(name, facts.system);
            let mut left_out = facts.view.left_out(parent);
            if !arrived && left_out.any(|out| key(&name_here(out, facts.system)) == key(&node.name))
            {
                // Two folders of one name would be in Drive, and nobody could tell which one is here.
                self.trouble(node.path.clone(), None, Why::LeftOut);
                continue;
            }
            if (facts.busy)(&node.path) {
                continue;
            }
            let parent = parent.to_owned();
            self.plan
                .acts
                .push(if node.seen.kind == files::Kind::Folder {
                    Act::MakeFolderThere { node: at, parent }
                } else {
                    Act::GiveNew { node: at, parent }
                });
        }
    }
}
