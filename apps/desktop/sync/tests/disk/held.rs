//! Another program has a file open that is to give way, and goes on writing into it wherever it is by then.

use crate::{drive, life::Synced, read};
use ows_sync::{disk::Disk, files::Files, remote::Id, report::Why, versions};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

/// It does what it is told, line by line. On Windows it is one that keeps nobody from renaming its file.
pub struct Program {
    child: Child,
    orders: ChildStdin,
    answers: BufReader<ChildStdout>,
}
impl Program {
    pub fn new(path: &Path) -> Self {
        let mut command;
        if cfg!(windows) {
            command = Command::new("powershell");
            command.args(["-NoProfile", "-NonInteractive", "-Command", "-"]);
        } else {
            command = Command::new("sh");
        }
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let mut program = Self {
            orders: child.stdin.take().unwrap(),
            answers: BufReader::new(child.stdout.take().unwrap()),
            child,
        };
        let path: std::path::PathBuf = path.components().collect();
        let path = path.display();
        program.does(&match cfg!(windows) {
            true => {
                format!("$f=[IO.File]::Open('{path}','Open','ReadWrite','ReadWrite,Delete')")
            }
            false => format!("exec 3>>'{path}'"),
        });
        program
    }
    pub fn does(&mut self, order: &str) -> String {
        writeln!(self.orders, "{order}\necho so").unwrap();
        let mut said = vec![];
        loop {
            let mut line = String::new();
            assert!(self.answers.read_line(&mut line).unwrap() > 0, "it went");
            match line.trim() {
                "so" => return said.join("\n"),
                line => said.push(line.to_owned()),
            }
        }
    }
    /// Writes this at the end.
    pub fn adds(&mut self, text: &str) {
        self.does(&match cfg!(windows) {
            true => format!(
                "$null=$f.Seek(0,2); $b=[Text.Encoding]::ASCII.GetBytes('{text}'); $f.Write($b,0,$b.Length); \
                 $f.Flush($true)"
            ),
            false => format!("printf %s '{text}' >&3"),
        });
    }
    pub fn closes(&mut self) {
        self.does(if cfg!(windows) {
            "$f.Close()"
        } else {
            "exec 3>&-"
        });
    }
}
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn id(at: &Synced, name: &str) -> Id {
    let items = at.cloud.items();
    let one = items.iter().find(|(_, item)| item.name == name);
    one.unwrap().0.clone()
}

#[test]
fn the_space_of_a_file_that_is_open_is_not_freed() {
    let at = Synced::new("held-space", &[("a.txt", "one"), ("b.txt", "two")]);
    let path = at.mine.join("a.txt");
    let mut program = Program::new(&path);
    assert!(Disk::default().in_use(&path) && !Disk::default().in_use(&at.mine.join("b.txt")));
    for name in ["a.txt", "b.txt"] {
        at.sync().free_up(&id(&at, name));
    }
    at.wait("the reason", || {
        let shown = at.sync().shown();
        shown
            .status
            .troubles
            .iter()
            .any(|one| one.why == Why::InUse)
            && shown.places[0].amount.away.files == 1
    });
    program.adds(", more");
    program.closes();
    assert!(!Disk::default().in_use(&path));
    at.sync().try_again();
    at.wait("what it wrote", || {
        drive(&at.cloud, "a.txt").as_deref() == Some("one, more")
    });
    at.sync().free_up(&id(&at, "a.txt"));
    at.wait("the space", || {
        at.sync().shown().places[0].amount.away.files == 2
    });
    assert_eq!(drive(&at.cloud, "a.txt").unwrap(), "one, more");
}

/// Drive has another version, which takes the place of the one that the program has open.
#[test]
fn what_it_writes_into_an_old_version_is_kept_with_it() {
    let at = Synced::new("held-version", &[("a.txt", "one")]);
    let path = at.mine.join("a.txt");
    let mut program = Program::new(&path);
    at.cloud.save(&id(&at, "a.txt"), b"another one");
    at.sync().changed_there(None);
    // The two files change places at once, and the old one is put by after it.
    at.wait("the new one", || {
        read(&path) == "another one" && versions::folder(&at.root).exists()
    });
    at.rests();
    program.adds(", more");
    program.closes();
    let mut old = vec![];
    for day in fs::read_dir(versions::folder(&at.root)).unwrap() {
        let day = fs::read_dir(day.unwrap().path()).unwrap();
        old.extend(day.map(|entry| read(&entry.unwrap().path())));
    }
    assert_eq!(old, ["one, more"]);
    at.sync().try_again();
    at.rests();
    assert_eq!(read(&path), "another one");
}
