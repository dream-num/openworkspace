//! What the person says about their folder: what stays out of it, which version it is to be, and when to rest. And
//! what a first sync says beforehand.

use super::*;
use ows_sync::{
    carry::Job,
    files::Files,
    first::{First, Much, first},
    names::HOLD,
    pace::Limits,
    report::Keep,
    testing::{desk::ROOT, memory::Shared},
};
use std::path::Path;

const DAY: i64 = 24 * 60 * 60 * 1000;

fn old(desk: &Desk) -> Vec<String> {
    let all = desk.memory.all(&desk.path(&format!("{HOLD}/replaced")));
    let files = all.into_iter().filter_map(|(path, bytes)| {
        // Without the time in it.
        let (name, rest) = path.rsplit('/').next()?.split_once(" (")?;
        let (_, ending) = rest.split_once(')')?;
        let name = format!("{name}{ending}");
        Some(format!("{name}={}", String::from_utf8(bytes?).unwrap()))
    });
    files.collect()
}

#[test]
fn a_folder_in_a_kept_one_is_left_out() {
    let mut desk = with(&[
        ("Films/one.mov", "1"),
        ("Films/Cuts/two.mov", "2"),
        ("Plan.txt", "plan"),
    ]);
    let films = desk.there("Films").unwrap();
    desk.save("My files/Films/three.mov", "3");
    desk.engine().leave_out(&films).unwrap();
    // What Drive does not have yet goes there first.
    even(&mut desk);
    assert_eq!(drive(&desk, "Films/three.mov").unwrap(), "3");
    assert_eq!(desk.here(), ["My files/", "My files/Plan.txt=plan"]);
    assert_eq!(desk.engine().without(), std::slice::from_ref(&films));
    // Nothing of it comes, and nothing else can take its name.
    desk.cloud.file(&films, "four.mov", b"4");
    desk.make_folder("My files/films");
    desk.save("My files/films/mine.mov", "mine");
    even_but_for(&mut desk, &[("My files/films", Why::LeftOut)]);
    assert_eq!(desk.there("films"), None);
    desk.rename("My files/films", "My files/My films");
    desk.restart();
    even(&mut desk);
    assert_eq!(drive(&desk, "My films/mine.mov").unwrap(), "mine");
    desk.engine().take_in(&films).unwrap();
    even(&mut desk);
    assert_eq!(desk.text("My files/Films/Cuts/two.mov").unwrap(), "2");
    assert_eq!(desk.text("My files/Films/four.mov").unwrap(), "4");
    // Whoever leaves the whole of it and takes it again begins anew.
    desk.engine().leave_out(&films).unwrap();
    even(&mut desk);
    desk.engine().leave(MINE).unwrap();
    even(&mut desk);
    assert_eq!(desk.here(), [""; 0]);
    assert_eq!(desk.engine().without(), [""; 0]);
    desk.engine().keep(MINE).unwrap();
    even(&mut desk);
    assert_eq!(desk.text("My files/Films/one.mov").unwrap(), "1");
}

#[test]
fn names_are_kept_out_on_both_sides() {
    let mut desk = with(&[("web/index.js", "js"), ("old.log", "old")]);
    let rules = ["node_modules/", " *.log", "*.log", ""].map(String::from);
    desk.engine().ignore(&rules).unwrap();
    assert_eq!(desk.engine().ignored(), ["node_modules", "*.log"]);
    desk.make_folder("My files/web/node_modules");
    desk.make_folder("My files/web/node_modules/left-pad");
    desk.save("My files/web/node_modules/left-pad/index.js", "pad");
    desk.save("My files/web/new.log", "new");
    desk.cloud.file(MINE, "there.log", b"there");
    even_but_for(
        &mut desk,
        &[
            ("My files/there.log", Why::Ignored),
            ("My files/web/new.log", Why::Ignored),
            ("My files/web/node_modules", Why::Ignored),
        ],
    );
    assert_eq!(desk.there("web/node_modules"), None);
    assert_eq!(desk.text("My files/there.log"), None);
    // What both had goes on.
    desk.save("My files/old.log", "older");
    desk.run();
    assert_eq!(drive(&desk, "old.log").unwrap(), "older");
    // A folder that goes in Drive takes with it what nobody wanted there: this computer's trash has it.
    let web = desk.there("web").unwrap();
    desk.cloud.change(&web, |item| item.trashed = true);
    even_but_for(&mut desk, &[("My files/there.log", Why::Ignored)]);
    assert!(desk.here().iter().all(|path| !path.contains("web")));
    // Without the rules everything goes both ways.
    desk.engine().ignore(&[]).unwrap();
    desk.save("My files/last.log", "last");
    even(&mut desk);
    assert_eq!(drive(&desk, "last.log").unwrap(), "last");
    assert_eq!(desk.text("My files/there.log").unwrap(), "there");
}

