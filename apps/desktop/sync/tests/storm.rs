//! Ada at her computer and Grace in Drive do whatever comes to them, at any moment, while answers get lost and the
//! engine is ended and started again. In the end both sides are the same, and nothing that anybody wrote is gone,
//! but for what somebody replaced or removed who had it before them.

use ows_sync::{
    files::{Files, Pin},
    known::{self, Choice, Form},
    link::{self, DocumentLink},
    names::{self, HOLD, System},
    remote::{Id, Kept, MINE, Sort},
    report::{Answer, Keep, Question, State, Why},
    testing::{
        cloud::Cloud,
        desk::{Desk, ROOT},
        memory::{Memory, Shared, is_elsewhere},
    },
    tree::on_disk,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::Ordering},
};

const NAMES: [&str; 11] = [
    "a.txt",
    "A.txt",
    "b.txt",
    "c",
    "d:e.txt",
    "x.tmp",
    "Team",
    "team",
    "Deep",
    // The second is what Windows calls the first as well.
    "Planning.txt",
    "PLANNI~1.TXT",
];

struct Storm {
    random: fastrand::Rng,
    /// How many of the names are used.
    names: usize,
    written: usize,
    /// Ada writes into files whose bytes are not here.
    in_parts: bool,
    /// What somebody replaced or removed who had it before them.
    over: HashSet<String>,
    /// What Ada gave a name that no file had. Where one was being freed or taken away at that moment, it is the next
    /// version of that one.
    anew: HashSet<String>,
    log: Vec<String>,
}

