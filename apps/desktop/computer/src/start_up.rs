//! Starting with the computer, each system's own way: an agent of the person's on macOS, their `Run` key on Windows,
//! an autostart entry on Linux. Nothing of it needs an administrator.

use crate::installed::{Installed, Kind};
use std::{io, path::Path};

/// Started with this, the client shows no window until it is asked to.
pub const BACKGROUND: &str = "--background";
#[cfg(any(target_os = "macos", test))]
const NAME: &str = "io.openworkspace.desktop";

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use crate::home;
    use std::{fs, path::PathBuf};

    fn place() -> io::Result<PathBuf> {
        let home = home().ok_or(io::ErrorKind::NotFound)?;
        Ok(home.join(format!("Library/LaunchAgents/{NAME}.plist")))
    }
    pub fn starts() -> bool {
        place().is_ok_and(|place| place.exists())
    }
    pub fn set(program: Option<&Path>) -> io::Result<()> {
        let place = place()?;
        match program {
            Some(program) => {
                fs::create_dir_all(place.parent().expect("a folder"))?;
                fs::write(place, agent(program))
            }
            None => fs::remove_file(place),
        }
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use windows_registry::CURRENT_USER;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Open Workspace";

    pub fn starts() -> bool {
        let run = CURRENT_USER.open(RUN);
        run.is_ok_and(|run| run.get_string(VALUE).is_ok())
    }
    pub fn set(program: Option<&Path>) -> io::Result<()> {
        let run = CURRENT_USER.create(RUN).map_err(io::Error::other)?;
        match program {
            Some(program) => {
                run.set_string(VALUE, format!("\"{}\" {BACKGROUND}", program.display()))
            }
            None => run.remove_value(VALUE),
        }
        .map_err(io::Error::other)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod system {
    use super::*;
    use crate::home;
    use std::{fs, path::PathBuf};

    fn place() -> io::Result<PathBuf> {
        let chosen = ows_client::named_folder("XDG_CONFIG_HOME");
        let folder = chosen.or_else(|| home().map(|home| home.join(".config")));
        let folder = folder.ok_or(io::ErrorKind::NotFound)?;
        Ok(folder.join("autostart/open-workspace.desktop"))
    }
    pub fn starts() -> bool {
        place().is_ok_and(|place| place.exists())
    }
    pub fn set(program: Option<&Path>) -> io::Result<()> {
        let place = place()?;
        match program {
            Some(program) => {
                fs::create_dir_all(place.parent().expect("a folder"))?;
                fs::write(place, entry(program))
            }
            None => fs::remove_file(place),
        }
    }
}

/// Makes an archive known to the desktop of Linux: its name, its icon and the page's links. The other packages do so
/// when they are installed.
pub fn register(installed: &Installed) -> io::Result<()> {
    if installed.kind != Kind::Archive {
        return Ok(());
    }
    let chosen = ows_client::named_folder("XDG_DATA_HOME");
    let share = chosen.or_else(|| crate::home().map(|home| home.join(".local/share")));
    let share = share.ok_or(io::ErrorKind::NotFound)?;
    let (entry, icons) = (
        share.join("applications/open-workspace.desktop"),
        share.join("icons/hicolor/256x256/apps"),
    );
    let text = std::fs::read_to_string(installed.part("open-workspace.desktop"))?;
    let text = placed(&text, &installed.program);
    // The kinds of files of the sync folder. An archive of an earlier version has no such file.
    let kinds = share.join("mime");
    let known = kinds.join("packages/open-workspace.xml");
    let kind = std::fs::read(installed.part("open-workspace.xml")).ok();
    let is_known = kind.is_none() || std::fs::read(&known).ok() == kind;
    if is_known && std::fs::read_to_string(&entry).is_ok_and(|there| there == text) {
        return Ok(());
    }
    std::fs::create_dir_all(entry.parent().expect("a folder"))?;
    std::fs::create_dir_all(&icons)?;
    std::fs::copy(
        installed.part("open-workspace.png"),
        icons.join("open-workspace.png"),
    )?;
    std::fs::write(&entry, text)?;
    if let Some(kind) = kind {
        std::fs::create_dir_all(kinds.join("packages"))?;
        std::fs::write(known, kind)?;
        let _ = std::process::Command::new("update-mime-database")
            .arg(&kinds)
            .status();
    }
    std::process::Command::new("xdg-mime")
        .args(["default", "open-workspace.desktop"])
        .args([
            "x-scheme-handler/open-workspace",
            "application/x-open-workspace-document",
        ])
        .status()?;
    Ok(())
}

/// Takes what [`register`] put there away again. A package's own entries are in the system's folders and go with it.
pub fn unregister() {
    if cfg!(target_os = "linux") {
        let chosen = ows_client::named_folder("XDG_DATA_HOME");
        let share = chosen.or_else(|| crate::home().map(|home| home.join(".local/share")));
        for name in [
            "applications/open-workspace.desktop",
            "icons/hicolor/256x256/apps/open-workspace.png",
            "mime/packages/open-workspace.xml",
        ] {
            let _ = share
                .as_ref()
                .map(|share| std::fs::remove_file(share.join(name)));
        }
    }
}

/// Whether the client starts when the person signs in to the computer.
pub fn starts() -> bool {
    system::starts()
}

pub fn set(on: bool) -> io::Result<()> {
    if !on {
        return match system::set(None) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            _ if !starts() => Ok(()),
            other => other,
        };
    }
    system::set(Some(&std::env::current_exe()?))
}

#[cfg(any(target_os = "macos", test))]
fn agent(program: &Path) -> String {
    let program = program.to_string_lossy();
    let program = program
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{NAME}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{program}</string>
		<string>{BACKGROUND}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#
    )
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn entry(program: &Path) -> String {
    let program = quoted(program);
    format!(
        "[Desktop Entry]\nType=Application\nName=Open Workspace\nIcon=open-workspace\n\
         Exec=\"{program}\" {BACKGROUND}\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// The entry of an archive in the menu of the desktop, which leaves it out once the folder of the client is gone.
fn placed(entry: &str, program: &Path) -> String {
    let whole = program.to_string_lossy().replace('\\', r"\\");
    let program = quoted(program);
    let lines = format!("TryExec={whole}\nExec=\"{program}\"");
    entry.replace("Exec=PROGRAM", &lines)
}

/// A path within the quotes of a desktop entry, which reads some letters as its own.
fn quoted(program: &Path) -> String {
    program
        .to_string_lossy()
        .chars()
        .fold(String::new(), |mut quoted, letter| {
            match letter {
                '\\' => quoted.push_str(r"\\\\"),
                '"' | '`' | '$' => quoted.extend([r"\\", &letter.to_string()]),
                '%' => quoted.push_str("%%"),
                other => quoted.push(other),
            }
            quoted
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_programs_place_is_written_as_each_system_reads_it() {
        let agent = agent(Path::new("/Applications/R&D/ows-desktop"));
        assert!(agent.contains("<string>/Applications/R&amp;D/ows-desktop</string>"));
        assert!(agent.contains(&format!("<string>{BACKGROUND}</string>")));
        let entry = entry(Path::new("/opt/50% $off/ows-desktop"));
        assert!(
            entry.contains("Exec=\"/opt/50%% \\\\$off/ows-desktop\" --background"),
            "{entry}"
        );
    }

    #[test]
    fn an_archives_entry_names_the_program_that_must_be_there() {
        let entry = include_str!("../../package/open-workspace.desktop");
        let entry = placed(entry, Path::new("/srv/ada/my apps/50%/open-workspace"));
        for line in [
            "TryExec=/srv/ada/my apps/50%/open-workspace",
            "Exec=\"/srv/ada/my apps/50%%/open-workspace\" %u",
        ] {
            assert!(entry.lines().any(|there| there == line), "{entry}");
        }
    }
}
