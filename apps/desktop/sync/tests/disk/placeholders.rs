//! Windows' own files whose bytes are only in Drive, as other programs meet them. This test is the client here, which
//! never waits for such bytes itself, so everything is opened by a program of its own. Those are Windows' own programs:
//! to any other, Windows answers "Access to the cloud file is denied" where nobody's desktop is, as over SSH.

use crate::{Place, drive, life::Synced, read, setting};
use ows_sync::{
    disk::Disk,
    files::{Files, Pin},
    known::Choice,
    pace::Limits,
    remote::MINE,
    report::State,
    testing::{Fuse, cloud::Cloud},
};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

pub const MB: usize = 1024 * 1024;

pub fn noise(seed: u64, much: usize) -> Vec<u8> {
    let mut random = fastrand::Rng::with_seed(seed);
    let mut bytes = vec![0; much];
    random.fill(&mut bytes);
    bytes
}
/// A folder whose files are all only in Drive. None where this Windows has no such files.
pub fn begin(name: &str, files: &[(&str, &[u8])]) -> Option<Synced> {
    let place = Place::new(name);
    if !Disk::default().may_stand(&place.0) {
        eprintln!("this Windows has no files that stand for others here");
        return None;
    }
    let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
    let of_drive = 4 * MB as u64;
    cloud.options.lock().unwrap().block = of_drive;
    cloud.options.lock().unwrap().part = of_drive;
    for (name, bytes) in files {
        cloud.file(MINE, name, bytes);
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
    for (name, bytes) in files {
        let seen = Disk::default().look(&at.mine.join(name)).unwrap();
        assert!(seen.away && seen.marked, "{name}: {seen:?}");
        assert_eq!(seen.size, bytes.len() as u64);
    }
    given(&at);
    Some(at)
}
/// How many bytes Drive gave since the last time.
fn given(at: &Synced) -> usize {
    at.cloud.given.swap(0, Ordering::Relaxed) as usize
}
/// At most so many bytes come in a second.
pub fn limit(at: &Synced, down: usize) {
    let limits = Limits {
        up: 0,
        down: down as u64,
    };
    at.sync().limit(limits);
    at.wait("the limit", || at.sync().shown().limits == limits);
}
pub fn is_away(path: &Path) -> bool {
    // While one file takes another's place there is none for a moment.
    Disk::default().look(path).is_ok_and(|seen| seen.away)
}
fn is_in_step(at: &Synced, name: &str) -> bool {
    let seen = Disk::default().look(&at.mine.join(name));
    seen.is_ok_and(|seen| !seen.away && seen.marked)
}
/// `{}` in the line is the file. The programs of Windows want one way to write it.
fn run(line: &str, path: &Path) -> Output {
    let line = line.replace("{}", &format!("\"{}\"", said(path)));
    let mut command = Command::new("cmd");
    command.raw_arg(format!("/d /s /c \"{line}\""));
    command.output().unwrap()
}
pub fn said(path: &Path) -> String {
    let path: PathBuf = path.components().collect();
    path.display().to_string()
}
fn typed(path: &Path) -> Result<Vec<u8>, String> {
    let output = run("type {}", path);
    if output.stderr.is_empty() {
        Ok(output.stdout)
    } else {
        assert!(output.stdout.is_empty(), "it got bytes and an error");
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}
/// The hash as Windows' own program says it. None where it could not read the file.
pub fn hashed(path: &Path) -> Option<String> {
    let output = run("certutil -hashfile {} SHA256", path);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let hash = text.lines().nth(1)?.trim().to_owned();
    (output.status.success() && hash.len() == 64).then_some(hash)
}
pub fn sha256(bytes: &[u8]) -> String {
    ows_sync::carry::sha256_of(bytes)
}
/// A few bytes from the middle, as a program reads that plays a film.
fn part(path: &Path, from: usize, much: usize) -> Option<Vec<u8>> {
    let path = said(path);
    let line = format!(
        "powershell -NoProfile -Command \"$f=[IO.File]::Open('{}','Open','Read','ReadWrite'); $b=New-Object byte[] \
         {much}; $null=$f.Seek({from},0); $n=$f.Read($b,0,{much}); $f.Close(); $b[0..($n-1)] -join ','\"",
        path
    );
    let output = Command::new("cmd")
        .raw_arg(format!("/d /s /c \"{line}\""))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    text.split(',').map(|byte| byte.parse().ok()).collect()
}

#[test]
fn a_program_gets_the_bytes_of_a_file_that_is_only_in_drive() {
    let film = noise(1, 40 * MB + 77);
    let Some(at) = begin("a-program", &[("a.txt", b"one"), ("film.mov", &film)]) else {
        return;
    };
    let (small, large) = (at.mine.join("a.txt"), at.mine.join("film.mov"));
    assert_eq!(typed(&small).unwrap(), b"one");
    at.wait("the small one is here", || {
        at.sync().shown().places[0].amount.here.files == 1
    });
    assert!(!is_away(&small) && is_away(&large));

    // Whoever wants a part of it waits for the whole file.
    let from = 20_000_000;
    assert_eq!(part(&large, from, 16).unwrap(), film[from..from + 16]);
    at.wait("all of it", || !is_away(&large));
    assert_eq!(hashed(&large).unwrap(), sha256(&film));
    at.wait("both agree", || {
        at.sync().shown().places[0].amount.here.files == 2 && is_in_step(&at, "film.mov")
    });
    at.rests();
    let came = given(&at);
    assert!(came < film.len() + 9 * MB, "{came} bytes came for it");
    // Nothing went to Drive because of it.
    assert_eq!(at.cloud.sent.load(Ordering::Relaxed), 0);
    assert!(
        at.cloud
            .items()
            .values()
            .all(|item| item.versions.len() == 1)
    );
}

#[test]
fn two_programs_open_it_at_once() {
    let film = noise(1, 40 * MB);
    let Some(at) = begin("two-at-once", &[("film.mov", &film)]) else {
        return;
    };
    let path = at.mine.join("film.mov");
    std::thread::scope(|scope| {
        let all = [(), (), ()].map(|()| scope.spawn(|| hashed(&path)));
        for one in all {
            assert_eq!(one.join().unwrap().unwrap(), sha256(&film));
        }
    });
    let came = given(&at);
    assert!(came < film.len() + 13 * MB, "{came} bytes came for it");
}

/// One program goes in the middle of it, and the other one still gets everything.
#[test]
fn one_of_two_programs_goes() {
    let film = noise(1, 12 * MB);
    let Some(at) = begin("one-goes", &[("film.mov", &film)]) else {
        return;
    };
    let path = at.mine.join("film.mov");
    limit(&at, 3 * MB);
    let mut first = Command::new("certutil");
    let first = first.arg("-hashfile").arg(said(&path)).arg("SHA256");
    let mut first = first.stdout(Stdio::null()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let second = std::thread::spawn({
        let path = path.clone();
        move || hashed(&path)
    });
    std::thread::sleep(Duration::from_millis(500));
    first.kill().unwrap();
    first.wait().unwrap();
    assert_eq!(second.join().unwrap().unwrap(), sha256(&film));
}

#[test]
fn a_broken_way_is_an_error_and_no_bytes() {
    let film = noise(1, 40 * MB);
    let Some(at) = begin("broken", &[("a.txt", b"one"), ("film.mov", &film)]) else {
        return;
    };
    let (small, large) = (at.mine.join("a.txt"), at.mine.join("film.mov"));
    let begun = Instant::now();
    at.cloud.options.lock().unwrap().offline = true;
    let said = typed(&small).unwrap_err();
    eprintln!("without a network: {said}");
    assert!(begun.elapsed() < Duration::from_secs(20));
    assert!(is_away(&small));
    at.cloud.options.lock().unwrap().offline = false;

    // The session ended, and nobody signed in again yet.
    at.cloud.options.lock().unwrap().signed_out = true;
    let said = typed(&small).unwrap_err();
    eprintln!("signed out: {said}");
    assert!(is_away(&small));
    at.cloud.options.lock().unwrap().signed_out = false;

    // In the middle of it.
    let mut parts = 0;
    at.cloud.breaks(Some(Box::new(move |step| {
        parts += i32::from(step == "part");
        parts > 4
    })));
    assert_eq!(hashed(&large), None);
    at.cloud.breaks(None);
    // What was given until then is right, and only the rest comes.
    given(&at);
    assert_eq!(hashed(&large).unwrap(), sha256(&film));
    let came = given(&at);
    assert!(came < film.len(), "{came} bytes came again");
    assert_eq!(typed(&small).unwrap(), b"one");

    // Bytes that are not the file's.
    let Some(at) = begin("spoilt", &[("a.txt", b"one"), ("film.mov", &film)]) else {
        return;
    };
    at.cloud.options.lock().unwrap().spoils = Some(1);
    assert!(typed(&at.mine.join("a.txt")).is_err());
    assert_eq!(hashed(&at.mine.join("film.mov")), None);
}

#[test]
fn it_works_in_a_pause_and_not_without_the_client() {
    let Some(mut at) = begin("paused-open", &[("a.txt", b"one"), ("b.txt", b"two")]) else {
        return;
    };
    at.sync().pause(true);
    at.wait("the pause", || {
        at.sync().shown().status.state == State::Paused
    });
    assert_eq!(typed(&at.mine.join("a.txt")).unwrap(), b"one");

    let path = at.mine.join("b.txt");
    at.closed(|| {
        let begun = Instant::now();
        let said = typed(&path).unwrap_err();
        eprintln!("without the client: {said}");
        assert!(begun.elapsed() < Duration::from_secs(5));
    });
    // It is all there again with the next start, which is still in the pause.
    at.wait("the start", || {
        at.sync().shown().status.state == State::Paused
    });
    assert_eq!(typed(&path).unwrap(), b"two");
}

/// What Explorer's menu does: "Always keep on this device" and "Free up space" are nothing but these marks.
#[test]
fn what_the_person_says_in_explorer_is_done() {
    let Some(at) = begin("menu", &[("a.txt", b"one"), ("b.txt", b"two")]) else {
        return;
    };
    let path = at.mine.join("a.txt");
    assert!(run("attrib +P -U {}", &path).status.success());
    at.wait("the bytes", || !is_away(&path));
    at.rests();
    let chosen = at.sync().shown().chosen;
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].choice, Choice::Kept);
    assert_eq!(chosen[0].path, "My files/a.txt");
    assert_eq!(typed(&path).unwrap(), b"one");

    assert!(run("attrib -P +U {}", &path).status.success());
    at.wait("the space", || {
        is_away(&path) && at.sync().shown().chosen.is_empty()
    });
    at.rests();

    // A whole folder.
    assert!(run("attrib +P -U {} /D", &at.mine).status.success());
    at.wait("everything", || {
        ["a.txt", "b.txt"]
            .iter()
            .all(|name| !is_away(&at.mine.join(name)))
    });
    at.rests();
    assert_eq!(at.sync().shown().places[0].choice, Choice::Kept);
    // What the client's own menu says shows there.
    let id = chosen[0].id.clone();
    at.sync().choose(&id, Choice::Fetched);
    at.sync().free_up(&id);
    at.wait("the space again", || is_away(&path));
    let pin = Disk::default().look(&path).unwrap().pin;
    assert_ne!(pin, Pin::Kept);
}

#[test]
fn a_program_saves_into_a_file_that_was_only_in_drive() {
    let film = noise(1, 9 * MB);
    let files: [(&str, &[u8]); 5] = [
        ("added.log", b"one\r\n"),
        ("Letter.docx", b"the letter"),
        ("over.txt", b"what was"),
        ("film.mov", &film),
        ("cut.txt", b"a long text"),
    ];
    let Some(at) = begin("saved", &files) else {
        return;
    };
    // At the end of it, over all of it, and in the middle.
    assert!(
        run("echo two>> {}", &at.mine.join("added.log"))
            .status
            .success()
    );
    assert!(
        run("echo what is> {}", &at.mine.join("over.txt"))
            .status
            .success()
    );
    let line = "powershell -NoProfile -Command \"$f=[IO.File]::Open('{}','Open','ReadWrite'); $null=$f.Seek(5000000,0); \
                $f.WriteByte(7); $f.WriteByte(8); $f.Close(); $f=[IO.File]::Open('{0}','Open','ReadWrite'); \
                $f.SetLength(6); $f.Close()\"";
    let line = line.replace("{}", &said(&at.mine.join("film.mov")));
    let line = line.replace("{0}", &said(&at.mine.join("cut.txt")));
    let output = Command::new("cmd")
        .raw_arg(format!("/d /s /c \"{line}\""))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // As Word saves: a file that says it is open, a new one beside it, and two names that change.
    let letter = at.mine.join("Letter.docx");
    let mark = at.mine.join("~$Letter.docx");
    assert_eq!(typed(&letter).unwrap(), b"the letter");
    fs::write(&mark, "Ada").unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let (new, old) = (at.mine.join("~WRD0001.tmp"), at.mine.join("~WRL0002.tmp"));
    fs::write(&new, "the letter, signed").unwrap();
    fs::rename(&letter, &old).unwrap();
    fs::rename(&new, &letter).unwrap();
    fs::remove_file(&old).unwrap();
    fs::remove_file(&mark).unwrap();

    let mut film = film.clone();
    (film[5_000_000], film[5_000_001]) = (7, 8);
    let there = |name: &str| drive(&at.cloud, name).unwrap_or_default();
    at.wait("the texts in Drive", || {
        there("added.log") == "one\r\ntwo\r\n"
            && there("over.txt") == "what is\r\n"
            && there("cut.txt") == "a long"
            && there("Letter.docx") == "the letter, signed"
    });
    at.wait("the film in Drive", || {
        let items = at.cloud.items();
        let (id, _) = items
            .iter()
            .find(|(_, item)| item.name == "film.mov")
            .unwrap();
        at.cloud.bytes(id).unwrap() == film
    });
    at.rests();
    // Each is still the one file that it was, with a version more, and nothing else is there.
    let items = at.cloud.items();
    assert_eq!(
        items.len(),
        5,
        "{:?}",
        items.values().map(|item| &item.name).collect::<Vec<_>>()
    );
    assert!(
        items
            .values()
            .all(|item| item.versions.len() >= 2 && !item.trashed)
    );
    at.wait("the marks", || {
        files.iter().all(|(name, _)| is_in_step(&at, name))
    });
}

#[test]
fn drive_goes_on_with_a_file_that_is_not_here() {
    let Some(at) = begin(
        "goes-on",
        &[("a.txt", b"one"), ("b.txt", b"two"), ("c.txt", b"three")],
    ) else {
        return;
    };
    let id = |name: &str| {
        let mut items = at.cloud.items().into_iter();
        items.find(|(_, item)| item.name == name).unwrap().0
    };
    let team = at.cloud.folder(MINE, "Team");
    let (a, b, c) = (id("a.txt"), id("b.txt"), id("c.txt"));
    at.cloud.save(&a, b"another, longer one");
    at.cloud.change(&b, |item| {
        (item.parent, item.name) = (team.clone(), "B.txt".into())
    });
    at.cloud.change(&c, |item| item.trashed = true);
    at.sync().changed_there(None);
    let moved = at.mine.join("Team/B.txt");
    at.wait("what Drive did", || {
        moved.exists() && !at.mine.join("b.txt").exists() && !at.mine.join("c.txt").exists()
    });
    at.rests();
    let first = at.mine.join("a.txt");
    assert_eq!(fs::metadata(&first).unwrap().len(), 19);
    assert!(is_away(&first) && is_away(&moved));
    assert_eq!(given(&at), 0);
    assert_eq!(typed(&first).unwrap(), b"another, longer one");
    assert_eq!(typed(&moved).unwrap(), b"two");

    // The other way, by a program: nothing of it needs the bytes.
    at.sync().free_up(MINE);
    at.wait("the space", || is_away(&first) && is_away(&moved));
    at.rests();
    given(&at);
    assert!(
        run(
            &format!("move {{}} \"{}\"", said(&at.mine.join("Team/C.txt"))),
            &first
        )
        .status
        .success()
    );
    assert!(run("del {}", &moved).status.success());
    at.wait("it in Drive", || {
        let items = at.cloud.items();
        (&*items[&a].name, &items[&a].parent) == ("C.txt", &team) && items[&b].trashed
    });
    at.rests();
    assert_eq!(given(&at), 0);
    assert!(is_away(&at.mine.join("Team/C.txt")));

    // Copied, and moved out of the folder: whoever has it then has the bytes.
    let out = at.place.at("out.txt");
    assert!(
        run(
            &format!("copy {{}} \"{}\"", said(&out)),
            &at.mine.join("Team/C.txt")
        )
        .status
        .success()
    );
    assert_eq!(read(&out), "another, longer one");
}

#[test]
fn a_file_that_nobody_may_change_stands_there_too() {
    let place = Place::new("only-read");
    if !Disk::default().may_stand(&place.0) {
        return;
    }
    let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
    let id = cloud.file(MINE, "a.txt", b"one");
    cloud.change(&id, |item| item.rights.edit = false);
    let root = place.at("Open Workspace");
    let mine = [MINE.to_owned()];
    let sync = setting(&place, &cloud).begin(&root, &mine, &[], Choice::Fetched, false, || {});
    let at = Synced::of(sync.unwrap(), cloud, place);
    let path = at.mine.join("a.txt");
    at.wait("the file", || path.exists());
    at.rests();
    let is_locked = || fs::metadata(&path).unwrap().permissions().readonly();
    assert!(is_away(&path) && is_locked());
    at.cloud.save(&id, b"another");
    at.sync().changed_there(None);
    at.wait("the new one", || fs::metadata(&path).unwrap().len() == 7);
    assert!(is_away(&path) && is_locked());
    assert_eq!(typed(&path).unwrap(), b"another");
    at.wait("it is in step", || is_in_step(&at, "a.txt"));
    at.rests();
    at.sync().free_up(&id);
    at.wait("the space", || is_away(&path));
    assert!(is_locked());
    at.rests();
    assert_eq!(at.sync().shown().status.troubles, []);
}

#[test]
fn the_folder_may_go_elsewhere() {
    let Some(mut at) = begin("elsewhere", &[("a.txt", b"one"), ("b.txt", b"two")]) else {
        return;
    };
    let moved = at.place.at("Another name");
    let root = at.root.clone();
    at.closed(|| fs::rename(&root, &moved).unwrap());
    at.wait("the question", || {
        matches!(at.sync().shown().status.state, State::Asking(_))
    });
    assert!(at.sync().moved_to(&moved).recv().unwrap());
    at.rests();
    assert_eq!(typed(&moved.join("My files/a.txt")).unwrap(), b"one");
    assert!(is_away(&moved.join("My files/b.txt")));

    // Given up, nothing is left that only stood for a file, and Windows knows nothing of the folder.
    at.wait("it is in step", || {
        at.sync().shown().places[0].amount.here.files == 1
    });
    at.rests();
    at.stop();
    let left: Vec<PathBuf> = fs::read_dir(moved.join("My files"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(left, [moved.join("My files/a.txt")]);
    assert_eq!(read(&left[0]), "one");
    let seen = Disk::default().look(&left[0]).unwrap();
    assert!(!seen.marked && !seen.away);
    assert!(Disk::default().may_stand(&moved));
}

#[test]
fn a_long_way_down_and_with_a_limit() {
    let place = Place::new("deep");
    if !Disk::default().may_stand(&place.0) {
        return;
    }
    let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
    cloud.options.lock().unwrap().block = 4 * MB as u64;
    let mut folder = MINE.to_owned();
    let mut path = place.at("Open Workspace/My files");
    for letter in ["x", "y", "z"] {
        let name = letter.repeat(100);
        folder = cloud.folder(&folder, &name);
        path.push(name);
    }
    let film = noise(1, 9 * MB);
    cloud.file(&folder, "film.mov", &film);
    path.push("film.mov");
    let root = place.at("Open Workspace");
    let mine = [MINE.to_owned()];
    let sync = setting(&place, &cloud).begin(&root, &mine, &[], Choice::Fetched, false, || {});
    let at = Synced::of(sync.unwrap(), cloud, place);
    at.wait("the file", || path.exists());
    at.rests();
    assert!(is_away(&path));
    // The person's limit counts for this too.
    limit(&at, 3 * MB);
    let begun = Instant::now();
    let verbatim = format!(r"\\?\{}", said(&path));
    assert_eq!(typed(Path::new(&verbatim)).unwrap(), film);
    assert!(
        begun.elapsed() > Duration::from_millis(1500),
        "{:?}",
        begun.elapsed()
    );
}

/// Many programs read a little of a file and write into it at once. Where Windows gives a program its bytes before the
/// whole file is here, that write takes the place of what was still coming, and zeros are left there.
#[test]
fn a_write_right_after_a_read_takes_nothing_away() {
    // At the end as the system's shell does it, which looks at the last byte; while another one reads it; without
    // reading; and in the middle.
    let ways = [
        "echo two>> {}",
        "start /b cmd /d /c type {} >nul & echo two>> {}",
        "powershell -NoProfile -Command \"[IO.File]::AppendAllText('{}',\\\"two`r`n\\\")\"",
        "powershell -NoProfile -Command \"$f=[IO.File]::Open('{}','Open','ReadWrite'); $null=$f.ReadByte(); \
         $f.Position=3; $f.WriteByte(65); $f.Close()\"",
    ];
    let start = |number: usize| noise(number as u64 + 1, [5, 600, 5_000, 300_000][number % 4]);
    for (way, line) in ways.iter().enumerate() {
        let names: Vec<_> = (0..24).map(|number| format!("{number}.log")).collect();
        let bytes: Vec<_> = (0..names.len()).map(start).collect();
        let files = names.iter().zip(&bytes);
        let files: Vec<(&str, &[u8])> = files.map(|(name, bytes)| (&**name, &**bytes)).collect();
        let Some(at) = begin(&format!("at-once-{way}"), &files) else {
            return;
        };
        for name in &names {
            let line = match way {
                0 | 1 => line.replace("{}", &format!("\"{}\"", said(&at.mine.join(name)))),
                _ => line.replace("{}", &said(&at.mine.join(name))),
            };
            let output = run(&line, &at.mine);
            assert!(output.status.success(), "{line}: {output:?}");
        }
        for (name, before) in names.iter().zip(bytes) {
            let mut expected = before;
            match way {
                3 => expected[3] = 65,
                _ => expected.extend(b"two\r\n"),
            }
            let what = format!("{name}, {} bytes, {line}", expected.len());
            assert!(fs::read(at.mine.join(name)).unwrap() == expected, "{what}");
            at.wait(&what, || {
                let items = at.cloud.items();
                let (id, _) = items.iter().find(|(_, item)| item.name == *name).unwrap();
                at.cloud.bytes(id).unwrap() == expected
            });
        }
        at.rests();
    }
}