impl Storm {
    fn token(&mut self) -> String {
        self.written += 1;
        let more = self.random.usize(0..12);
        format!("<{}{}>", self.written, "x".repeat(more))
    }
    fn name(&mut self) -> &'static str {
        NAMES[self.random.usize(0..self.names)]
    }
    fn drop_all(&mut self, bytes: impl IntoIterator<Item = Vec<u8>>) {
        for bytes in bytes {
            self.over.insert(String::from_utf8(bytes).unwrap());
        }
    }

    /// Something Ada does in the folder. Answers the paths it was about.
    fn ada(&mut self, memory: &Memory) -> Vec<PathBuf> {
        let all = memory.all(Path::new(ROOT));
        let all = all
            .into_iter()
            .filter(|(path, _)| !path.starts_with(HOLD) && path.contains('/'));
        let (files, folders): (Vec<_>, Vec<_>) = all.partition(|(_, bytes)| bytes.is_some());
        let path = |inner: &str| on_disk(Path::new(ROOT), inner);
        let mut folders: Vec<String> = folders.into_iter().map(|(path, _)| path).collect();
        folders.push("My files".into());
        if memory
            .all(Path::new(ROOT))
            .iter()
            .all(|(path, _)| path != "My files")
        {
            return vec![];
        }
        let folder = folders[self.random.usize(0..folders.len())].clone();
        let new = on_disk(&path(&folder), self.name());
        let file = (!files.is_empty()).then(|| files[self.random.usize(0..files.len())].clone());
        let act = self.random.usize(0..12);
        let (done, paths) = match (act, file) {
            (0..=3, Some((file, bytes))) => {
                let (token, at) = (self.token(), path(&file));
                if self.in_parts && memory.away(&at).is_some() && self.random.bool() {
                    // Behind what is in it, so that nobody replaces anything.
                    let end = memory.seen_at(&at).map_or(0, |seen| seen.size as usize);
                    let done = memory.write_into(&at, end, token.as_bytes());
                    let line = format!(
                        "Ada writes {token} at the end of {file}, which is not here: {done:?}"
                    );
                    self.log.push(line);
                    self.over.extend(done.is_err().then_some(token));
                    return vec![at];
                }
                let done = if act == 0 {
                    memory.save_anew(&at, token.as_bytes())
                } else {
                    memory.save(&at, token.as_bytes())
                };
                if done.is_ok() {
                    self.log.push(format!(
                        "Ada writes {token} into {file}, which had {:?}",
                        bytes.as_deref().map(String::from_utf8_lossy)
                    ));
                    // What only stood for another file, under whatever name.
                    let stood = bytes.as_deref().is_some_and(|bytes| {
                        let text = String::from_utf8_lossy(bytes);
                        DocumentLink::read(bytes).is_some() || self.anew.contains(text.as_ref())
                    });
                    self.anew.extend(stood.then(|| token.clone()));
                    self.drop_all(bytes);
                } else {
                    self.over.insert(token);
                }
                (done, vec![at])
            }
            (4 | 5, _) if memory.bytes(&new).is_none() && memory.away(&new).is_none() => {
                let token = self.token();
                let done = memory.save(&new, token.as_bytes());
                if done.is_ok() {
                    self.log
                        .push(format!("Ada writes {token} into the new {}", new.display()));
                    self.anew.insert(token);
                } else {
                    self.over.insert(token);
                }
                (done, vec![new])
            }
            (6 | 7, Some((file, bytes))) => {
                let bytes = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
                self.anew.extend(bytes);
                let name = new.file_name().and_then(|name| name.to_str());
                if let Some((id, revision)) = memory.away(&path(&file))
                    && name.is_some_and(names::passed_over)
                {
                    // As a program does that puts another file in its place. Drive has the version it was.
                    self.drop_all([is_elsewhere(&id, revision)]);
                }
                (memory.rename(&path(&file), &new), vec![path(&file), new])
            }
            (8, _) if folder.contains('/') => (
                memory.rename(&path(&folder), &new),
                vec![path(&folder), new],
            ),
            (9, _) => (memory.folder(&new), vec![new]),
            (10, Some((file, bytes))) => {
                self.drop_all(bytes);
                (memory.delete(&path(&file)), vec![path(&file)])
            }
            (11, _) if folder.contains('/') && self.random.bool() => {
                let inside = memory
                    .all(&path(&folder))
                    .into_iter()
                    .filter_map(|(_, bytes)| bytes);
                self.drop_all(inside.collect::<Vec<_>>());
                (memory.delete(&path(&folder)), vec![path(&folder)])
            }
            _ => return vec![],
        };
        if done.is_ok() && act > 5 {
            self.log.push(format!("Ada does {act} with {paths:?}"));
        }
        paths
    }

    /// Something Grace does in Drive.
    fn grace(&mut self, cloud: &Cloud) {
        let items = cloud.items();
        let there: Vec<Id> = items
            .keys()
            .filter(|id| !cloud.is_gone(id))
            .cloned()
            .collect();
        let is = |id: &&Id, folder: bool| (items[*id].sort == Sort::Folder) == folder;
        let mut folders: Vec<Id> = there.iter().filter(|id| is(id, true)).cloned().collect();
        folders.push(MINE.into());
        let files: Vec<&Id> = there.iter().filter(|id| is(id, false)).collect();
        let folder = folders[self.random.usize(0..folders.len())].clone();
        let name = self.name();
        let some = (!there.is_empty()).then(|| there[self.random.usize(0..there.len())].clone());
        let file = (!files.is_empty()).then(|| files[self.random.usize(0..files.len())].clone());
        let act = self.random.usize(0..14);
        match (act, some, file) {
            (0..=2, _, Some(id)) if items[&id].sort == Sort::File => {
                let token = self.token();
                let bytes = cloud.bytes(&id);
                self.log.push(format!(
                    "Grace writes {token} into {id} {}, which had {:?}",
                    items[&id].name,
                    bytes.as_deref().map(String::from_utf8_lossy)
                ));
                self.drop_all(bytes);
                cloud.save(&id, token.as_bytes());
            }
            (3 | 4, ..) => {
                let token = self.token();
                let id = cloud.file(&folder, name, token.as_bytes());
                self.log.push(format!(
                    "Grace writes {token} into the new {id} {name} in {folder:?}"
                ));
            }
            (5, ..) => {
                let id = cloud.folder(&folder, name);
                self.log
                    .push(format!("Grace makes the folder {id} {name} in {folder:?}"));
            }
            (6 | 7, Some(id), _) => {
                self.log
                    .push(format!("Grace renames {id} {} to {name}", items[&id].name));
                cloud.change(&id, |item| item.name = name.into());
            }
            (8, Some(id), _) => {
                let mut at = folder.clone();
                while at != MINE && at != id {
                    at = items[&at].parent.clone();
                }
                if at != id {
                    self.log.push(format!(
                        "Grace moves {id} {} into {folder:?}",
                        items[&id].name
                    ));
                    cloud.change(&id, |item| item.parent = folder);
                }
            }
            (9, Some(id), _) => {
                self.log
                    .push(format!("Grace removes {id} {}", items[&id].name));
                cloud.change(&id, |item| item.trashed = true);
            }
            (10, ..) => {
                if let Some((id, _)) = items.iter().find(|(_, item)| item.trashed) {
                    self.log.push(format!("Grace takes {id} back"));
                    cloud.change(id, |item| item.trashed = false);
                }
            }
            (11, Some(id), _) => {
                let locked = !items[&id].rights.locked;
                self.log
                    .push(format!("Grace locks {id} {}: {locked}", items[&id].name));
                cloud.change(&id, |item| item.rights.locked = locked);
            }
            (12, _, Some(id)) => {
                let edit = !items[&id].rights.edit;
                self.log
                    .push(format!("Ada may write {id} {}: {edit}", items[&id].name));
                cloud.change(&id, |item| item.rights.edit = edit);
            }
            (13, _, Some(id)) if items[&id].sort == Sort::File => {
                let kept = items[&id].kept_there.is_none().then_some(Kept::Protected);
                self.log
                    .push(format!("{id} {} is protected: {kept:?}", items[&id].name));
                cloud.change(&id, |item| item.kept_there = kept);
            }
            _ => {}
        }
    }
}

