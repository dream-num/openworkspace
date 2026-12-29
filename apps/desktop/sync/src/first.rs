//! What a first sync with a folder that has files in it already will do, said before it does anything. Only names and
//! sizes are compared here, which takes a moment. The sync itself compares the bytes, and what is equal goes nowhere.

use crate::{
    carry::LEFT_FREE,
    files::{Files, Kind},
    known::{Choice, TOP},
    link, names,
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
    pub(crate) fn add(&mut self, bytes: u64) {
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

/// This much may come at once without a word. It is what Nextcloud's client takes: it asks before it syncs a folder larger
/// than 500 MB.
const MUCH: u64 = 500 * 1000 * 1000;

/// Whether the bytes that would come at a first sync are better fetched when they are opened. Where the system has files
/// of its own for that, which look and open like any other, this is so for much; where small files stand for them, only
/// for more than the disk has room for.
pub fn proposal(files: &dyn Files, folder: &Path, bytes: u64) -> Choice {
    let mut above = folder.ancestors().filter(|path| files.look(path).is_ok());
    let place = above.next().unwrap_or(folder);
    better(bytes, files.room(place), files.may_stand(place))
}
fn better(bytes: u64, room: Option<u64>, may_stand: bool) -> Choice {
    let fits = room.is_none_or(|room| bytes.saturating_add(LEFT_FREE) <= room);
    if fits && (bytes <= MUCH || !may_stand) {
        Choice::Kept
    } else {
        Choice::Fetched
    }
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

fn is_stand_in(node: &Node) -> bool {
    link::may_be(&node.name, node.seen.size) && link::without(&node.name, link::IN_DRIVE).is_some()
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
            // What stood for a file in Drive once is no file of anybody's.
            Kind::File if node.seen.away || is_stand_in(node) => {}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn much_is_better_fetched_when_it_is_opened() {
        const MB: u64 = 1_000_000;
        let room = Some(400 * MB);
        for may_stand in [false, true] {
            assert_eq!(better(500 * MB, None, may_stand), Choice::Kept);
            assert_eq!(better(100 * MB, room, may_stand), Choice::Kept);
            assert_eq!(better(300 * MB, room, may_stand), Choice::Fetched);
        }
        // Where they look like any other file, nothing is lost by it. A small file for each is only for want of room.
        assert_eq!(better(501 * MB, None, true), Choice::Fetched);
        assert_eq!(better(501 * MB, None, false), Choice::Kept);
    }
}
