//! Programs that write into a file of Windows' own whose bytes are only in Drive, or are on their way. Windows lets
//! nobody write before all of them are here, and this is where that is seen to hold: the engine counts on it.

use crate::{
    held::Program,
    life::Synced,
    placeholders::{MB, begin, hashed, limit, noise, sha256},
};
use ows_sync::{
    disk::Disk,
    files::{Files, Seen},
    known::Choice,
    remote::{Id, MINE},
    versions,
};
use std::{fs, path::Path, time::Duration};

fn look(path: &Path) -> Seen {
    Disk::default().look(path).unwrap()
}
fn id(at: &Synced) -> Id {
    let items = at.cloud.items();
    let film = items.iter().find(|(_, item)| item.name == "film.mov");
    film.unwrap().0.clone()
}
fn with(film: &[u8], from: usize, text: &str) -> Vec<u8> {
    let mut film = film.to_vec();
    film.resize(film.len().max(from + text.len()), 0);
    film[from..from + text.len()].copy_from_slice(text.as_bytes());
    film
}

impl Program {
    fn writes(&mut self, at: usize, text: &str) -> bool {
        let order = format!(
            "$b=[Text.Encoding]::ASCII.GetBytes('{text}'); $null=$f.Seek({at},0); \
             try {{ $f.Write($b,0,$b.Length); $f.Flush($true); 'written' }} catch {{ 'refused' }}"
        );
        self.does(&order) == "written"
    }
}

/// While a program waits to write, the file is what Drive has, and nothing in between is ever seen.
#[test]
fn nobody_writes_into_it_before_all_of_it_is_here() {
    let film = noise(1, 9 * MB);
    type Way = fn(&mut Program) -> bool;
    /// What it makes of the bytes.
    type Edit = fn(&[u8]) -> Vec<u8>;
    let ways: [(&str, Way, Edit); 4] = [
        (
            "in the middle",
            |program| program.writes(8_000_000, "mine"),
            |film| with(film, 8_000_000, "mine"),
        ),
        (
            "behind its end",
            |program| program.writes(10 * MB, "mine"),
            |film| with(film, 10 * MB, "mine"),
        ),
        (
            "shorter",
            |program| program.does("$f.SetLength(5000001); 'cut'") == "cut",
            |film| film[..5_000_001].to_vec(),
        ),
        (
            "through memory",
            |program| {
                let order = "$n=[NullString]::Value; $m=[IO.MemoryMappedFiles.MemoryMappedFile]::CreateFromFile(\
                    $f,$n,0,'ReadWrite',[IO.HandleInheritability]::None,$true); $v=$m.CreateViewAccessor(); \
                    $v.Write(8000000,[byte]109); $v.Flush(); $v.Dispose(); $m.Dispose(); 'mapped'";
                program.does(order) == "mapped"
            },
            |film| with(film, 8_000_000, "m"),
        ),
    ];
    for (what, way, expected) in ways {
        let Some(at) = begin("written-into", &[("film.mov", &film)]) else {
            return;
        };
        let path = at.mine.join("film.mov");
        limit(&at, 2 * MB);
        let before = look(&path);
        let mut program = Program::new(&path);
        let mut waited = 0;
        std::thread::scope(|scope| {
            let writes = scope.spawn(|| assert!(way(&mut program), "{what}: it was refused"));
            while !writes.is_finished() {
                let seen = look(&path);
                if seen.away {
                    assert_eq!((seen, seen.marked), (before, true), "{what}");
                    waited += 1;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        assert!(waited > 15, "{what}: it waited {waited} times");
        assert!(!look(&path).away, "{what}");
        program.closes();
        // Another one that opens it says so to the engine, also where Windows does not change its time.
        at.sync().try_again();
        let expected = expected(&film);
        at.wait(what, || at.cloud.bytes(&id(&at)).unwrap() == expected);
        at.rests();
        assert_eq!(hashed(&path).unwrap(), sha256(&expected), "{what}");
        at.wait("the mark", || look(&path).marked);
        assert_eq!(at.cloud.items()[&id(&at)].versions.len(), 2, "{what}");
        assert_eq!(at.cloud.items().len(), 1, "{what}");
    }
}

/// Drive gets another version while a program waits to write into the old one.
#[test]
fn another_version_in_drive_takes_nothing_of_it() {
    let film = noise(1, 9 * MB);
    for choice in [Choice::Kept, Choice::Fetched] {
        for after in [500, 2_500] {
            let Some(at) = begin("overtaken", &[("film.mov", &film)]) else {
                return;
            };
            let path = at.mine.join("film.mov");
            limit(&at, 2 * MB);
            let mut program = Program::new(&path);
            let written = std::thread::scope(|scope| {
                let writes = scope.spawn(|| program.writes(8_000_000, "mine"));
                std::thread::sleep(Duration::from_millis(after));
                at.cloud.save(&id(&at), b"another film");
                at.sync().choose(MINE, choice);
                at.sync().changed_there(None);
                writes.join().unwrap()
            });
            // It hears that it was not written, or what it wrote is kept beside the new one.
            eprintln!("{choice:?}, after {after} ms: written {written}");
            program.closes();
            at.sync().try_again();
            at.wait("the new one", || {
                fs::metadata(&path).is_ok_and(|about| about.len() == 12)
            });
            // What was in the way is there until the program closed it, and is looked at again after that.
            at.wait("an end", || {
                let status = at.sync().shown().status;
                status.troubles.is_empty() && status.waiting == 0 && status.moving.is_empty()
            });
            at.rests();
            let expected = sha256(&with(&film, 8_000_000, "mine"));
            // Beside the new one where it was still in its place, or put by with the version it belongs to.
            let mut folders = vec![at.mine.clone()];
            let days = fs::read_dir(versions::folder(&at.root))
                .into_iter()
                .flatten();
            folders.extend(days.map(|day| day.unwrap().path()));
            let all = folders
                .iter()
                .flat_map(|folder| fs::read_dir(folder).unwrap());
            let all = all.map(|entry| entry.unwrap().path());
            let mine: Vec<_> = all.filter(|one| *one != path).collect();
            eprintln!("{mine:?}; happened: {:?}", at.sync().shown().status);
            assert_eq!(mine.len(), usize::from(written), "{mine:?}");
            assert!(mine.iter().all(|one| hashed(one).unwrap() == expected));
        }
    }
}

/// Drive knows no hash of a file that nobody changed since it was made, and the time says nothing.
#[test]
fn a_time_that_was_set_back_hides_nothing() {
    let Some(at) = begin("set-back", &[("film.mov", b"0123456789")]) else {
        return;
    };
    at.cloud.options.lock().unwrap().no_first_hash = true;
    let path = at.mine.join("film.mov");
    let mut program = Program::new(&path);
    program.does("$t=(Get-Item $f.Name).LastWriteTimeUtc");
    assert!(program.writes(3, "abc"));
    program.closes();
    program.does("(Get-Item $f.Name).LastWriteTimeUtc=$t");
    at.sync().try_again();
    at.wait("it in Drive", || {
        at.cloud.bytes(&id(&at)).unwrap() == b"012abc6789"
    });
    at.rests();
}