/// Goes on until nothing is left, saying yes to what goes away and no to a kept folder that went.
fn run(desk: &mut Desk) -> State {
    loop {
        let state = desk.run().state;
        let State::Asking(question) = &state else {
            return state;
        };
        let answer = match question {
            Question::PlaceGoneHere { .. } | Question::FolderGone => Answer::Back,
            _ => Answer::Go,
        };
        desk.engine().answer(answer).unwrap();
    }
}

/// Several files are carried at once, and what became of each is heard late and in any order, while the engine looks
/// at both sides again and again.
fn at_once(desk: &mut Desk, random: &mut fastrand::Rng) {
    let mut done = vec![];
    for _ in 0..random.usize(1..20) {
        for id in desk.cloud.news() {
            desk.engine().changed_there(Some(&id));
        }
        desk.engine().step();
        while let Some(job) = desk.engine().next_job() {
            done.push(desk.engine().carrier().run(job));
        }
        if !done.is_empty() && random.bool() {
            let outcome = done.swap_remove(random.usize(0..done.len()));
            desk.engine().finish(outcome);
        }
        desk.clock.fetch_add(random.i64(0..3_000), Ordering::SeqCst);
    }
    for outcome in done {
        desk.engine().finish(outcome);
    }
}

/// Both sides have the same, and what is on one alone is told.
fn compare(desk: &mut Desk) -> Result<(), String> {
    let status = desk.status();
    if status.state != State::Even {
        return Err(format!("it ends as {:?}", status.state));
    }
    let items = desk.cloud.items();
    let told_here: HashSet<String> = status.troubles.iter().map(|t| t.path.clone()).collect();
    let told_there: HashSet<Id> = status
        .troubles
        .iter()
        .filter_map(|t| t.id.clone())
        .collect();
    let system = Shared(desk.memory.clone()).system();
    let entries = desk.engine().known().entries().clone();
    let without = desk.engine().without().to_vec();
    let is_out = |id: &str| {
        let mut at = Some(id);
        while let Some(id) = at.filter(|id| !without.iter().any(|out| out == id)) {
            at = items.get(id).map(|item| item.parent.as_str());
        }
        at.is_some()
    };
    let mut paths = HashSet::new();
    for entry in entries.values() {
        let mut path = entry.here.clone();
        let mut at = &entry.parent;
        while let Some(folder) = entries.get(at) {
            path = format!("{}/{path}", folder.here);
            at = &folder.parent;
        }
        paths.insert(path.clone());
        if entry.id == MINE {
            continue;
        }
        let item = items
            .get(&entry.id)
            .ok_or(format!("{path} is not in Drive"))?;
        if told_there.contains(&entry.id) {
            continue;
        }
        if told_here
            .iter()
            .any(|told| told.starts_with(&format!("{path}/")))
        {
            // A folder that stays because of something in it.
            continue;
        }
        let seen = Shared(desk.memory.clone()).look(&desk.path(&path)).ok();
        let moved = seen.is_none_or(|seen| seen.identity != entry.seen.identity);
        if moved
            && status
                .troubles
                .iter()
                .any(|t| t.id.is_none() && matches!(t.why, Why::Locked | Why::LeftOut))
        {
            // It went into a new folder that does not go to Drive yet, and waits with it.
            continue;
        }
        if desk.cloud.is_gone(&entry.id) {
            return Err(format!("{path} is gone in Drive"));
        }
        if is_out(&entry.id) {
            return Err(format!("{path} is still here and was left out"));
        }
        // What moved into a folder that is kept out stays where it was.
        if item.parent != entry.parent && !told_there.contains(&item.parent) {
            return Err(format!("{path} is in another folder in Drive"));
        }
        let name = names::encode(&item.name, system);
        let ending = entry.ending().filter(|_| entry.form == Form::Named);
        let here = ending.and_then(|ending| link::without(&entry.here, ending));
        let here = here.unwrap_or(&entry.here);
        // What was kept out and is here no more has no name that could change, and what goes to a folder that has no
        // place here gets its name together with that.
        let is_there = item.parent == entry.parent;
        if seen.is_some()
            && is_there
            && name != here
            && !entry.numbered
            && names::decode(here) != item.name
        {
            return Err(format!("{path} is called {name} in Drive"));
        }
        if let Some((id, revision)) = desk.memory.away(&desk.path(&path)) {
            let last = item.versions.last().map(|last| last.revision);
            if id != entry.id || last != Some(revision) || entry.form != Form::InPlace {
                return Err(format!("{path} stands for {id} {revision}"));
            }
        } else if entry.form == Form::Named {
            let text = desk.text(&path).unwrap_or_default();
            let link = DocumentLink::read(text.as_bytes());
            if link.is_none_or(|link| link.file != entry.id) {
                return Err(format!("{path} stands for another: {text}"));
            }
        } else if entry.sort == known::Kind::File
            && desk.memory.bytes(&desk.path(&path)) != desk.cloud.bytes(&entry.id)
        {
            return Err(format!("{path} has other bytes in Drive"));
        }
    }
    for line in desk.here() {
        let path = path_of(&line);
        let mut at = path;
        let told = loop {
            if told_here.contains(at) {
                break true;
            }
            match at.rsplit_once('/') {
                Some((above, _)) => at = above,
                None => break false,
            }
        };
        // A folder that is left out stays for as long as something in it cannot go, which is told.
        let holds = told_here.iter().any(|told| {
            let inside = told.strip_prefix(path);
            inside.is_some_and(|inside| inside.starts_with('/'))
        });
        if !paths.contains(path) && !told && !holds && !path.split('/').any(names::passed_over) {
            return Err(format!("{path} is here alone"));
        }
    }
    for (id, item) in &items {
        if !desk.cloud.is_gone(id)
            && !entries.contains_key(id)
            && !told_there.contains(id)
            && !is_out(id)
        {
            // In a folder that is not here itself.
            let mut at = &item.parent;
            while let Some(folder) = items.get(at).filter(|_| !told_there.contains(at)) {
                at = &folder.parent;
            }
            if at != MINE {
                continue;
            }
            return Err(format!("{id} {} is in Drive alone", item.name));
        }
    }
    // What has begun to come and waits for something goes on where it is.
    let comings = desk.engine().known().comings().unwrap();
    let waits: Vec<_> = comings
        .iter()
        .filter(|coming| told_there.contains(&coming.id))
        .collect();
    let left = desk
        .memory
        .all(&desk.path(HOLD))
        .into_iter()
        .map(|(name, _)| name);
    let left: Vec<_> = left
        .filter(|name| !name.starts_with("replaced"))
        .filter(|name| !waits.iter().any(|coming| coming.name == *name))
        .collect();
    if left != ["folder"] {
        return Err(format!("left behind: {left:?}"));
    }
    Ok(())
}

