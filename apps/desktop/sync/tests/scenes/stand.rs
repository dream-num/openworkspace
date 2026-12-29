//! Files whose bytes are only in Drive until somebody opens them. Every scene is played twice: where a small file says
//! it by its name, and where the system has files of its own for it.

use super::*;
use ows_sync::{
    files::Pin,
    first::Much,
    known::{Choice, TOP},
    stand::Amount,
    testing::desk::ROOT,
};
use std::{path::Path, sync::atomic::Ordering::SeqCst};

fn both(scene: impl Fn(&mut Desk, &dyn Fn(&str) -> String)) {
    for system in [System::Mac, System::Windows] {
        let in_place = system == System::Windows;
        let mut desk = Desk::new(system, 1);
        desk.memory.options.lock().unwrap().placeholders = in_place;
        let name = |path: &str| {
            if in_place {
                format!("{path}~")
            } else {
                format!("{path}.indrive~")
            }
        };
        scene(&mut desk, &name);
        // Whatever happened, what stands for a file is not in Drive.
        for item in desk.cloud.items().values() {
            assert!(!item.name.contains("indrive"), "{item:?}");
        }
    }
}
/// The path here of what stands for a file.
fn at(desk: &Desk, path: &str) -> String {
    let in_place = desk.memory.options.lock().unwrap().placeholders;
    if in_place {
        path.into()
    } else {
        format!("{path}.indrive")
    }
}
/// Somebody opens a file whose bytes are only in Drive.
fn open(desk: &mut Desk, path: &str) {
    if desk.memory.options.lock().unwrap().placeholders {
        assert!(desk.open(path));
    } else {
        let id = desk.there(path.trim_start_matches("My files/")).unwrap();
        desk.engine().open_up(&id);
    }
}
fn given(desk: &Desk) -> u64 {
    desk.cloud.given.load(SeqCst)
}

#[test]
fn what_is_fetched_when_opened_takes_no_room() {
    both(|desk, name| {
        let films = desk.cloud.folder(MINE, "Films");
        let one = desk.cloud.file(&films, "one.mov", b"one, long");
        desk.cloud.file(&films, "empty.mov", b"");
        desk.cloud.file(MINE, "Plan.txt", b"plan");
        desk.cloud
            .add(&films, "Notes", Sort::Document("doc".into()));
        desk.engine().choose(&films, Choice::Fetched).unwrap();
        even(desk);
        let before = given(desk);
        assert_eq!(before, 4);
        let here = |desk: &Desk| {
            let here = desk.here().into_iter();
            here.filter(|line| !line.contains("Notes"))
                .collect::<Vec<_>>()
        };
        let mut expected = vec![
            "My files/".to_owned(),
            "My files/Films/".into(),
            "My files/Films/empty.mov=".into(),
            name("My files/Films/one.mov"),
            "My files/Plan.txt=plan".into(),
        ];
        assert_eq!(here(desk), expected);
        let amount = desk.engine().amount(MINE);
        let much = |files, bytes| Much { files, bytes };
        assert_eq!(
            amount,
            Amount {
                here: much(2, 4),
                away: much(1, 9),
                coming: Much::default(),
            }
        );

        // Another version is no reason to fetch it, and a start is none either.
        desk.cloud.save(&one, b"one, longer");
        even(desk);
        desk.restart();
        even(desk);
        assert_eq!((here(desk), given(desk)), (expected.clone(), before));

        // Somebody opens it. From then on it is here, and new versions come.
        open(desk, "My files/Films/one.mov");
        even(desk);
        expected[3] = "My files/Films/one.mov=one, longer".into();
        assert_eq!(here(desk), expected);
        assert_eq!(desk.engine().amount(MINE).away, Much::default());
        desk.cloud.save(&one, b"one, again");
        even(desk);
        assert_eq!(desk.text("My files/Films/one.mov").unwrap(), "one, again");
        desk.save("My files/Films/one.mov", "mine");
        even(desk);
        assert_eq!(drive(desk, "Films/one.mov").unwrap(), "mine");
        assert_eq!(desk.memory.all(Path::new("/trash")), []);
    });
}

