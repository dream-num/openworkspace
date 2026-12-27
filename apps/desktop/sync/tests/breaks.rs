//! The engine is ended at every single step of everything it does, and started again. Afterwards both sides have to
//! be what they are when nothing breaks.

use ows_sync::{
    known::Choice,
    names::System,
    remote::{Id, Kept, MINE, Sort},
    report::State,
    testing::desk::Desk,
};
use std::{ops::Range, path::Path};

/// Everything on both sides and in both trashes, without ids and times.
fn picture(desk: &Desk) -> Vec<String> {
    let mut all = desk.here();
    let items = desk.cloud.items();
    for (id, item) in &items {
        let mut path = item.name.clone();
        let mut at = &item.parent;
        while let Some(folder) = items.get(at) {
            path = format!("{}/{path}", folder.name);
            at = &folder.parent;
        }
        let bytes = desk.cloud.bytes(id).unwrap_or_default();
        let gone = if desk.cloud.is_gone(id) {
            "gone"
        } else {
            "there"
        };
        all.push(format!(
            "{gone}: {path}={}",
            String::from_utf8_lossy(&bytes)
        ));
    }
    for (path, bytes) in desk.memory.all(Path::new("/trash")) {
        let name = path.split_once(' ').map_or("", |(_, name)| name);
        let bytes = bytes.unwrap_or_default();
        all.push(format!("trash: {name}={}", String::from_utf8_lossy(&bytes)));
    }
    all.sort();
    all
}

#[derive(Clone, Copy, Debug)]
struct Way {
    /// What was not on the disk yet is lost too.
    power: bool,
    exchanges: bool,
    /// Drive knows a hash of files that were never changed.
    hashes: bool,
    /// The system has files of its own for those whose bytes are only in Drive.
    in_place: bool,
}

/// `before` makes both sides the same; `then` is what happens on them; what the engine makes of it is broken off.
fn at_every_step(before: impl Fn(&mut Desk), then: impl Fn(&mut Desk)) {
    in_ways(0..8, before, then);
}
/// The same with files whose bytes are only in Drive, of both kinds.
fn at_every_step_standing(before: impl Fn(&mut Desk), then: impl Fn(&mut Desk)) {
    in_ways(0..16, before, then);
}
fn in_ways(ways: Range<u32>, before: impl Fn(&mut Desk), then: impl Fn(&mut Desk)) {
    let mut broken = 0;
    for bits in ways {
        let way = Way {
            power: bits & 1 == 1,
            exchanges: bits & 2 == 2,
            hashes: bits & 4 == 4,
            in_place: bits & 8 == 8,
        };
        let start = || {
            let system = [System::Mac, System::Windows][usize::from(way.in_place)];
            let mut desk = Desk::new(system, 7);
            {
                let mut options = desk.memory.options.lock().unwrap();
                (options.exchanges, options.placeholders) = (way.exchanges, way.in_place);
            }
            desk.cloud.options.lock().unwrap().no_first_hash = !way.hashes;
            before(&mut desk);
            assert_eq!(desk.run_through().state, State::Even);
            then(&mut desk);
            desk
        };
        let mut desk = start();
        let first = desk.fuse.burnt();
        let status = desk.run_through();
        assert_eq!((status.state, status.troubles), (State::Even, vec![]));
        let (whole, steps) = (picture(&desk), desk.fuse.burnt() - first);
        assert!(steps > 3, "only {steps} steps");
        for step in 0..steps {
            for seed in 0..if way.power { 4 } else { 1 } {
                let mut desk = start();
                desk.fuse.set(step);
                desk.run_through();
                assert!(desk.fuse.is_blown(), "{way:?}: step {step} never came");
                if way.power {
                    let mut random = fastrand::Rng::with_seed(seed * 1000 + step as u64);
                    desk.memory.power_cut(&mut random);
                }
                desk.restart();
                let status = desk.run_through();
                let after = picture(&desk);
                assert_eq!(
                    after, whole,
                    "{way:?}: broken at step {step} of {steps}, {status:#?}"
                );
                assert_eq!((status.state, status.troubles), (State::Even, vec![]));
                broken += 1;
            }
        }
    }
    println!("broken off {broken} times");
}