/// Ada and Grace both changed the plan. Answers where Ada's is.
fn conflict(desk: &mut Desk) -> String {
    let id = desk.there("Plan.txt").unwrap();
    desk.save("My files/Plan.txt", "from Ada");
    desk.cloud.save(&id, b"from Grace");
    even(desk);
    let conflicts = desk.status().conflicts;
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].of, "My files/Plan.txt");
    conflicts[0].copy.clone()
}

#[test]
fn a_conflict_is_settled_by_the_person() {
    for keep in [Keep::Mine, Keep::Theirs, Keep::Both] {
        let mut desk = with(&[("Plan.txt", "plan")]);
        let id = desk.there("Plan.txt").unwrap();
        let copy = conflict(&mut desk);
        // It is known after a start as well, and under another name of the file.
        desk.restart();
        even(&mut desk);
        desk.rename("My files/Plan.txt", "My files/The plan.txt");
        even(&mut desk);
        assert_eq!(desk.status().conflicts[0].of, "My files/The plan.txt");
        if keep == Keep::Mine {
            // Not while a program has it open.
            desk.memory
                .open(&desk.path("My files/The plan.txt"))
                .unwrap();
            assert_eq!(
                desk.engine().resolve(&copy, keep).unwrap(),
                Some(Why::InUse)
            );
            desk.memory.close().unwrap();
        }
        assert_eq!(desk.engine().resolve(&copy, keep).unwrap(), None);
        assert_eq!(desk.status().conflicts, []);
        even(&mut desk);
        let expected = if keep == Keep::Mine {
            "from Ada"
        } else {
            "from Grace"
        };
        assert_eq!(desk.text("My files/The plan.txt").unwrap(), expected);
        assert_eq!(drive(&desk, "The plan.txt").unwrap(), expected);
        assert_eq!(desk.there("The plan.txt"), Some(id), "it is the same file");
        let is_there = desk.text(&copy).is_some();
        assert_eq!(is_there, keep == Keep::Both);
        let (_, name) = copy.split_once('/').unwrap();
        assert_eq!(desk.there(name).is_some(), keep == Keep::Both);
        // Grace's version is still found on this computer.
        let put_by = old(&desk);
        assert_eq!(
            put_by.contains(&"The plan.txt=from Grace".into()),
            keep == Keep::Mine
        );
        // Nothing is asked twice.
        assert_eq!(desk.engine().resolve(&copy, Keep::Mine).unwrap(), None);
        desk.restart();
        even(&mut desk);
        assert_eq!(desk.status().conflicts, []);
    }
}

#[test]
fn a_conflict_ends_when_one_version_is_left() {
    let mut desk = with(&[("Plan.txt", "plan")]);
    let copy = conflict(&mut desk);
    desk.delete(&copy);
    even(&mut desk);
    assert_eq!(desk.status().conflicts, []);
    // The same name again, which has nothing to do with it.
    desk.save(&copy, "another file");
    even(&mut desk);
    assert_eq!(desk.status().conflicts, []);
}