/// From this seed on programs also have files open that keep their names meanwhile, as on Windows. The storms before
/// are the ones they always were.
const OPEN: u64 = 1_000_000;
/// And from this one on there are names that find another file on Windows.
const SHORT: u64 = 2_000_000;
/// And from this one on Ada leaves folders out, keeps names out, and says what becomes of conflicts, and Grace saves
/// even right before the last part of an upload. Half of the workspaces are from before Drive could refuse that part;
/// there she does not.
const MORE: u64 = 3_000_000;
/// And from this one on several files are carried at once.
const LATE: u64 = 4_000_000;
/// And from this one on Ada chooses which files are fetched when they are opened, frees space and opens them. In every
/// other storm the system has files of its own for that.
const STANDING: u64 = 5_000_000;
/// And from this one on programs write into such files without having read them, and have files open that give way all
/// the same.
const PARTS: u64 = 6_000_000;
/// And from this one on Ada takes what stands for files out of the folder, which is no wish to remove them from Drive.
const OUT: u64 = 7_000_000;

/// What Ada takes out of the folder, or removes without the bin, and what she says about it.
fn taking_out(desk: &mut Desk, random: &mut fastrand::Rng, storm: &Mutex<Storm>) {
    let line = match random.usize(0..8) {
        0..=3 => {
            // Where nobody else does anything, it can be told what comes of it.
            let is_alone = desk.fuse.meanwhile.lock().unwrap().is_none();
            if is_alone {
                run(desk);
            }
            let all = desk.here().into_iter();
            let all: Vec<String> = all.filter(|line| line.ends_with(['~', '/'])).collect();
            if all.is_empty() {
                return;
            }
            let path = path_of(&all[random.usize(0..all.len())]).to_owned();
            if !path.contains('/') {
                return;
            }
            let text = desk.text(&path).unwrap_or_default();
            let of = DocumentLink::read(text.as_bytes()).map(|link| link.file);
            let of = of.filter(|id| !desk.cloud.is_gone(id));
            let inside = desk.memory.all(&desk.path(&path));
            let mut lost = storm.lock().unwrap();
            lost.drop_all(inside.into_iter().filter_map(|(_, bytes)| bytes));
            lost.drop_all(desk.memory.says(&desk.path(&path)));
            drop(lost);
            let done = desk.memory.remove(&desk.path(&path));
            desk.hear(&[&path]);
            if let Some(id) = of.filter(|_| done.is_ok() && is_alone) {
                run(desk);
                let log = &storm.lock().unwrap().log;
                assert!(
                    !desk.cloud.is_gone(&id),
                    "{path} stood for {id}, which is gone: {log:#?}"
                );
            }
            format!("Ada takes out {path}: {done:?}")
        }
        4 | 5 => {
            let out = desk.status().taken_out;
            let to_bin = random.bool();
            desk.engine().answer_taken_out(to_bin).unwrap();
            format!("Ada wants {out:?} in Drive's bin: {to_bin}")
        }
        _ => return,
    };
    storm.lock().unwrap().log.push(line);
}

