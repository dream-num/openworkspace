//! A program writes into a file whose bytes were only in Drive, or still has a file open that is to give way. What it
//! writes is nowhere else, so none of it goes: not with a mark, not with another version, not with the space.

use super::*;
use ows_sync::{files::Pin, known::Choice, testing::desk::ROOT};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};

/// A computer with files of its own that stand for others, and one such file.
fn film() -> (Desk, String) {
    let mut desk = Desk::new(System::Windows, 1);
    desk.memory.options.lock().unwrap().placeholders = true;
    let film = desk.cloud.file(MINE, "film.mov", b"0123456789");
    desk.engine().choose(MINE, Choice::Fetched).unwrap();
    even(&mut desk);
    assert_eq!(desk.here()[1..], ["My files/film.mov~"]);
    (desk, film)
}
const FILM: &str = "My files/film.mov";

fn write(desk: &mut Desk, at: usize, text: &str) {
    let path = desk.path(FILM);
    desk.memory.write_into(&path, at, text.as_bytes()).unwrap();
    desk.hear(&[FILM]);
}
/// Everything that is anywhere on this computer.
fn anywhere(desk: &Desk) -> String {
    let all = desk.memory.all(Path::new("/")).into_iter();
    let all = all.filter_map(|(_, bytes)| Some(String::from_utf8_lossy(&bytes?).into_owned()));
    all.collect::<Vec<_>>().join("\n")
}

#[test]
fn what_is_written_into_one_that_was_not_here_goes_to_drive() {
    let (mut desk, film) = film();
    write(&mut desk, 3, "abc");
    even(&mut desk);
    assert_eq!(desk.text(FILM).unwrap(), "012abc6789");
    assert_eq!(desk.cloud.bytes(&film).unwrap(), b"012abc6789");
    assert_eq!(desk.here().len(), 2);

    // At the end, and behind it.
    desk.engine().free_up(&film).unwrap();
    even(&mut desk);
    assert_eq!(desk.here()[1..], ["My files/film.mov~"]);
    write(&mut desk, 8, "end");
    write(&mut desk, 12, "more");
    even(&mut desk);
    assert_eq!(desk.cloud.bytes(&film).unwrap(), b"012abc67end\0more");

    // Without a way to Drive the program hears that it cannot write.
    desk.engine().free_up(&film).unwrap();
    even(&mut desk);
    desk.cloud.options.lock().unwrap().offline = true;
    let path = desk.path(FILM);
    assert!(desk.memory.write_into(&path, 0, b"new").is_err());
    desk.cloud.options.lock().unwrap().offline = false;
    even(&mut desk);
    assert_eq!(desk.here()[1..], ["My files/film.mov~"]);
}

#[test]
fn another_version_takes_nothing_of_it() {
    for in_drive in ["another one", "0123456789"] {
        let (mut desk, film) = film();
        write(&mut desk, 3, "abc");
        desk.cloud.save(&film, in_drive.as_bytes());
        desk.hear(&[]);
        even(&mut desk);
        assert_eq!(desk.cloud.bytes(&film).unwrap(), in_drive.as_bytes());
        let copies = desk.here().into_iter();
        let copies: Vec<_> = copies
            .filter(|line| line.contains("conflicted copy"))
            .collect();
        assert!(
            copies.len() == 1 && copies[0].ends_with("=012abc6789"),
            "{copies:?}"
        );
    }
}