#[test]
fn a_pause_ends_by_itself() {
    let mut desk = with(&[("a.txt", "a")]);
    let now = desk.clock.load(Ordering::SeqCst);
    desk.engine().pause_until(true, Some(now + DAY)).unwrap();
    desk.save("My files/a.txt", "b");
    desk.restart();
    let step = desk.engine().step();
    assert_eq!((step.again, step.wake_ms), (false, Some(now + DAY)));
    assert_eq!(desk.status().state, State::Paused);
    assert_eq!(desk.status().paused_until, Some(now + DAY));
    assert_eq!(drive(&desk, "a.txt").unwrap(), "a");
    desk.clock.store(now + DAY, Ordering::SeqCst);
    even(&mut desk);
    assert_eq!(drive(&desk, "a.txt").unwrap(), "b");
    assert_eq!(desk.status().paused_until, None);
    // One without an end stays, and one that is ended before its time leaves nothing.
    desk.engine()
        .pause_until(true, Some(now + 9 * DAY))
        .unwrap();
    desk.engine().pause(false).unwrap();
    desk.engine().pause(true).unwrap();
    assert_eq!(desk.engine().step().wake_ms, None);
}

#[test]
fn what_was_replaced_stays_for_a_month() {
    let mut desk = with(&[("Plan.txt", "one"), ("Sheet", "s")]);
    let id = desk.there("Plan.txt").unwrap();
    for (day, bytes) in [(0, "two"), (20, "three")] {
        desk.clock.fetch_add(day * DAY, Ordering::SeqCst);
        desk.cloud.save(&id, bytes.as_bytes());
        even(&mut desk);
    }
    assert_eq!(old(&desk), ["Plan.txt=one", "Plan.txt=two"]);
    // A file that is saved here is no version of Drive's that anything took the place of.
    desk.save("My files/Plan.txt", "four");
    even(&mut desk);
    assert_eq!(old(&desk).len(), 2);
    desk.clock.fetch_add(15 * DAY, Ordering::SeqCst);
    desk.cloud.save(&id, b"five");
    even(&mut desk);
    assert_eq!(old(&desk), ["Plan.txt=two", "Plan.txt=four"]);
    desk.clock.fetch_add(40 * DAY, Ordering::SeqCst);
    desk.engine().look_at_everything();
    even(&mut desk);
    assert_eq!(old(&desk), [""; 0]);
}

#[test]
fn a_changed_file_sends_its_new_blocks_alone() {
    let text = "0123456789abcdefghijklmnopqrstuvwxyz";
    let mut desk = with(&[("Film.mov", text)]);
    let sent = |desk: &Desk| {
        let (sent, taken) = (&desk.cloud.sent, &desk.cloud.taken);
        (
            sent.swap(0, Ordering::Relaxed),
            taken.swap(0, Ordering::Relaxed),
        )
    };
    let change = |desk: &mut Desk, from: &str, to: &str| {
        let text = desk.text("My files/Film.mov").unwrap().replace(from, to);
        desk.save("My files/Film.mov", &text);
        even(desk);
        assert_eq!(drive(desk, "Film.mov").unwrap(), text);
    };
    change(&mut desk, "9", "!");
    // The block with the change, and the last one, which is always sent.
    assert_eq!(sent(&desk), (8, 28));
    // After a start as well, and for something that moved everything behind it.
    desk.restart();
    change(&mut desk, "4567", "4567....");
    assert_eq!(sent(&desk), (8, 32));
    // A version from Drive is known by its blocks too.
    let id = desk.there("Film.mov").unwrap();
    let theirs = desk
        .text("My files/Film.mov")
        .unwrap()
        .replace("rstu", "RSTU");
    desk.cloud.save(&id, theirs.as_bytes());
    even(&mut desk);
    change(&mut desk, "0123", "3210");
    assert_eq!(sent(&desk), (8, 32));
    // An older workspace is sent everything.
    desk.cloud.options.lock().unwrap().is_old = true;
    change(&mut desk, "3210", "0123");
    assert_eq!(sent(&desk), (40, 0));
    // A small file is not worth the question.
    desk.cloud.options.lock().unwrap().is_old = false;
    desk.save("My files/a.txt", "1234567");
    even(&mut desk);
    desk.save("My files/a.txt", "1234568");
    even(&mut desk);
    assert_eq!(sent(&desk), (14, 0));
}