/// What Ada says about the bytes of files, and the programs that open them.
fn standing(desk: &mut Desk, random: &mut fastrand::Rng, storm: &Mutex<Storm>) {
    let items = desk.cloud.items();
    let there: Vec<&Id> = items.keys().filter(|id| !desk.cloud.is_gone(id)).collect();
    let one = match there.len() {
        0 => MINE.to_owned(),
        much => there[random.usize(0..much)].clone(),
    };
    let one = if random.usize(0..4) == 0 {
        MINE.to_owned()
    } else {
        one
    };
    let away: Vec<String> = desk
        .here()
        .into_iter()
        .filter(|line| line.ends_with('~'))
        .collect();
    let line = match random.usize(0..10) {
        0 | 1 => {
            desk.engine().choose(&one, Choice::Fetched).unwrap();
            format!("Ada wants {one:?} when it is opened")
        }
        2 => {
            desk.engine().choose(&one, Choice::Kept).unwrap();
            format!("Ada always wants {one:?}")
        }
        3 | 4 => {
            desk.engine().free_up(&one).unwrap();
            format!("Ada frees the space of {one:?}")
        }
        5 | 6 if !away.is_empty() => {
            let path = away[random.usize(0..away.len())]
                .trim_end_matches('~')
                .to_owned();
            if desk.memory.away(&desk.path(&path)).is_some() {
                let came = desk.open(&path);
                format!("a program opens {path}: {came}")
            } else {
                let text = desk.text(&path).unwrap_or_default();
                let link = DocumentLink::read(text.as_bytes()).unwrap();
                desk.engine().open_up(&link.file);
                format!("Ada opens {path}")
            }
        }
        7 | 8 if desk.memory.options.lock().unwrap().placeholders => {
            let all = desk.here().into_iter();
            let all: Vec<String> = all.map(|line| path_of(&line).to_owned()).collect();
            if all.is_empty() {
                return;
            }
            let path = &all[random.usize(0..all.len())];
            let pin = [Pin::Kept, Pin::Freed, Pin::None][random.usize(0..3)];
            desk.memory.pin(&desk.path(path), pin).unwrap();
            desk.hear(&[path]);
            format!("Explorer says {pin:?} of {path}")
        }
        _ => return,
    };
    storm.lock().unwrap().log.push(line);
}
/// The path in a line of `Desk::here`.
fn path_of(line: &str) -> &str {
    line.split_once('=')
        .map_or(line.trim_end_matches(['/', '~']), |(path, _)| path)
}

