//! The signs in Linux' file managers. They need GVfs and a session's bus:
//! `dbus-run-session -- cargo test -p ows-sync --test disk -- --ignored signs`.

use super::*;
use std::process::Command;

fn emblem(path: &Path) -> String {
    let mut gio = Command::new("gio");
    gio.args(["info", "-a", "metadata::emblems"]).arg(path);
    let said = String::from_utf8(gio.output().unwrap().stdout).unwrap();
    let mut lines = said.lines();
    let line = lines.find_map(|line| line.trim().strip_prefix("metadata::emblems: "));
    line.unwrap_or_default().to_owned()
}

#[test]
#[ignore = "needs GVfs"]
fn signs_come_and_go() {
    let place = Place::new("signs");
    let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
    cloud.file(MINE, "a.txt", b"one");
    let mut sync = Some(begin(&place, &cloud, || {}));
    let top = place.at("Open Workspace");
    let mine = top.join("My files");
    let is = |path: &Path, wanted: &str| wait(wanted, || emblem(path) == wanted);
    is(&mine, "[emblem-default]");

    // It is in none of the folders that are kept, so it is on this computer alone.
    let (alone, own) = (top.join("Alone.txt"), mine.join("a.txt"));
    fs::write(&alone, "two").unwrap();
    is(&alone, "[emblem-important]");
    let mut gio = Command::new("gio");
    gio.args(["set", "-t", "stringv"]).arg(&own);
    gio.args(["metadata::emblems", "emblem-favorite"]);
    assert!(gio.status().unwrap().success());
    fs::rename(&alone, mine.join("Alone.txt")).unwrap();
    is(&mine.join("Alone.txt"), "");

    // They go with the client, and the person's own stay.
    drop(sync.take());
    is(&mine, "");
    assert_eq!(emblem(&own), "[emblem-favorite]");
    let again = setting(&place, &cloud).open(|| {}).unwrap().unwrap();
    is(&mine, "[emblem-default]");
    again.stop();
    is(&mine, "");
}
