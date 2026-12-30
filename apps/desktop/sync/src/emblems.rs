//! Signs at files in the file managers of GNOME, Cinnamon and MATE, which show the emblems that GVfs keeps for a file.
//! Its own program `gio` writes them. Where it is not there, or keeps none, there are no signs. macOS shows such signs
//! only for an extension that Apple's own signing lets into the Finder, and Windows has its own (`placeholder.rs`).

use crate::files::{Sign, Signs};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        OnceLock,
        mpsc::{self, Sender},
    },
    thread,
};

const KEY: &str = "metadata::emblems";

fn emblem(sign: Sign) -> &'static str {
    match sign {
        Sign::InStep => "emblem-default",
        Sign::Attention => "emblem-important",
    }
}
/// What is another one now, and at which files there is none any more. Those go first.
fn changes(before: &Signs, now: &Signs) -> Vec<(PathBuf, Option<&'static str>)> {
    let gone = before.keys().filter(|path| !now.contains_key(*path));
    let new = now
        .iter()
        .filter(|(path, sign)| before.get(*path) != Some(sign));
    gone.map(|path| (path.clone(), None))
        .chain(new.map(|(path, sign)| (path.clone(), Some(emblem(*sign)))))
        .collect()
}

/// Shows these, one after the other and behind whatever else happens.
pub fn show(before: &Signs, now: &Signs) {
    static WRITER: OnceLock<Sender<(PathBuf, Option<&'static str>)>> = OnceLock::new();
    let writer = WRITER.get_or_init(|| {
        let (tell, signs) = mpsc::channel::<(PathBuf, _)>();
        let thread = thread::Builder::new().name("signs".into());
        let _ = thread.spawn(move || {
            for (path, emblem) in signs {
                if !write(&path, emblem) {
                    return;
                }
            }
        });
        tell
    });
    for change in changes(before, now) {
        // Nobody is there where the system keeps no signs.
        let _ = writer.send(change);
    }
}
/// Answers whether the system keeps signs at all.
fn write(path: &Path, emblem: Option<&'static str>) -> bool {
    if !path.exists() {
        return true;
    }
    let gio = || {
        let mut gio = Command::new("gio");
        gio.stdin(Stdio::null()).stderr(Stdio::null());
        gio
    };
    let there = gio().arg("info").args(["-a", KEY]).arg(path).output();
    let Ok(there) = there else {
        return false;
    };
    let there = String::from_utf8_lossy(&there.stdout).into_owned();
    let ours = [Sign::InStep, Sign::Attention].map(self::emblem);
    let has = there.lines().find_map(|line| line.trim().strip_prefix(KEY));
    let has = has.map(|has| has.trim_matches([':', ' ', '[', ']']));
    if has.is_some_and(|has| !has.is_empty() && !ours.contains(&has)) {
        // The person's own.
        return true;
    }
    let mut set = gio();
    set.arg("set").stdout(Stdio::null());
    match emblem {
        Some(emblem) => set.args(["-t", "stringv"]).arg(path).args([KEY, emblem]),
        None => set.args(["-t", "unset"]).arg(path).arg(KEY),
    };
    set.status().is_ok_and(|status| status.success()) || !path.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_written() {
        let signs = |some: &[(&str, Sign)]| -> Signs {
            some.iter().map(|(at, sign)| (at.into(), *sign)).collect()
        };
        let before = signs(&[
            ("a", Sign::InStep),
            ("b", Sign::InStep),
            ("c", Sign::Attention),
        ]);
        let now = signs(&[
            ("a", Sign::InStep),
            ("b", Sign::Attention),
            ("d", Sign::InStep),
        ]);
        let expected = [
            ("c", None),
            ("b", Some("emblem-important")),
            ("d", Some("emblem-default")),
        ];
        assert_eq!(
            changes(&before, &now),
            expected.map(|(path, emblem)| (path.into(), emblem))
        );
        assert_eq!(changes(&now, &now), []);
    }
}
