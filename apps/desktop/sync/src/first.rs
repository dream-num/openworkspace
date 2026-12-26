//! What a first sync with a folder that has files in it already will do, said before it does anything. Only names and
//! sizes are compared here, which takes a moment. The sync itself compares the bytes, and what is equal goes nowhere.

use crate::{
    files::{Files, Kind},
    known::TOP,
    names,
    plan::name_here,
    remote::{Id, Remote, Sort},
    tree::{Node, Nodes, Tree},
    view::View,
};
use ows_client::api::Answer;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Much {
    pub files: usize,
    pub bytes: u64,
}
impl Much {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct First {
    /// Of the same name, place and size on both sides.
    pub alike: Much,
    /// Of the same name and place, and of another size here. Both versions stay.
    pub differ: Much,
    /// Only here: they go to Drive.
    pub up: Much,
    /// Only in Drive: they come here.
    pub down: Much,
    /// In no folder that is kept in step. They stay as they are.
    pub outside: Much,
}

/// Compares a folder with the folders of Drive that are to be in it, without those in them that are left out.
pub fn first(
    files: &dyn Files,
    remote: &dyn Remote,
    folder: &Path,
    my_files: &str,
    places: &[Id],
    without: &[Id],
) -> Answer<First> {
    let all: HashMap<Id, _> = remote
        .list()?
        .into_iter()
        .map(|e| (e.id.clone(), e))
        .collect();
    let mut tree = Tree::new(folder.to_owned());
    tree.walk(files);
    let nodes = tree.nodes();
    let system = files.system();
    let look = Look {
        view: View::new(&all, places, without, my_files, system),
        nodes: &nodes,
        system,
    };
    let mut first = First::default();
    look.compare(TOP, None, &mut first);
    Ok(first)
}

struct Look<'a> {
    view: View<'a>,
    nodes: &'a Nodes,
    system: names::System,
}
impl Look<'_> {
    fn compare(&self, id: &str, at: Option<usize>, first: &mut First) {
        let key = |name: &str| names::key(name, self.system);
        // A file that has no folder here yet has no counterpart either.
        let is_here = at.is_some() || id == TOP;
        let here = if is_here { self.nodes.of(at) } else { &[] };
        let here: HashMap<String, usize> = here
            .iter()
            .map(|at| (key(&self.nodes.all[*at].name), *at))
            .collect();
        let mut met: HashSet<usize> = HashSet::new();
        for entry in self.view.of(id) {
            let node = here.get(&key(&name_here(entry, self.system))).copied();
            let node = node.filter(|at| !met.contains(at));
            let seen = node.map(|at| (at, &self.nodes.all[at].seen));
            match &entry.sort {
                Sort::Folder => {
                    let same = seen.filter(|(_, seen)| seen.kind == Kind::Folder);
                    met.extend(same.map(|(at, _)| at));
                    self.compare(&entry.id, same.map(|(at, _)| at), first);
                }
                // A link is nobody's bytes.
                Sort::Document(_) => met.extend(node),
                Sort::File if entry.kept_there.is_some() || entry.revision == 0 => {}
                Sort::File => match seen.filter(|(_, seen)| seen.kind == Kind::File) {
                    Some((at, seen)) => {
                        met.insert(at);
                        if seen.size == entry.size {
                            first.alike.add(seen.size);
                        } else {
                            first.differ.add(seen.size.max(entry.size));
                        }
                    }
                    None => first.down.add(entry.size),
                },
            }
        }
        if !is_here {
            return;
        }
        // What the person leaves in Drive takes nothing from here either.
        for entry in self.view.left_out(id) {
            if let Some(at) = here.get(&key(&name_here(entry, self.system)))
                && met.insert(*at)
            {
                self.only_here(&self.nodes.all[*at], *at, &mut first.outside);
            }
        }
        for at in self.nodes.of(at).iter().filter(|at| !met.contains(*at)) {
            let into = if id == TOP {
                &mut first.outside
            } else {
                &mut first.up
            };
            self.only_here(&self.nodes.all[*at], *at, into);
        }
    }
    fn only_here(&self, node: &Node, at: usize, into: &mut Much) {
        match node.seen.kind {
            _ if node.over => {}
            Kind::File => into.add(node.seen.size),
            Kind::Folder => {
                for at in self.nodes.of(Some(at)) {
                    self.only_here(&self.nodes.all[*at], *at, into);
                }
            }
            _ => {}
        }
    }
}
