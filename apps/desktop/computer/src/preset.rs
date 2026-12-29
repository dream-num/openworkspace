//! The address the client offers at its first start, where someone gave one: whoever manages the computer, by the means
//! of its system, or whoever ran the installer. It is a suggestion. The person sees it, signs in there or enters
//! another, and nobody is signed in by it.
//!
//! - macOS: `WorkspaceAddress` in the settings of `io.openworkspace.desktop`, as a management profile sets it
//! - Windows: the same name under `Software\Policies\Open Workspace`, of the computer or of the person, and then what the
//!   installer was given (`/WORKSPACE=`) or is called
//! - Linux: a line `WorkspaceAddress=…` in `/etc/open-workspace/desktop.conf`

use ows_client::Address;

const NAME: &str = "WorkspaceAddress";

pub fn address() -> Option<Address> {
    system::address()
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use objc2_foundation::{NSString, NSUserDefaults};

    /// What a profile sets comes before what stands in the person's own settings.
    pub fn address() -> Option<Address> {
        let settings = NSUserDefaults::standardUserDefaults();
        let said = settings.stringForKey(&NSString::from_str(NAME))?;
        Address::in_text(&said.to_string()).ok()
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use ows_client::preset::of_installer;
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

    const MANAGED: &str = r"Software\Policies\Open Workspace";
    /// Written by package/windows.nsi.
    const INSTALLED: &str = r"Software\Open Workspace";

    pub fn address() -> Option<Address> {
        let of = |root: &windows_registry::Key, place: &str, name: &str| {
            root.open(place).ok()?.get_string(name).ok()
        };
        let mut said = [
            of(LOCAL_MACHINE, MANAGED, NAME),
            of(CURRENT_USER, MANAGED, NAME),
            of(CURRENT_USER, INSTALLED, NAME),
        ]
        .into_iter()
        .flatten();
        said.find_map(|said| Address::in_text(&said).ok())
            .or_else(|| of_installer(&of(CURRENT_USER, INSTALLED, "Installer")?))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod system {
    use super::*;

    pub fn address() -> Option<Address> {
        read(&std::fs::read_to_string("/etc/open-workspace/desktop.conf").ok()?)
    }
}

/// Reads a file of lines `Name=value`, where `#` begins a remark.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn read(file: &str) -> Option<Address> {
    file.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == NAME).then(|| Address::in_text(value).ok())?
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_file_names_the_workspace() {
        let read = |file| read(file).map(|address| address.to_string());
        let file = "# Our workspace\n\nWorkspaceAddress = https://work.example.com\n";
        assert_eq!(read(file).as_deref(), Some("https://work.example.com"));
        for file in [
            "",
            "#WorkspaceAddress=work.example.com",
            "WorkspaceAddress=",
            "Other=work.example.com",
        ] {
            assert_eq!(read(file), None, "{file}");
        }
    }
}