/// Programs that have files open which go wherever somebody moves them, and what they still write.
fn holding(desk: &mut Desk, random: &mut fastrand::Rng, storm: &Mutex<Storm>, held: &mut Vec<u64>) {
    let line = match random.usize(0..12) {
        0 | 1 => {
            let files = desk.here().into_iter();
            let files: Vec<String> = files
                .filter_map(|line| Some(line.split_once('=')?.0.to_owned()))
                .collect();
            if files.is_empty() {
                return;
            }
            let file = &files[random.usize(0..files.len())];
            held.extend(desk.memory.hold(&desk.path(file)));
            format!("a program goes on with {file}")
        }
        2..=5 if !held.is_empty() => {
            let number = held[random.usize(0..held.len())];
            let Some(at) = desk.memory.held_at(number) else {
                return;
            };
            let mut storm = storm.lock().unwrap();
            let (token, before) = (storm.token(), desk.memory.says(&at));
            let done = desk.memory.write_held(number, token.as_bytes());
            // What was replaced or removed meanwhile is so for the program too.
            let is_here = at.starts_with(ROOT) && !at.starts_with(desk.path(HOLD));
            storm.drop_all(before.filter(|_| done.is_ok()));
            if done.is_err() || !is_here {
                storm.over.insert(token.clone());
            }
            storm.anew.insert(token.clone());
            desk.engine().changed_here(Some(std::slice::from_ref(&at)));
            format!("the program writes {token} into {}: {done:?}", at.display())
        }
        6 => {
            held.clear();
            desk.memory.close().unwrap();
            "no program goes on".into()
        }
        _ => return,
    };
    storm.lock().unwrap().log.push(line);
}

/// What Ada says in the client.
fn settings(desk: &mut Desk, random: &mut fastrand::Rng, storm: &Mutex<Storm>) {
    let line = match random.usize(0..14) {
        0 => {
            let items = desk.cloud.items();
            let mut folders = items.iter().filter(|(_, item)| item.sort == Sort::Folder);
            let much = folders.clone().count();
            if much == 0 {
                return;
            }
            let (id, item) = folders.nth(random.usize(0..much)).unwrap();
            desk.engine().leave_out(id).unwrap();
            format!("Ada leaves out {id} {}", item.name)
        }
        1 | 2 => {
            let Some(id) = desk.engine().without().first().cloned() else {
                return;
            };
            desk.engine().take_in(&id).unwrap();
            format!("Ada takes {id} in again")
        }
        3 => {
            let rules = [
                &["c"][..],
                &[],
                &["*.tmp", "team/b.txt"],
                &["Team"],
                &["?.txt"],
            ];
            let rules = rules[random.usize(0..rules.len())];
            let rules: Vec<String> = rules.iter().map(|rule| (*rule).into()).collect();
            desk.engine().ignore(&rules).unwrap();
            format!("Ada keeps out {rules:?}")
        }
        4..=6 => {
            let conflicts = desk.status().conflicts;
            if conflicts.is_empty() {
                return;
            }
            let one = &conflicts[random.usize(0..conflicts.len())];
            let keep = [Keep::Mine, Keep::Theirs, Keep::Both][random.usize(0..3)];
            let goes = desk.memory.says(&desk.path(&one.of));
            let why = desk.engine().resolve(&one.copy, keep).unwrap();
            if keep == Keep::Mine && why.is_none() {
                storm.lock().unwrap().drop_all(goes);
            }
            format!("Ada keeps {keep:?} of {one:?}: {why:?}")
        }
        _ => return,
    };
    storm.lock().unwrap().log.push(line);
}