fn id(desk: &Desk, path: &str) -> Id {
    desk.there(path)
        .unwrap_or_else(|| panic!("{path} is not there"))
}
fn plan(desk: &mut Desk) {
    desk.cloud.file(MINE, "Plan.txt", b"the first plan");
}

#[test]
fn a_new_file_goes_to_drive() {
    at_every_step(plan, |desk| desk.save("My files/New.txt", "something new"));
}
#[test]
fn new_folders_go_to_drive() {
    at_every_step(plan, |desk| {
        desk.make_folder("My files/A");
        desk.make_folder("My files/A/B");
        desk.save("My files/A/B/c.txt", "deep");
    });
}
#[test]
fn a_changed_file_goes_to_drive() {
    at_every_step(plan, |desk| desk.save("My files/Plan.txt", "a second plan"));
}
#[test]
fn new_files_come_here() {
    at_every_step(plan, |desk| {
        let folder = desk.cloud.folder(MINE, "Team");
        desk.cloud.file(&folder, "a.txt", b"some bytes");
        desk.cloud.file(&folder, "A.txt", b"with a number");
        desk.cloud
            .add(&folder, "Budget", Sort::Document("sheet".into()));
    });
}
#[test]
fn a_changed_file_comes_here() {
    at_every_step(plan, |desk| {
        desk.cloud.save(&id(desk, "Plan.txt"), b"a second plan")
    });
}
#[test]
fn both_changed_it() {
    at_every_step(plan, |desk| {
        desk.cloud.save(&id(desk, "Plan.txt"), b"a plan by Grace");
        desk.save("My files/Plan.txt", "a plan by Ada");
    });
}
#[test]
fn both_made_one() {
    at_every_step(plan, |desk| {
        desk.cloud.file(MINE, "Both.txt", b"by Grace");
        desk.save("My files/Both.txt", "by Ada");
        desk.cloud.file(MINE, "Same.txt", b"the same");
        desk.save("My files/Same.txt", "the same");
    });
}
fn team(desk: &mut Desk) {
    let team = desk.cloud.folder(MINE, "Team");
    let deep = desk.cloud.folder(&team, "Deep");
    desk.cloud.file(&team, "a.txt", b"a");
    desk.cloud.file(&deep, "b.txt", b"b");
    desk.cloud.file(MINE, "c.txt", b"c");
}
#[test]
fn it_moved_here() {
    at_every_step(team, |desk| {
        desk.rename("My files/Team/a.txt", "My files/z.txt");
        desk.rename("My files/Team", "My files/Crew");
        desk.rename("My files/c.txt", "My files/Crew/Deep/c.txt");
    });
}
#[test]
fn it_moved_there() {
    at_every_step(team, |desk| {
        let (a, c) = (id(desk, "Team/a.txt"), id(desk, "c.txt"));
        let team = id(desk, "Team");
        desk.cloud.change(&a, |item| {
            (item.name, item.parent) = ("c.txt".into(), MINE.into())
        });
        desk.cloud.change(&c, |item| item.name = "d.txt".into());
        desk.cloud.change(&team, |item| item.name = "Crew".into());
    });
}
#[test]
fn it_is_removed_here() {
    at_every_step(team, |desk| {
        desk.delete("My files/Team");
        desk.delete("My files/c.txt");
    });
}
#[test]
fn it_is_removed_there() {
    at_every_step(team, |desk| {
        for path in ["Team", "c.txt"] {
            let id = id(desk, path);
            desk.cloud.change(&id, |item| item.trashed = true);
        }
    });
}
#[test]
fn it_is_removed_there_and_changed_here() {
    at_every_step(team, |desk| {
        desk.save("My files/Team/Deep/b.txt", "work");
        let id = id(desk, "Team");
        desk.cloud.change(&id, |item| item.trashed = true);
    });
}
#[test]
fn it_becomes_protected() {
    at_every_step(
        |desk| {
            team(desk);
            plan(desk);
        },
        |desk| {
            // Listed as protected, which the other scenes have nothing of. So it is hidden right after.
            let id = id(desk, "c.txt");
            desk.cloud
                .change(&id, |item| item.kept_there = Some(Kept::Protected));
            for _ in 0..3 {
                desk.hear(&[]);
                desk.round();
            }
            desk.cloud.change(&id, |item| item.hidden = true);
            desk.save("My files/Plan.txt", "work");
        },
    );
}
#[test]
fn a_folder_is_no_longer_kept() {
    at_every_step(team, |desk| {
        desk.save("My files/c.txt", "not sent yet");
        desk.engine().leave(MINE).unwrap();
    });
}