#[test]
fn what_stands_for_a_file_follows_it() {
    both(|desk, name| {
        let films = desk.cloud.folder(MINE, "Films");
        let cuts = desk.cloud.folder(MINE, "Cuts");
        let ids: Vec<_> = ["a", "b", "c", "d", "e"]
            .map(|name| desk.cloud.file(&films, &format!("{name}.mov"), b"film"))
            .into();
        desk.engine().choose(MINE, Choice::Fetched).unwrap();
        even(desk);
        // In Drive: another name, another folder, and gone.
        desk.cloud
            .change(&ids[0], |item| item.name = "first.mov".into());
        desk.cloud
            .change(&ids[1], |item| item.parent = cuts.clone());
        desk.cloud.change(&ids[2], |item| item.trashed = true);
        even(desk);
        // And here.
        let (d, e) = (
            at(desk, "My files/Films/d.mov"),
            at(desk, "My files/Films/e.mov"),
        );
        desk.rename(&d, &at(desk, "My files/Films/last.mov"));
        desk.rename(&e, &at(desk, "My files/Cuts/e.mov"));
        even(desk);
        assert_eq!(
            desk.here(),
            [
                "My files/".to_owned(),
                "My files/Cuts/".into(),
                name("My files/Cuts/b.mov"),
                name("My files/Cuts/e.mov"),
                "My files/Films/".into(),
                name("My files/Films/first.mov"),
                name("My files/Films/last.mov"),
            ]
        );
        assert!(desk.there("Films/last.mov").is_some() && desk.there("Cuts/e.mov").is_some());
        assert_eq!(desk.memory.all(Path::new("/trash")), []);

        // Whoever removes it here means the file.
        desk.delete(&at(desk, "My files/Films/last.mov"));
        even(desk);
        assert!(desk.cloud.items()[&ids[3]].trashed);
        // A folder goes whole, with what only stands for something in it.
        desk.cloud.change(&cuts, |item| item.trashed = true);
        even(desk);
        assert_eq!(
            desk.here(),
            [
                "My files/".to_owned(),
                "My files/Films/".into(),
                name("My files/Films/first.mov")
            ]
        );
        // From here as well.
        desk.delete("My files/Films");
        even(desk);
        assert!(desk.cloud.items()[&films].trashed);
        assert_eq!(given(desk), 0);
    });
}

#[test]
fn space_is_freed_only_where_drive_has_the_file() {
    both(|desk, name| {
        let plan = desk.cloud.file(MINE, "Plan.txt", b"plan");
        let large = desk.cloud.file(MINE, "Large.bin", b"a large file");
        even(desk);
        desk.engine().free_up(&large).unwrap();
        even(desk);
        assert_eq!(
            desk.here(),
            [
                "My files/".to_owned(),
                name("My files/Large.bin"),
                "My files/Plan.txt=plan".into()
            ]
        );
        assert_eq!(drive(desk, "Large.bin").unwrap(), "a large file");

        // What was written a moment ago goes to Drive first.
        desk.save("My files/Plan.txt", "a better plan");
        desk.engine().free_up(MINE).unwrap();
        even(desk);
        assert_eq!(drive(desk, "Plan.txt").unwrap(), "a better plan");
        assert_eq!(
            desk.here()[1..],
            [name("My files/Large.bin"), name("My files/Plan.txt")]
        );

        // What somebody has open waits.
        open(desk, "My files/Plan.txt");
        even(desk);
        assert_eq!(desk.text("My files/Plan.txt").unwrap(), "a better plan");
        desk.save("My files/~$Plan.txt", "Ada");
        desk.memory.open(&desk.path("My files/Plan.txt")).unwrap();
        desk.engine().free_up(&plan).unwrap();
        even_but_for(desk, &[("My files/Plan.txt", Why::InUse)]);
        assert_eq!(desk.text("My files/Plan.txt").unwrap(), "a better plan");
        desk.memory.close().unwrap();
        desk.delete("My files/~$Plan.txt");
        even(desk);
        assert_eq!(desk.here()[2], name("My files/Plan.txt"));

        // What came in Drive since is what stands here.
        desk.engine().choose(MINE, Choice::Kept).unwrap();
        even(desk);
        assert_eq!(desk.text("My files/Large.bin").unwrap(), "a large file");
        desk.cloud.save(&large, b"another one");
        desk.engine().free_up(&large).unwrap();
        even(desk);
        assert_eq!(desk.here()[1], name("My files/Large.bin"));
        open(desk, "My files/Large.bin");
        even(desk);
        assert_eq!(desk.text("My files/Large.bin").unwrap(), "another one");
        assert_eq!(desk.memory.all(Path::new("/trash")), []);
    });
}