fn storm(seed: u64) -> Result<(), String> {
    let system = [System::Mac, System::Windows, System::Linux][seed as usize % 3];
    let mut desk = Desk::new(system, seed);
    let mut random = fastrand::Rng::with_seed(seed);
    {
        let mut options = desk.memory.options.lock().unwrap();
        (options.exchanges, options.born) = (random.bool(), random.bool());
        // Three systems and two ways, so that each of them has both.
        options.placeholders = seed >= STANDING && seed % 2 == 1;
    }
    desk.cloud.options.lock().unwrap().no_first_hash = random.bool();
    let storm = Arc::new(Mutex::new(Storm {
        random: random.fork(),
        names: if (SHORT..MORE).contains(&seed) { 11 } else { 9 },
        written: 0,
        in_parts: seed >= PARTS,
        over: HashSet::new(),
        anew: HashSet::new(),
        log: vec![],
    }));
    for _ in 0..6 {
        storm.lock().unwrap().grace(&desk.cloud);
    }
    run(&mut desk);
    let calm = random.bool();
    let is_old = seed < MORE || random.bool();
    desk.cloud.options.lock().unwrap().is_old = is_old;
    let mut held = vec![];
    for _ in 0..30 {
        if seed >= OPEN {
            match random.usize(0..6) {
                0 | 1 => {
                    let files = desk.here().into_iter();
                    let files: Vec<String> = files
                        .filter_map(|line| Some(line.split_once('=')?.0.to_owned()))
                        .collect();
                    if !files.is_empty() {
                        let file = &files[random.usize(0..files.len())];
                        desk.memory.open(&desk.path(file)).unwrap();
                        let line = format!("a program has {file} open");
                        storm.lock().unwrap().log.push(line);
                    }
                }
                2 => {
                    desk.memory.close().unwrap();
                    let line = "nothing is open any more".into();
                    storm.lock().unwrap().log.push(line);
                }
                _ => {}
            }
        }
        if seed >= MORE {
            settings(&mut desk, &mut random, &storm);
        }
        if seed >= STANDING {
            standing(&mut desk, &mut random, &storm);
        }
        if seed >= PARTS {
            holding(&mut desk, &mut random, &storm, &mut held);
        }
        if seed >= OUT {
            taking_out(&mut desk, &mut random, &storm);
        }
        match random.usize(0..12) {
            0..=3 => {
                let paths = storm.lock().unwrap().ada(&desk.memory);
                let news: Option<&[PathBuf]> = (random.usize(0..10) > 0).then_some(&paths);
                desk.engine().changed_here(news);
            }
            4..=6 => storm.lock().unwrap().grace(&desk.cloud),
            7 => {
                run(&mut desk);
            }
            8 => desk.cloud.options.lock().unwrap().lost = random.u32(0..30),
            9 if !calm => {
                // Others at the worst moments. What Grace saves between the last look at a file and the last part of
                // an upload is replaced by an older workspace: that one has no way to refuse the part.
                let (storm, memory, cloud) =
                    (storm.clone(), desk.memory.clone(), desk.cloud.clone());
                let (rounds, mut random) = (random.usize(0..40), random.fork());
                *desk.fuse.meanwhile.lock().unwrap() = Some(Box::new(move |step| {
                    if random.usize(0..25) == 0 && (step != "send_last" || !is_old) {
                        storm.lock().unwrap().grace(&cloud);
                    }
                    if random.usize(0..25) == 0 {
                        storm.lock().unwrap().ada(&memory);
                    }
                }));
                for _ in 0..rounds {
                    desk.round();
                }
                *desk.fuse.meanwhile.lock().unwrap() = None;
                desk.engine().changed_here(None);
            }
            10 => {
                desk.fuse.set(random.i64(0..60));
                desk.run();
                if random.bool() {
                    desk.memory.power_cut(&mut random);
                }
                storm
                    .lock()
                    .unwrap()
                    .log
                    .push("the engine starts again".into());
                desk.restart();
            }
            _ if seed >= LATE && random.bool() => at_once(&mut desk, &mut random),
            _ => {
                for _ in 0..random.usize(0..12) {
                    let news = desk.cloud.news();
                    for id in news {
                        desk.engine().changed_there(Some(&id));
                    }
                    desk.round();
                }
            }
        }
    }
    desk.cloud.options.lock().unwrap().lost = 0;
    run(&mut desk);
    desk.memory.close().unwrap();
    // Whatever was missed on the way is found by looking at everything, as every start and every hour do.
    desk.engine().try_again();
    run(&mut desk);
    let storm = storm.lock().unwrap();
    let (here, there) = (desk.here(), desk.cloud.items());
    let told = |what: String| {
        let log = storm.log.join("\n");
        format!("seed {seed}: {what}\n{log}\n{here:#?}\n{there:#?}")
    };
    let mut kept: HashSet<String> = HashSet::new();
    let put_by = format!("{HOLD}/replaced/");
    for (path, bytes) in desk.memory.all(Path::new("/")) {
        // What was put by for a while is not what keeps anything.
        let bytes = bytes.filter(|_| !path.contains(&put_by));
        kept.extend(bytes.map(|bytes| String::from_utf8(bytes).unwrap()));
    }
    for id in desk.cloud.items().keys() {
        kept.extend(
            desk.cloud
                .bytes(id)
                .map(|bytes| String::from_utf8(bytes).unwrap()),
        );
    }
    // Whoever wrote into a file whose bytes were only in Drive replaced those.
    let items = desk.cloud.items();
    let versions = items.iter().flat_map(|(id, item)| {
        let versions = item.versions.iter();
        versions.map(move |version| (is_elsewhere(id, version.revision), version))
    });
    let replaced = versions
        .filter(|(line, _)| storm.over.contains(str::from_utf8(line).unwrap()))
        .map(|(_, version)| String::from_utf8(version.bytes.to_vec()).unwrap());
    let next = items.values().flat_map(|item| item.versions.windows(2));
    let next = next.map(|pair| (&pair[0].bytes, &pair[1].bytes));
    let next = next.filter(|(_, next)| storm.anew.contains(str::from_utf8(next).unwrap()));
    let next = next.filter(|_| seed >= STANDING);
    let replaced: HashSet<String> = replaced
        .chain(next.map(|(before, _)| String::from_utf8(before.to_vec()).unwrap()))
        .collect();
    // A file may have several, one behind the other.
    let all = kept.iter().chain(&storm.over).chain(&replaced);
    let all = all.flat_map(|text| text.split('<').skip(1));
    let all: HashSet<&str> = all
        .map(|token| token.split('>').next().unwrap().trim_end_matches('x'))
        .collect();
    for number in 1..=storm.written {
        if !all.contains(number.to_string().as_str()) {
            return Err(told(format!("<{number}> is lost")));
        }
    }
    // Nobody here copies anything, and still one copy can come of an accident: a file that is renamed before the engine
    // noted that it had put it there, or between two looks at the folder, is a new one to it, and what Drive has comes
    // once more. Two of these meet about once in ten thousand storms. Whatever multiplies goes on past that.
    let mut words: HashMap<Vec<u8>, usize> = HashMap::new();
    for (id, item) in desk.cloud.items() {
        let last = item.versions.last().filter(|last| !last.bytes.is_empty());
        if let Some(last) = last.filter(|_| !desk.cloud.is_gone(&id)) {
            *words.entry(last.bytes.to_vec()).or_default() += 1;
        }
    }
    if let Some((token, times)) = words.iter().find(|(_, times)| **times > 3) {
        let token = String::from_utf8_lossy(token);
        return Err(told(format!("{token} is in Drive {times} times")));
    }
    let (status, here) = (desk.status(), desk.here());
    let known: Vec<_> = desk
        .engine()
        .known()
        .entries()
        .values()
        .map(|e| (e.id.clone(), e.parent.clone(), e.here.clone()))
        .collect();
    compare(&mut desk).map_err(|what| told(format!("{what}\n{status:#?}\n{here:#?}\n{known:?}")))
}

