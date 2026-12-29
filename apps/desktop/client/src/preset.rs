//! The workspace a client was installed for, as the name of its installer says it: on Windows a workspace gives the
//! installer out under a name with its own address (`desktopInstallerName` of the contract). Anyone can name a file, so
//! the address is only offered, and the person sees it before they sign in.

use crate::Address;

const BEGINS: &str = "open-workspace-";
const ENDS: &str = "-setup";

/// Reads the name, also after a browser or Windows made it another one: `… (1).exe`, `… - Copy.exe`.
pub fn of_installer(name: &str) -> Option<Address> {
    let name = name.to_ascii_lowercase();
    let name = name.split([' ', '(']).next()?;
    let name = name.strip_suffix(".exe").unwrap_or(name);
    let said = name.strip_prefix(BEGINS)?.strip_suffix(ENDS)?;
    let mut parts = said.split('_').peekable();
    let host = parts.next()?;
    let port = parts.next_if(|part| part.bytes().all(|byte| byte.is_ascii_digit()));
    let scheme = match (parts.next(), parts.next()) {
        (None, _) => "https",
        (Some("http"), None) => "http",
        _ => return None,
    };
    let port = port.map(|port| format!(":{port}")).unwrap_or_default();
    let address = Address::parse(&format!("{scheme}://{host}{port}")).ok()?;
    // Nothing was read into it that is not there.
    (address.host() == host).then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installers_name_says_the_workspace() {
        for (name, address) in [
            (
                "Open-Workspace-work.example.com-setup.exe",
                "https://work.example.com",
            ),
            (
                "Open-Workspace-work.example.com-setup (1).exe",
                "https://work.example.com",
            ),
            (
                "Open-Workspace-work.example.com-setup(1).exe",
                "https://work.example.com",
            ),
            (
                "Open-Workspace-work.example.com-setup - Copy.exe",
                "https://work.example.com",
            ),
            (
                "open-workspace-work.example.com_8443-setup.exe",
                "https://work.example.com:8443",
            ),
            (
                "Open-Workspace-192.168.1.20_3010_http-setup.exe",
                "http://192.168.1.20:3010",
            ),
            ("Open-Workspace-my-setup-setup.exe", "https://my-setup"),
        ] {
            let read = of_installer(name).map(|address| address.to_string());
            assert_eq!(read.as_deref(), Some(address), "{name}");
        }
        for name in [
            // The project's own packages, which are for every workspace.
            "open-workspace-0.1.0-windows-x86_64.exe",
            "open-workspace-setup.exe",
            "Open-Workspace--setup.exe",
            "Open-Workspace-work.example.com_ftp-setup.exe",
            "Open-Workspace-work.example.com_99999-setup.exe",
            "Open-Workspace-ada@work.example.com-setup.exe",
            "setup.exe",
        ] {
            assert_eq!(of_installer(name), None, "{name}");
        }
    }
}