/// What Grace saves in the very last moment is a conflict like any other, and nothing of hers is replaced.
#[test]
fn nothing_unseen_is_replaced() {
    for is_old in [false, true] {
        let mut desk = with(&[("Plan.txt", "plan")]);
        desk.cloud.options.lock().unwrap().is_old = is_old;
        let id = desk.there("Plan.txt").unwrap();
        desk.save("My files/Plan.txt", "from Ada");
        let (cloud, file) = (desk.cloud.clone(), id.clone());
        let mut once = true;
        *desk.fuse.meanwhile.lock().unwrap() = Some(Box::new(move |step| {
            if step == "send_last" && std::mem::take(&mut once) {
                cloud.save(&file, b"from Grace");
            }
        }));
        even(&mut desk);
        *desk.fuse.meanwhile.lock().unwrap() = None;
        let what: Vec<What> = happened(&mut desk)
            .into_iter()
            .map(|(what, _)| what)
            .collect();
        if is_old {
            // That one could only say that it happened.
            assert_eq!(what, [What::Replaced]);
            assert_eq!(drive(&desk, "Plan.txt").unwrap(), "from Ada");
        } else {
            assert_eq!(what, [What::Conflict]);
            assert_eq!(drive(&desk, "Plan.txt").unwrap(), "from Grace");
            assert_eq!(desk.status().conflicts.len(), 1);
        }
    }
}

#[test]
fn what_is_left_is_counted_and_what_went_is_listed() {
    let mut desk = desk();
    desk.cloud.file(MINE, "a.txt", b"12345");
    desk.make_folder("My files");
    desk.save("My files/b.txt", "123");
    desk.clock.fetch_add(10_000, Ordering::SeqCst);
    // Reads the file here and takes the one from Drive.
    let mut most = (0, 0);
    loop {
        let step = desk.engine().step();
        let left = desk.status().left;
        most = (most.0.max(left.up), most.1.max(left.down));
        let engine = desk.engine();
        let mut more = step.again;
        while let Some(job) = engine.next_job() {
            let outcome = engine.carrier().run(job);
            engine.finish(outcome);
            more = true;
        }
        if let Some(wake) = step.wake_ms.filter(|_| !more) {
            desk.clock.fetch_max(wake, Ordering::SeqCst);
        } else if !more {
            break;
        }
    }
    even(&mut desk);
    assert_eq!(most, (3, 5));
    let left = desk.status().left;
    assert_eq!((left.up, left.down), (0, 0));
    let passed = desk.engine().passed().iter();
    let mut passed: Vec<_> = passed
        .map(|file| (file.path.clone(), file.up, file.size))
        .collect();
    passed.sort();
    assert_eq!(
        passed,
        [
            ("My files/a.txt".into(), false, 5),
            ("My files/b.txt".into(), true, 3)
        ]
    );
    assert_eq!(desk.engine().carried(), 2);
    let limits = Limits { up: 1_000, down: 0 };
    desk.engine().limit(limits).unwrap();
    desk.restart();
    assert_eq!(desk.engine().limits(), limits);
}

#[test]
fn a_file_that_is_being_compared_is_no_new_one() {
    let mut desk = desk();
    for name in ["a.txt", "b.txt", "c.txt"] {
        desk.cloud.file(MINE, name, b"the same");
    }
    desk.make_folder("My files");
    for name in ["a.txt", "b.txt", "c.txt"] {
        desk.save(&format!("My files/{name}"), "the same");
    }
    desk.clock.fetch_add(10_000, Ordering::SeqCst);
    // One of them is still on its way while the rest is looked at again and again.
    let mut slow = None;
    for _ in 0..20 {
        desk.engine().step();
        while let Some(job) = desk.engine().next_job() {
            let engine = desk.engine();
            let compares = matches!(job, Job::Take { .. });
            let outcome = engine.carrier().run(job);
            if slow.is_none() && compares {
                slow = Some(outcome);
            } else {
                engine.finish(outcome);
            }
        }
        desk.clock.fetch_add(1000, Ordering::SeqCst);
    }
    desk.engine().finish(slow.expect("something was carried"));
    let state = desk.run().state;
    assert_eq!(state, State::Even);
    assert_eq!(desk.engine().passed().len(), 0);
    assert_eq!(desk.cloud.items().len(), 3);
}