/// At every step of the engine, a program writes into the file that is about to give way.
#[test]
fn whoever_writes_at_the_last_moment_loses_nothing() {
    type Scene = fn(&mut Desk, &str);
    let scenes: [(&str, Scene); 5] = [
        ("another version comes", |desk, film| {
            desk.cloud.save(film, b"another one")
        }),
        ("it is to be kept here", |desk, film| {
            desk.engine().choose(film, Choice::Kept).unwrap();
        }),
        ("both", |desk, film| {
            desk.cloud.save(film, b"another one");
            desk.engine().choose(film, Choice::Kept).unwrap();
        }),
        ("it goes in Drive", |desk, film| {
            desk.cloud.change(film, |item| item.trashed = true);
        }),
        ("it gets a mark", |desk, _| {
            desk.memory.pin(&desk.path(FILM), Pin::Freed).unwrap();
        }),
    ];
    for (what, scene) in scenes {
        for step in 0..200 {
            let (mut desk, film) = film();
            scene(&mut desk, &film);
            desk.hear(&[FILM]);
            let (memory, path) = (desk.memory.clone(), desk.path(FILM));
            // What the program waited for was on its way before Drive had another version.
            let first = memory.away(&path).unwrap();
            let gives = move |id: &str, revision| {
                (*first.0 == *id && first.1 == revision).then(|| b"0123456789".to_vec())
            };
            *memory.drive.lock().unwrap() = Some(Box::new(gives));
            let written = Arc::new(AtomicBool::new(false));
            let (writes, mut steps) = (written.clone(), 0);
            *desk.fuse.meanwhile.lock().unwrap() = Some(Box::new(move |_| {
                steps += 1;
                let is_away = || memory.away(&path).is_some();
                if steps > step && !writes.load(SeqCst) && is_away() {
                    writes.store(memory.write_into(&path, 3, b"abc").is_ok(), SeqCst);
                }
            }));
            desk.run();
            *desk.fuse.meanwhile.lock().unwrap() = None;
            desk.engine().look_at_everything();
            desk.run();
            if !written.load(SeqCst) {
                assert!(step > 0, "{what}: nobody wrote");
                eprintln!("{what}: {step} steps");
                break;
            }
            let there: Vec<_> = desk.cloud.items().into_values().collect();
            let there = there.iter().filter_map(|item| item.versions.last());
            let there: String = there
                .map(|one| String::from_utf8_lossy(&one.bytes))
                .collect();
            let kept = there + &anywhere(&desk);
            assert!(
                kept.contains("abc"),
                "{what}, step {step}: {:?} {:?}",
                desk.here(),
                desk.status()
            );
        }
    }
}

/// The time of a file says nothing about who wrote into it.
#[test]
fn a_time_that_was_set_back_hides_nothing() {
    for is_known in [false, true] {
        let (mut desk, film) = film();
        if is_known {
            // From the second version on Drive knows a hash.
            desk.cloud.save(&film, b"9876543210");
            desk.hear(&[]);
            even(&mut desk);
        }
        let before = desk.memory.seen_at(&desk.path(FILM)).unwrap();
        assert!(desk.open(FILM));
        let path = desk.path(FILM);
        desk.memory.save(&path, b"01234abcde").unwrap();
        desk.memory.set_time(&path, before.modified).unwrap();
        desk.hear(&[FILM]);
        even(&mut desk);
        assert_eq!(desk.cloud.bytes(&film).unwrap(), b"01234abcde");
    }
}

/// Neither macOS nor Linux keeps a file that a program has open from anybody.
#[test]
fn what_a_program_has_open_keeps_its_space() {
    for step in 0..200 {
        let mut desk = Desk::new(System::Mac, 1);
        let film = desk.cloud.file(MINE, "film.mov", b"0123456789");
        even(&mut desk);
        let path = desk.path(FILM);
        // A program opens it at this step, and writes once everything has come to rest.
        let (memory, opened) = (desk.memory.clone(), Arc::new(Mutex::new(None)));
        let (opens, mut steps) = (opened.clone(), 0);
        *desk.fuse.meanwhile.lock().unwrap() = Some(Box::new(move |_| {
            steps += 1;
            if steps > step && opens.lock().unwrap().is_none() {
                *opens.lock().unwrap() = memory.hold(&path).ok();
            }
        }));
        desk.engine().free_up(&film).unwrap();
        desk.run();
        *desk.fuse.meanwhile.lock().unwrap() = None;
        let Some(number) = opened.lock().unwrap().take() else {
            assert!(step > 3 && desk.here()[1].ends_with(".indrive~"));
            return;
        };
        desk.memory
            .write_held(number, b"written later")
            .unwrap_or_else(|error| panic!("step {step}: {error}, {:?}", desk.here()));
        desk.memory.close().unwrap();
        desk.engine().look_at_everything();
        desk.engine().try_again();
        desk.run();
        let kept = String::from_utf8(desk.cloud.bytes(&film).unwrap()).unwrap() + &anywhere(&desk);
        assert!(
            kept.contains("written later"),
            "step {step}: {:?}",
            desk.here()
        );
        let hold = desk.memory.all(Path::new(ROOT)).into_iter();
        let mut hold = hold.filter(|(path, _)| path.ends_with(".old"));
        assert!(hold.next().is_none());
    }
    panic!("it never comes to rest");
}
