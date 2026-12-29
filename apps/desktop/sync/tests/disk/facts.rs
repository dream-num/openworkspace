//! What the engine counts on the system for, one fact at a time. Each says what the disk answered instead.

use crate::{Place, read};
use ows_sync::{disk::Disk, files::Files};
use std::{
    fs,
    io::{self, Write as _},
    path::Path,
};

fn disk(name: &str) -> (Place, Disk) {
    let place = Place::new(name);
    let disk = Disk::with_trash(place.at("trash"));
    (place, disk)
}
#[track_caller]
fn write(disk: &Disk, path: &Path, bytes: &str) {
    let mut file = disk.write(path, false).expect("a new file is made");
    file.write_all(bytes.as_bytes()).expect("it is written");
    file.keep().expect("it is kept");
}

#[test]
fn a_rename_never_replaces() {
    let (place, disk) = disk("never");
    let (a, b) = (place.at("a"), place.at("b"));
    write(&disk, &a, "first");
    write(&disk, &b, "second");
    let answer = disk.place(&a, &b);
    let refused = answer.as_ref().map_err(io::Error::kind);
    assert_eq!(refused, Err(io::ErrorKind::AlreadyExists), "{answer:?}");
    assert_eq!((read(&a), read(&b)), ("first".into(), "second".into()));
    let answer = disk.write(&a, false).map(drop);
    assert!(answer.is_err(), "a new file took the place of another");
}

#[test]
fn a_file_is_known_again_under_another_name() {
    let (place, disk) = disk("again");
    write(&disk, &place.at("a"), "first");
    let before = disk.look(&place.at("a")).unwrap();
    disk.place(&place.at("a"), &place.at("c"))
        .expect("a free name");
    let after = disk.look(&place.at("c")).unwrap();
    assert!(before.identity.is_some(), "{before:?}");
    assert_eq!(
        (after.identity, after.modified, after.size),
        (before.identity, before.modified, before.size)
    );
}

/// Where the system takes both for one name, the new one is another way to write it and no other file.
#[test]
fn a_name_changes_between_upper_and_lower_case() {
    let (place, disk) = disk("case");
    write(&disk, &place.at("team.txt"), "a");
    fs::create_dir(place.at("team")).unwrap();
    for (from, to) in [("team.txt", "TEAM.txt"), ("team", "Team"), ("Team", "team")] {
        let answer = disk.place(&place.at(from), &place.at(to));
        let names: Vec<_> = disk.list(&place.0).unwrap();
        let names: Vec<_> = names.into_iter().map(|(name, _)| name).collect();
        assert!(
            answer.is_ok(),
            "{from} to {to}: {answer:?}, and there is {names:?}"
        );
        assert!(
            names.iter().any(|name| name == to),
            "{from} to {to}: {names:?}"
        );
        assert!(
            names.iter().all(|name| name != from),
            "{from} to {to}: {names:?}"
        );
    }
}

#[test]
fn what_was_replaced_is_kept_beside() {
    let (place, disk) = disk("beside");
    let (new, target, old) = (place.at("new"), place.at("target"), place.at("old"));
    write(&disk, &new, "new");
    write(&disk, &target, "before");
    let answer = disk.replace(&new, &target, &old);
    assert!(answer.is_ok(), "{answer:?}");
    assert_eq!((read(&target), read(&old)), ("new".into(), "before".into()));
    assert!(!new.exists());
}

#[test]
fn a_file_gets_its_time_and_can_be_only_read() {
    let (place, disk) = disk("dressed");
    let path = place.at("a");
    write(&disk, &path, "a");
    let answer = disk.dress(&path, 1_600_000_000_123, true, None);
    assert!(answer.is_ok(), "{answer:?}");
    let seen = disk.look(&path).unwrap();
    assert_eq!(
        (seen.modified, seen.read_only),
        (1_600_000_000_123_000_000, true)
    );
    assert!(fs::write(&path, "x").is_err(), "it could be written to");
    let answer = disk.set_read_only(&path, false);
    assert!(answer.is_ok(), "{answer:?}");
    fs::write(&path, "x").expect("it can be written to again");
}

#[test]
fn a_file_goes_on_at_its_end() {
    let (place, disk) = disk("end");
    write(&disk, &place.at("a"), "x");
    let mut file = disk.write(&place.at("a"), true).expect("it is there");
    file.write_all(b"yz").unwrap();
    drop(file);
    assert_eq!(read(&place.at("a")), "xyz");
}

#[test]
fn what_is_removed_is_in_the_trash() {
    let (place, disk) = disk("removed");
    write(&disk, &place.at("c"), "xyz");
    let answer = disk.trash(&place.at("c"));
    assert!(answer.is_ok(), "{answer:?}");
    assert!(!place.at("c").exists());
    assert_eq!(read(&place.at("trash/1 c")), "xyz");
}