#[test]
fn a_first_sync_says_what_it_will_do() {
    let mut desk = Desk::empty(System::Mac, 1);
    let folder = desk.cloud.folder(MINE, "Team");
    let inner = desk.cloud.folder(&folder, "Only there");
    desk.cloud.file(MINE, "same.txt", b"same");
    desk.cloud.file(MINE, "other.txt", b"one");
    desk.cloud.file(&folder, "there.txt", b"there");
    desk.cloud.file(&inner, "deep.txt", b"deep.");
    desk.cloud
        .add(MINE, "Budget", Sort::Document("sheet".into()));
    for (path, text) in [
        ("My files/Same.txt", "same"),
        ("My files/other.txt", "another"),
        ("My files/new.txt", "new"),
        ("My files/Team/New/deep.txt", "deep here"),
        ("Holidays/photo.jpg", "photo"),
        ("notes.txt", "notes"),
        ("My files/.DS_Store", "nobody's"),
    ] {
        let mut at = String::new();
        for name in path.rsplit_once('/').unwrap_or(("", "")).0.split('/') {
            at = format!("{at}/{name}").trim_matches('/').into();
            let _ = desk.memory.folder(&desk.path(&at));
        }
        desk.save(path, text);
    }
    let files = Shared(desk.memory.clone());
    let much = |files, bytes| Much { files, bytes };
    let told = |places: &[String], without: &[String]| {
        let (cloud, root) = (desk.cloud.as_ref(), Path::new(ROOT));
        first(&files, cloud, root, "My files", places, without).unwrap()
    };
    let said = |places: &[String]| told(places, &[]);
    let expected = First {
        alike: much(1, 4),
        differ: much(1, 7),
        up: much(2, 12),
        down: much(2, 10),
        outside: much(2, 10),
    };
    assert_eq!(said(&[MINE.into()]), expected);
    assert_eq!(said(&[]).outside, much(6, 33));
    // Without the team's folder nothing goes into it or comes out of it.
    let without = First {
        up: much(1, 3),
        down: much(0, 0),
        outside: much(3, 19),
        ..expected
    };
    assert_eq!(told(&[MINE.into()], &[folder]), without);
    assert!(files.look(&desk.path("My files")).is_ok());
    // And that is what happens.
    desk.engine().keep(MINE).unwrap();
    let state = desk.run().state;
    assert_eq!(state, State::Even);
    let passed = desk.engine().passed().iter();
    let (up, down): (Vec<_>, Vec<_>) = passed.partition(|file| file.up);
    // The two that differ stand side by side afterwards: one came and one went more than was said.
    assert_eq!((up.len(), down.len()), (2 + 1, 2 + 1));
}

/// A disk that cannot exchange two files takes the one away before the other has its place.
#[test]
fn a_break_while_a_conflict_is_settled_removes_nothing() {
    for step in 0..12 {
        let mut desk = with(&[("Plan.txt", "plan")]);
        desk.memory.options.lock().unwrap().exchanges = false;
        let id = desk.there("Plan.txt").unwrap();
        let copy = conflict(&mut desk);
        desk.save("My files/Plan.txt", "from Ada, later");
        desk.fuse.set(step);
        let _ = desk.engine().resolve(&copy, Keep::Mine);
        desk.restart();
        even(&mut desk);
        assert!(!desk.cloud.is_gone(&id), "step {step}: Drive's went");
        let plan = desk.text("My files/Plan.txt").unwrap();
        let is_done = plan == "from Ada";
        assert!(is_done || plan == "from Ada, later", "step {step}: {plan}");
        assert_eq!(desk.text(&copy).is_none(), is_done, "step {step}");
        let put_by = old(&desk).contains(&"Plan.txt=from Ada, later".into());
        assert_eq!(put_by, is_done, "step {step}");
    }
    // The version that should take its place is gone, so it stays.
    let mut desk = with(&[("Plan.txt", "plan")]);
    let copy = conflict(&mut desk);
    desk.delete(&copy);
    let answer = desk.engine().resolve(&copy, Keep::Mine).unwrap();
    assert!(answer.is_some());
    even(&mut desk);
    assert_eq!(desk.text("My files/Plan.txt").unwrap(), "from Grace");
}