#[test]
fn drive_is_asked_before_the_only_copy_goes() {
    both(|desk, _| {
        let plan = desk.cloud.file(MINE, "Plan.txt", b"plan");
        even(desk);
        // Drive lost what it had, and nobody was told.
        desk.cloud.change(&plan, |item| {
            item.versions.last_mut().unwrap().bytes = std::sync::Arc::new(b"nalp".to_vec());
        });
        desk.cloud.news();
        desk.engine().free_up(&plan).unwrap();
        desk.run();
        // Both versions are here.
        let here = desk.here();
        let texts: Vec<&str> = here[1..]
            .iter()
            .map(|line| line.split_once('=').unwrap().1)
            .collect();
        assert!(
            texts.contains(&"plan") && texts.contains(&"nalp"),
            "{here:?}"
        );
    });
}

#[test]
fn what_is_left_out_is_not_told_about() {
    both(|desk, _| {
        let films = desk.cloud.folder(MINE, "Films");
        let one = desk.cloud.file(&films, "one.mov", b"one");
        even(desk);
        let about = desk.engine().about(std::slice::from_ref(&one));
        assert_eq!(about[0].amount.here.files, 1);
        desk.engine().leave_out(&films).unwrap();
        assert_eq!(desk.engine().about(&[one, films]), []);
    });
}

#[test]
fn the_nearest_choice_counts() {
    both(|desk, name| {
        let films = desk.cloud.folder(MINE, "Films");
        let cuts = desk.cloud.folder(&films, "Cuts");
        let one = desk.cloud.file(&cuts, "one.mov", b"one");
        desk.cloud.file(&cuts, "two.mov", b"two");
        desk.cloud.file(&films, "three.mov", b"three");
        desk.engine().choose(MINE, Choice::Fetched).unwrap();
        desk.engine().choose(&cuts, Choice::Kept).unwrap();
        desk.engine().choose(&one, Choice::Fetched).unwrap();
        even(desk);
        let files = |desk: &Desk| {
            let here = desk.here().into_iter();
            here.filter(|line| !line.ends_with('/')).collect::<Vec<_>>()
        };
        assert_eq!(
            files(desk),
            [
                name("My files/Films/Cuts/one.mov"),
                "My files/Films/Cuts/two.mov=two".into(),
                name("My files/Films/three.mov"),
            ]
        );
        assert_eq!(desk.engine().choices().count(), 2);
        let inside = desk.engine().inside(&cuts);
        assert_eq!(inside.len(), 2);
        assert!(inside[0].is_own && inside[0].choice == Choice::Fetched);
        assert!(!inside[1].is_own && inside[1].choice == Choice::Kept);
        let top = desk.engine().inside(MINE);
        assert_eq!((top[0].amount.here.files, top[0].amount.away.files), (1, 2));
        assert_eq!(desk.engine().inside(TOP).len(), 0);
        // The same from a list that is no folder, without what is not kept here.
        let mut about = desk
            .engine()
            .about(&[one.clone(), films.clone(), "elsewhere".into()]);
        about.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(about, [top[0].clone(), inside[0].clone()]);

        // One answer for the whole of it replaces those inside.
        desk.engine().choose(&films, Choice::Kept).unwrap();
        even(desk);
        assert_eq!(desk.engine().choices().count(), 1);
        assert!(files(desk).iter().all(|line| line.contains('=')));
        // The same as the folder over it is no answer of its own.
        desk.engine().choose(&films, Choice::Fetched).unwrap();
        assert_eq!(desk.engine().choices().count(), 0);
        even(desk);
        // What is here stays until its space is wanted.
        assert!(files(desk).iter().all(|line| line.contains('=')));
        desk.engine().free_up(&films).unwrap();
        even(desk);
        assert!(files(desk).iter().all(|line| line.ends_with('~')));
        // Whoever leaves it and takes it again begins anew.
        desk.engine().leave(MINE).unwrap();
        even(desk);
        assert_eq!(desk.here(), [""; 0]);
        desk.engine().keep(MINE).unwrap();
        even(desk);
        assert!(files(desk).iter().all(|line| line.contains('=')));
    });
}

