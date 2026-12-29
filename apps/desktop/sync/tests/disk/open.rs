//! Files whose bytes come when they are opened, as a person has them: in the synced folder, and through what the
//! interface asks for.

use crate::{Place, drive, life::Synced, read, setting};
use ows_sync::{
    disk::Disk,
    files::Files,
    known::Choice,
    link::IN_DRIVE,
    remote::MINE,
    report::State,
    run::Fetched,
    stand::Inside,
    testing::{Fuse, cloud::Cloud},
};
use std::{
    fs,
    path::Path,
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};

/// With files of the system's own that stand for others, where it has them, and with small ones that say so by name.
const WAYS: &[bool] = if cfg!(windows) {
    &[false, true]
} else {
    &[true]
};

/// A folder with these files in Drive, whose bytes come when they are opened.
fn begin(name: &str, by_name: bool, files: &[(&str, &str)]) -> Synced {
    let place = match by_name {
        true => Place::plain(&format!("{name}-by-name")),
        false => Place::new(name),
    };
    let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
    for (name, bytes) in files {
        cloud.file(MINE, name, bytes.as_bytes());
    }
    let root = place.at("Open Workspace");
    let mine = [MINE.to_owned()];
    let setting = setting(&place, &cloud);
    let sync = setting.begin(&root, &mine, &[], Choice::Fetched, false, || {});
    let at = Synced::of(sync.unwrap(), cloud, place);
    at.wait("the files", || {
        at.sync().shown().status.files == files.len()
    });
    at.rests();
    at
}
/// Its bytes are only in Drive, and something stands for it: a small file with a name of its own, or on Windows the
/// file itself.
fn is_away(at: &Synced, name: &str) -> bool {
    let path = at.mine.join(name);
    match Disk::default().look(&path) {
        Ok(seen) => seen.away,
        Err(_) => at.mine.join(format!("{name}.{IN_DRIVE}")).exists(),
    }
}
fn id(at: &Synced, name: &str) -> String {
    let items = at.cloud.items();
    let mut items = items.iter();
    items.find(|(_, item)| item.name == name).unwrap().0.clone()
}
fn soon<T>(answer: Receiver<T>) -> T {
    answer.recv_timeout(Duration::from_secs(40)).unwrap()
}
fn fetch(at: &Synced, id: &str) -> Fetched {
    soon(at.sync().fetch(id))
}

#[test]
fn a_file_comes_when_it_is_asked_for_and_its_space_is_freed() {
    for by_name in WAYS {
        let at = begin(
            "opened",
            *by_name,
            &[("a.txt", "one"), ("b.txt", "two, longer")],
        );
        assert!(is_away(&at, "a.txt") && is_away(&at, "b.txt"));
        let amount = |at: &Synced| at.sync().shown().places[0].amount;
        assert_eq!((amount(&at).here.files, amount(&at).away.bytes), (0, 14));

        let one = id(&at, "a.txt");
        assert_eq!(fetch(&at, &one), Fetched::Here(at.mine.join("a.txt")));
        assert_eq!(read(&at.mine.join("a.txt")), "one");
        assert!(!is_away(&at, "a.txt") && is_away(&at, "b.txt"));
        // Once it is here the answer is the same.
        assert_eq!(fetch(&at, &one), Fetched::Here(at.mine.join("a.txt")));

        // What is written into it goes to Drive as ever, and only then its space is free.
        fs::write(at.mine.join("a.txt"), "one more").unwrap();
        at.wait("the change", || {
            drive(&at.cloud, "a.txt").as_deref() == Some("one more")
        });
        at.rests();
        at.sync().free_up(&one);
        at.wait("the space", || {
            is_away(&at, "a.txt") && amount(&at).away.bytes == 19
        });
        assert_eq!(drive(&at.cloud, "a.txt").as_deref(), Some("one more"));
        assert_eq!(at.cloud.items().len(), 2);
    }
}

#[test]
fn a_choice_holds_for_a_folder_and_for_what_is_in_it() {
    for by_name in WAYS {
        let at = begin("chosen", *by_name, &[("a.txt", "one"), ("b.txt", "two")]);
        let films = at.cloud.folder(MINE, "Films");
        at.cloud.file(&films, "one.mov", b"a film");
        at.sync().changed_there(None);
        at.wait("the film", || is_away(&at, "Films/one.mov"));
        let one = id(&at, "a.txt");
        at.sync().choose(&one, Choice::Kept);
        at.wait("the file", || read(&at.mine.join("a.txt")) == "one");
        at.rests();
        let shown = at.sync().shown();
        assert_eq!(shown.places[0].choice, Choice::Fetched);
        let chosen: Vec<_> = shown
            .chosen
            .iter()
            .map(|one| (&one.id, one.choice))
            .collect();
        assert_eq!(chosen, [(&one, Choice::Kept)]);

        let said = |one: &Inside| {
            (
                one.name.clone(),
                one.choice,
                one.is_own,
                one.amount.away.files,
            )
        };
        let all: Vec<_> = soon(at.sync().inside(MINE)).iter().map(said).collect();
        let line = |name: &str, choice, is_own, away| (name.to_owned(), choice, is_own, away);
        let expected = [
            line("Films", Choice::Fetched, false, 1),
            line("a.txt", Choice::Kept, true, 0),
            line("b.txt", Choice::Fetched, false, 1),
        ];
        assert_eq!(all, expected);
        assert_eq!(soon(at.sync().inside(&films))[0].name, "one.mov");

        // A word for the whole folder counts for everything in it.
        at.sync().choose(MINE, Choice::Kept);
        at.wait("everything", || {
            !is_away(&at, "b.txt") && read(&at.mine.join("Films/one.mov")) == "a film"
        });
        at.rests();
        assert!(at.sync().shown().chosen.is_empty());
    }
}

#[test]
fn who_asks_for_a_file_hears_why_it_does_not_come() {
    for by_name in WAYS {
        let at = begin("asked", *by_name, &[("a.txt", "one")]);
        let one = id(&at, "a.txt");
        assert_eq!(fetch(&at, "nothing"), Fetched::Unknown);
        at.sync().pause(true);
        at.wait("the pause", || {
            at.sync().shown().status.state == State::Paused
        });
        assert_eq!(fetch(&at, &one), Fetched::While(State::Paused));
        assert!(is_away(&at, "a.txt"));
    }
}

#[test]
fn a_folder_that_is_given_up_keeps_what_is_here_and_nothing_else() {
    for by_name in WAYS {
        let mut at = begin("given-up", *by_name, &[("a.txt", "one"), ("b.txt", "two")]);
        let here = Fetched::Here(at.mine.join("a.txt"));
        assert_eq!(fetch(&at, &id(&at, "a.txt")), here);
        at.rests();
        at.stop();
        let left = fs::read_dir(&at.mine).unwrap().flatten();
        let left: Vec<_> = left.map(|entry| entry.file_name()).collect();
        assert_eq!(left, ["a.txt"]);
        assert_eq!(read(Path::new(&at.mine.join("a.txt"))), "one");
        assert_eq!(drive(&at.cloud, "b.txt").as_deref(), Some("two"));
    }
}