/// Storms that once ended badly, out of some hundred thousand.
const FOUND: [u64; 25] = [
    109413, 109901, 117043, 125817, 125951, 127958, 128627, 233224, 236004, 236978, 239121, 331916,
    417278, 421349, 577643, 608256, 612970, 750482, 6036432, 6039233, 6045659, 6047776, 2302384,
    4306122, 6410963,
];

#[test]
fn nothing_is_lost_and_both_sides_agree() {
    let number = |name: &str, otherwise: u64| {
        std::env::var(name)
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(otherwise)
    };
    let (first, count) = (number("STORM", 0), number("STORMS", 300));
    let mut bad = vec![];
    let found = FOUND.into_iter().filter(|_| count > 1);
    let later = [OPEN, SHORT, MORE, LATE, STANDING, PARTS, OUT]
        .into_iter()
        .flat_map(|from| from..from + count);
    let later = later.filter(|_| first == 0 && count > 1);
    for seed in found.chain(first..first + count).chain(later) {
        // The last line before a panic says which one to run again.
        println!("STORM={seed} STORMS=1");
        if let Err(told) = storm(seed) {
            bad.push(told);
        }
    }
    if let Some(told) = bad.first() {
        for told in &bad {
            println!("BAD {}", told.lines().next().unwrap_or_default());
        }
        panic!("{} of {count} went wrong. {told}", bad.len());
    }
}