#[test]
fn a_copy_of_what_stands_for_a_file_is_none() {
    let mut desk = desk();
    let plan = desk.cloud.file(MINE, "Plan.txt", b"plan");
    desk.engine().choose(MINE, Choice::Fetched).unwrap();
    even(&mut desk);
    let text = desk.text("My files/Plan.txt.indrive").unwrap();
    desk.save("My files/Plan 2.txt.indrive", &text);
    even_but_for(
        &mut desk,
        &[("My files/Plan 2.txt.indrive", Why::CopyOfStandIn)],
    );
    // The one that is left takes its place, wherever it is.
    desk.make_folder("My files/Old");
    desk.rename(
        "My files/Plan 2.txt.indrive",
        "My files/Old/Plan.txt.indrive",
    );
    desk.delete("My files/Plan.txt.indrive");
    even(&mut desk);
    assert_eq!(desk.there("Old/Plan.txt"), Some(plan.clone()));

    // Whoever writes into it has written something of their own, and Drive's file is as it was.
    desk.save("My files/Old/Plan.txt.indrive", "my own words");
    desk.run();
    assert_eq!(drive(&desk, "Old/Plan.txt").unwrap(), "plan");
    let here = desk.here();
    assert!(
        here.contains(&"My files/Old/Plan.txt.indrive~".into()),
        "{here:?}"
    );
    assert!(
        here.iter().any(|line| line.ends_with("=my own words")),
        "{here:?}"
    );
    // Without its ending nothing would open it. It has it again, and Drive's file has the new name.
    let text = desk.text("My files/Old/Plan.txt.indrive").unwrap();
    assert!(text.contains("indrive") || text.contains(&plan));
    desk.rename("My files/Old/Plan.txt.indrive", "My files/Old/Draft.txt");
    desk.run();
    assert_eq!(drive(&desk, "Old/Draft.txt").unwrap(), "plan");
    assert!(
        desk.here()
            .contains(&"My files/Old/Draft.txt.indrive~".into()),
        "{:?}",
        desk.here()
    );
}

/// A link that is dragged to the desktop is no wish to remove the file for everybody. Only the bin says that.
#[test]
fn what_is_taken_out_of_the_folder_stays_in_drive() {
    for restarts in [false, true] {
        let mut desk = desk();
        let films = desk.cloud.folder(MINE, "Films");
        for name in ["one.mov", "two.mov", "three.mov", "four.mov"] {
            desk.cloud.file(&films, name, name.as_bytes());
        }
        let sheet = Sort::Document("sheet".into());
        let budget = desk.cloud.add(MINE, "Budget", sheet);
        desk.engine().choose(MINE, Choice::Fetched).unwrap();
        even(&mut desk);
        let all = desk.here();

        // Into the bin: it goes to Drive's too, and nothing is said.
        desk.delete("My files/Films/four.mov.indrive");
        let status = desk.run();
        assert!(desk.there("Films/four.mov").is_none() && status.taken_out.is_empty());

        // To the desktop, with the folder it is in, or removed by a program.
        desk.take_out("My files/Budget.owlink", "Budget.owlink");
        desk.take_out("My files/Films", "Films");
        let status = desk.run();
        let mut names: Vec<_> = status.taken_out.iter().map(|one| &one.path).collect();
        names.sort_unstable();
        let expected = [
            "My files/Budget.owlink",
            "My files/Films/one.mov.indrive",
            "My files/Films/three.mov.indrive",
            "My files/Films/two.mov.indrive",
        ];
        assert_eq!(names, expected);
        assert_eq!((status.state, status.troubles), (State::Even, vec![]));
        assert!(expected.iter().all(|path| desk.text(path).is_some()));
        assert_eq!(desk.here().len(), all.len() - 1);
        assert!(
            desk.cloud
                .items()
                .values()
                .filter(|item| item.trashed)
                .count()
                == 1
        );
        if restarts {
            desk.restart();
            assert_eq!(desk.run().taken_out.len(), 4);
        }

        // Whoever opens one wants it here.
        let one = desk.there("Films/one.mov").unwrap();
        desk.engine().open_up(&one);
        assert_eq!(desk.run().taken_out.len(), 3);
        // The person says that they go too, also while Drive cannot be reached.
        desk.cloud.options.lock().unwrap().offline = true;
        desk.engine().answer_taken_out(true).unwrap();
        assert_eq!(desk.run().state, State::Offline);
        desk.cloud.options.lock().unwrap().offline = false;
        desk.engine().try_again();
        let status = desk.run();
        assert!(
            status.taken_out.is_empty() && status.troubles.is_empty(),
            "{status:?}"
        );
        assert_eq!(
            desk.here(),
            [
                "My files/",
                "My files/Films/",
                "My files/Films/one.mov=one.mov"
            ]
        );
        assert!(desk.cloud.is_gone(&budget) && !desk.cloud.is_gone(&one));

        // Or that they stay.
        desk.engine().choose(&one, Choice::Fetched).unwrap();
        desk.engine().free_up(&one).unwrap();
        desk.run();
        desk.remove("My files/Films/one.mov.indrive");
        assert_eq!(desk.run().taken_out.len(), 1);
        desk.engine().answer_taken_out(false).unwrap();
        let status = desk.run();
        assert!(status.taken_out.is_empty() && !desk.cloud.is_gone(&one));
        even(&mut desk);
    }
}