#[test]
fn a_disk_says_how_much_room_it_has_and_keeps_names() {
    let (place, disk) = disk("room");
    let room = disk.room(&place.0);
    assert!(room.is_some_and(|room| room > 0), "{room:?}");
    let answer = disk.keep_names(&place.0);
    assert!(answer.is_ok(), "{answer:?}");
}

/// Wherever it leads: what is behind it is not looked at.
#[cfg(unix)]
#[test]
fn a_link_is_a_link() {
    let (place, disk) = disk("behind");
    std::os::unix::fs::symlink("/etc", place.at("link")).unwrap();
    let seen = disk.look(&place.at("link")).unwrap();
    assert_eq!(seen.kind, ows_sync::files::Kind::Link);
}

#[cfg(unix)]
#[test]
fn only_the_person_reads_what_comes() {
    use std::os::unix::fs::MetadataExt;
    let (place, disk) = disk("own");
    write(&disk, &place.at("a"), "a");
    disk.make_folder(&place.at("folder")).unwrap();
    let mode = |name| fs::metadata(place.at(name)).unwrap().mode() & 0o777;
    assert_eq!((mode("a"), mode("folder")), (0o600, 0o700));
}

/// Where the system lets every file go, none is in the way.
#[test]
fn no_file_is_held_that_nobody_has_open() {
    let (place, disk) = disk("free");
    write(&disk, &place.at("a"), "a");
    assert_eq!(disk.held(&place.at("a")), None);
    assert_eq!(disk.held(&place.0), None);
}

/// Whether what is gone is in the system's bin, which decides whether Drive's file follows it. The file that goes
/// there is taken out again, and nothing else in the bin is touched.
#[test]
#[ignore = "puts a file into the bin of whoever runs it, and takes it out again"]
fn the_systems_bin_is_told_from_every_other_place() {
    let place = Place::new("bins");
    let disk = Disk::default();
    let name = |what: &str| format!("open-workspace-{what}-{}.txt", std::process::id());
    let [binned, moved, removed, stays] = ["binned", "moved", "removed", "stays"].map(|what| {
        let path = place.at(&name(what));
        write(&disk, &path, what);
        (disk.look(&path).unwrap(), path)
    });
    disk.trash(&binned.1).expect("the system has a bin");
    fs::create_dir(place.at("elsewhere")).unwrap();
    fs::rename(&moved.1, place.at("elsewhere").join(name("moved"))).unwrap();
    fs::remove_file(&removed.1).unwrap();

    let gone = [binned.0, moved.0, removed.0, stays.0];
    let found = disk.in_bin(&place.0, &gone);
    let is_out = take_out(&disk, &binned.0, &name("binned"));
    assert_eq!(found, binned.0.identity.into_iter().collect());
    assert!(is_out, "{} stays in the bin", name("binned"));
    assert!(disk.in_bin(&place.0, &gone).is_empty());
}

/// Takes the test's own file out of the bin.
#[cfg(target_os = "macos")]
fn take_out(_: &Disk, _: &ows_sync::files::Seen, name: &str) -> bool {
    let bin = std::env::home_dir().unwrap().join(".Trash");
    fs::remove_file(bin.join(name)).is_ok()
}
#[cfg(all(unix, not(target_os = "macos")))]
fn take_out(_: &Disk, _: &ows_sync::files::Seen, name: &str) -> bool {
    let data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from);
    let data = data.unwrap_or_else(|| std::env::home_dir().unwrap().join(".local/share"));
    let _ = fs::remove_file(data.join(format!("Trash/info/{name}.trashinfo")));
    fs::remove_file(data.join("Trash/files").join(name)).is_ok()
}
/// It has another name there, beside a second file with the one it had.
#[cfg(windows)]
fn take_out(disk: &Disk, seen: &ows_sync::files::Seen, _: &str) -> bool {
    let top = std::env::temp_dir();
    let top = top.ancestors().last().unwrap().join("$Recycle.Bin");
    let all = |folder| fs::read_dir(folder).into_iter().flatten().flatten();
    let bins = all(top).map(|bin| bin.path());
    let mut files = bins.flat_map(all).map(|file| file.path());
    let ours = files.find(|file| {
        let now = disk.look(file);
        now.is_ok_and(|now| (now.identity, now.size) == (seen.identity, seen.size))
    });
    ours.is_some_and(|ours| {
        let about = ours
            .file_name()
            .unwrap()
            .to_string_lossy()
            .replacen("$R", "$I", 1);
        let _ = fs::remove_file(ours.with_file_name(about));
        fs::remove_file(ours).is_ok()
    })
}