/// Two large files whose bytes are only in Drive, and one that is here.
fn films(desk: &mut Desk) {
    let films = desk.cloud.folder(MINE, "Films");
    desk.cloud.file(&films, "one.mov", b"the first film");
    desk.cloud.file(&films, "two.mov", b"the second film");
    desk.cloud.file(MINE, "Plan.txt", b"the plan");
    desk.engine().choose(&films, Choice::Fetched).unwrap();
}
/// What stands here for a file.
fn standing(desk: &Desk, path: &str) -> String {
    let in_place = desk.memory.options.lock().unwrap().placeholders;
    format!("{path}{}", if in_place { "" } else { ".indrive" })
}
#[test]
fn what_stands_for_files_comes_here() {
    at_every_step_standing(plan, |desk| {
        films(desk);
        desk.make_folder("My files/Mine");
        desk.save("My files/Mine/new.txt", "new");
    });
}
#[test]
fn their_bytes_come_here() {
    at_every_step_standing(films, |desk| {
        let films = id(desk, "Films");
        desk.engine().choose(&films, Choice::Kept).unwrap();
        desk.cloud.save(&id(desk, "Films/two.mov"), b"a new cut");
    });
}
#[test]
fn their_space_is_freed() {
    at_every_step_standing(plan, |desk| {
        desk.cloud.file(MINE, "Large.bin", b"another one, large");
        assert_eq!(desk.run().state, State::Even);
        desk.save("My files/Plan.txt", "a second plan");
        desk.engine().free_up(MINE).unwrap();
    });
}
#[test]
fn they_change_there() {
    at_every_step_standing(films, |desk| {
        let (one, two) = (id(desk, "Films/one.mov"), id(desk, "Films/two.mov"));
        desk.cloud.change(&one, |item| {
            (item.name, item.parent) = ("first.mov".into(), MINE.into())
        });
        desk.cloud.save(&two, b"a new cut");
    });
}
#[test]
fn they_go_there() {
    at_every_step_standing(films, |desk| {
        let (one, films) = (id(desk, "Films/one.mov"), id(desk, "Films"));
        desk.cloud.change(&one, |item| item.parent = MINE.into());
        desk.cloud.change(&films, |item| item.trashed = true);
    });
}
#[test]
fn they_move_and_go_here() {
    at_every_step_standing(films, |desk| {
        desk.rename(
            &standing(desk, "My files/Films/one.mov"),
            &standing(desk, "My files/first.mov"),
        );
        desk.delete(&standing(desk, "My files/Films/two.mov"));
        desk.rename("My files/Films", "My files/Cinema");
    });
}
#[test]
fn the_folder_is_no_longer_kept_with_them() {
    at_every_step_standing(films, |desk| {
        desk.save("My files/Plan.txt", "not sent yet");
        desk.engine().leave(MINE).unwrap();
    });
}
#[test]
fn somebody_writes_into_one() {
    // A program that saves without reading. Under a name of its own it would not be the film that is changed by that,
    // but a new file, which may get one name or another.
    in_ways(8..16, films, |desk| {
        desk.save(&standing(desk, "My files/Films/one.mov"), "a word");
        desk.cloud.save(&id(desk, "Films/two.mov"), b"a new cut");
    });
}