/// Under the name of a file, what only stands for one would be its content in Drive, for everybody.
#[test]
fn a_copy_of_it_under_another_name_never_becomes_a_file() {
    let mut desk = desk();
    let plan = desk.cloud.file(MINE, "Plan.pdf", b"plan");
    desk.cloud.file(MINE, "Kept.pdf", b"kept");
    desk.cloud
        .add(MINE, "Budget", Sort::Document("sheet".into()));
    desk.engine().choose(&plan, Choice::Fetched).unwrap();
    even(&mut desk);
    let of_file = desk.text("My files/Plan.pdf.indrive").unwrap();
    let of_document = desk.text("My files/Budget.owlink").unwrap();
    desk.save("My files/New.pdf", &of_file);
    desk.save("My files/Kept.pdf", &of_file);
    desk.save("My files/Budget.xlsx", &of_document);
    let why = [
        ("My files/Budget.xlsx", Why::CopyOfLink),
        ("My files/Kept.pdf", Why::CopyOfStandIn),
        ("My files/New.pdf", Why::CopyOfStandIn),
    ];
    for _ in 0..2 {
        let status = desk.run();
        let mut said: Vec<_> = status
            .troubles
            .iter()
            .map(|one| (one.path.as_str(), one.why.clone()))
            .collect();
        said.sort_by_key(|one| one.0);
        assert_eq!(said, why);
        assert_eq!(drive(&desk, "Kept.pdf").unwrap(), "kept");
        assert!(desk.there("New.pdf").is_none() && desk.there("Budget.xlsx").is_none());
        desk.restart();
    }
    // Text of one's own that is as short goes on its way.
    desk.save("My files/New.pdf", "{\"openWorkspace\": 2}");
    desk.save("My files/Kept.pdf", "kept, and more");
    desk.delete("My files/Budget.xlsx");
    even(&mut desk);
    assert_eq!(drive(&desk, "Kept.pdf").unwrap(), "kept, and more");
}

#[test]
fn what_nobody_may_change_or_have_here() {
    both(|desk, name| {
        let plan = desk.cloud.file(MINE, "Plan.txt", b"plan");
        desk.cloud.change(&plan, |item| item.rights.edit = false);
        desk.engine().choose(MINE, Choice::Fetched).unwrap();
        even(desk);
        assert_eq!(desk.here()[1], name("My files/Plan.txt"));
        open(desk, "My files/Plan.txt");
        even(desk);
        assert!(
            desk.memory
                .save(&desk.path("My files/Plan.txt"), b"x")
                .is_err()
        );
        desk.engine().free_up(&plan).unwrap();
        even(desk);
        assert_eq!(desk.here()[1], name("My files/Plan.txt"));
        desk.cloud.change(&plan, |item| item.rights.edit = true);
        even(desk);
        // Protected: it opens only in a browser that was approved for it.
        desk.cloud
            .change(&plan, |item| item.kept_there = Some(Kept::Protected));
        even_but_for(desk, &[("My files/Plan.txt", Why::Protected)]);
        assert_eq!(desk.here(), ["My files/"]);
        assert_eq!(desk.memory.all(Path::new("/trash")), []);
    });
}

#[test]
fn what_stands_here_is_known_again_without_the_store() {
    both(|desk, name| {
        let names = ["a", "b", "c"].map(|name| format!("{name}.txt"));
        for name in &names {
            desk.cloud.file(MINE, name, b"text");
        }
        desk.engine().choose(MINE, Choice::Fetched).unwrap();
        even(desk);
        // Somebody removed all of it, and wants it back: the answer forgets what both agreed on.
        let here = desk.here();
        desk.memory.delete(&desk.path("My files")).unwrap();
        desk.hear(&["My files"]);
        let status = desk.run();
        assert!(matches!(status.state, State::Asking(_)), "{status:?}");
        desk.engine().answer(Answer::Back).unwrap();
        even(desk);
        assert_eq!((desk.here(), given(desk)), (here.clone(), 0));

        // What is in one place on both sides is one file, also where nobody remembers it.
        desk.forget();
        even(desk);
        assert_eq!((desk.here(), given(desk)), (here, 0));
        let _ = name;
    });
}

#[test]
fn an_ordinary_folder_has_none_of_it() {
    both(|desk, _| {
        desk.cloud.file(MINE, "a.txt", b"a");
        let b = desk.cloud.file(MINE, "b.txt", b"b");
        even(desk);
        desk.engine().free_up(&b).unwrap();
        even(desk);
        let memory = desk.memory.clone();
        desk.stop();
        let files = memory.all(Path::new(ROOT));
        let mut left: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
        // The system takes away its own when it forgets the folder.
        left.retain(|path| memory.away(&Path::new(ROOT).join(path)).is_none());
        assert_eq!(left, ["My files", "My files/a.txt"]);
    });
}

#[test]
fn the_systems_own_menu_says_the_same() {
    let mut desk = Desk::new(System::Windows, 1);
    desk.memory.options.lock().unwrap().placeholders = true;
    let films = desk.cloud.folder(MINE, "Films");
    let one = desk.cloud.file(&films, "one.mov", b"one");
    desk.cloud.file(&films, "two.mov", b"two");
    even(&mut desk);
    let pin = |desk: &mut Desk, path: &str, pin: Pin| {
        desk.memory.pin(&desk.path(path), pin).unwrap();
        desk.hear(&[path]);
        even(desk);
    };
    // "Free up space" on the folder.
    pin(&mut desk, "My files/Films", Pin::Freed);
    assert_eq!(
        desk.here()[2..],
        ["My files/Films/one.mov~", "My files/Films/two.mov~"]
    );
    assert_eq!(desk.engine().choice(&films), Choice::Fetched);
    assert_eq!(desk.engine().choices().count(), 1);
    // "Always keep on this device" on one file in it.
    pin(&mut desk, "My files/Films/one.mov", Pin::Kept);
    assert_eq!(
        desk.here()[2..],
        ["My files/Films/one.mov=one", "My files/Films/two.mov~"]
    );
    assert_eq!(desk.engine().choice(&one), Choice::Kept);
    // Not always any more. What is here stays.
    pin(&mut desk, "My files/Films/one.mov", Pin::None);
    assert_eq!(desk.engine().choice(&one), Choice::Fetched);
    assert_eq!(desk.here()[2], "My files/Films/one.mov=one");
    // And what the person says here is shown there.
    desk.engine().choose(&films, Choice::Kept).unwrap();
    even(&mut desk);
    let kept = desk.memory.seen_at(&desk.path("My files/Films")).unwrap();
    assert_eq!((kept.pin, kept.marked), (Pin::None, true));
    desk.engine().choose(MINE, Choice::Fetched).unwrap();
    desk.engine().choose(&films, Choice::Kept).unwrap();
    even(&mut desk);
    let kept = desk.memory.seen_at(&desk.path("My files/Films")).unwrap();
    assert_eq!(kept.pin, Pin::Kept);
}

#[test]
fn a_program_that_opens_an_older_version_gets_none() {
    let mut desk = Desk::new(System::Windows, 1);
    desk.memory.options.lock().unwrap().placeholders = true;
    let plan = desk.cloud.file(MINE, "Plan.txt", b"plan");
    desk.engine().choose(MINE, Choice::Fetched).unwrap();
    even(&mut desk);
    desk.cloud.save(&plan, b"a newer plan");
    desk.cloud.news();
    assert!(!desk.open("My files/Plan.txt"));
    even(&mut desk);
    assert!(desk.open("My files/Plan.txt"));
    // Somebody saves it before it is looked at again.
    desk.save("My files/Plan.txt", "mine, after all");
    even(&mut desk);
    assert_eq!(drive(&desk, "Plan.txt").unwrap(), "mine, after all");
    assert_eq!(desk.here()[1], "My files/Plan.txt=mine, after all");
}

/// What is not here yet is told of by folder from the first look on, before there is a place for it.
#[test]
fn what_comes_is_told_of_where_it_comes() {
    both(|desk, _| {
        let films = desk.cloud.folder(MINE, "Films");
        let old = desk.cloud.folder(&films, "Old");
        desk.cloud.file(&films, "one.mov", b"one, long");
        let two = desk.cloud.file(&old, "two.mov", b"two");
        desk.cloud.add(&old, "Notes", Sort::Document("doc".into()));
        desk.cloud.file(MINE, "Plan.txt", b"plan");
        // One that never comes is a trouble, and nobody waits for it.
        desk.cloud.file(&old, "~$Notes.docx", b"Ada");
        let secret = desk.cloud.file(&old, "Secret.txt", b"secret");
        desk.cloud
            .change(&secret, |item| item.kept_there = Some(Kept::Protected));
        desk.engine().choose(&old, Choice::Fetched).unwrap();

        let much = |files, bytes| Much { files, bytes };
        desk.engine().step();
        let engine = desk.engine();
        let coming = |id: &str| engine.amount(id).coming;
        assert_eq!((coming(MINE), coming(&old)), (much(4, 16), much(2, 3)));
        assert_eq!(engine.amount(MINE).here, Much::default());
        assert_eq!(engine.way_to(&two), "My files/Films/Old/two.mov");

        even_but_for(
            desk,
            &[
                ("My files/Films/Old/Secret.txt", Why::Protected),
                ("My files/Films/Old/~$Notes.docx", Why::TemporaryName),
            ],
        );
        let amount = desk.engine().amount(MINE);
        assert_eq!(amount.coming, Much::default());
        assert_eq!((amount.here, amount.away), (much(2, 13), much(1, 3)));
        assert_eq!(desk.engine().amount(&old).away, much(1, 3));

        // A folder that is looked into says it too.
        desk.cloud.file(&films, "three.mov", b"three");
        desk.engine().changed_there(None);
        desk.engine().step();
        let of = |desk: &mut Desk, folder: &str, name: &str| {
            let inside = desk.engine().inside(folder);
            let it = inside.into_iter().find(|one| one.name == name).unwrap();
            (it.amount.coming, it.is_missing, it.document)
        };
        assert_eq!(of(desk, MINE, "Films"), (much(1, 5), false, None));
        assert_eq!(of(desk, &films, "three.mov"), (much(1, 5), true, None));
        assert_eq!(of(desk, &films, "Old"), (Much::default(), false, None));
        assert_eq!(of(desk, &old, "Notes").2.as_deref(), Some("doc"));

        // Troubles say whether anything of it is on this computer.
        let troubles = desk.status().troubles;
        assert!(troubles.iter().all(|trouble| trouble.here.is_none()));
        desk.save("Alone.txt", "in no folder that is kept");
        let troubles = desk.run().troubles;
        let alone = troubles.iter().find(|trouble| trouble.id.is_none());
        assert_eq!(alone.unwrap().here.as_deref(), Some("Alone.txt"));
    });
}
