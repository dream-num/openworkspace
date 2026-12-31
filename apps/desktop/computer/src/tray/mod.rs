//! The client's sign among the system's own: in the menu bar of macOS, beside the clock of Windows, and in the panel of
//! a Linux desktop that has a place for such signs. It reaches chat and the sync folder while no window is open, and has
//! the few things one wants of it then.
//!
//! - **macOS** (`mac.rs`): a press opens the menu, as with every sign of the menu bar.
//! - **Windows** (`windows.rs`): a press opens the client, the other button the menu.
//! - **Linux** (`linux.rs`): what the desktop makes of it. One without such a place shows nothing, and says nothing.
//!
//! What it shows is made by whoever holds it ([`Tray::show`]), and what is pressed comes back by its name.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
mod mark;
#[cfg(windows)]
mod windows;

pub use mark::Mark;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use mac as system;
#[cfg(target_os = "macos")]
pub use mac::{app_menus, menu_defaults};
#[cfg(windows)]
use windows as system;

use std::sync::Arc;

/// What a press on the sign itself is called, where that does not open the menu.
pub const OPENED: &str = "opened";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Chat,
    Even,
    Works,
    Paused,
    /// Something waits for the person, or does not go on.
    Troubled,
}

/// One line of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// It is pressed, and heard by its name.
    Does(&'static str, String),
    Apart,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub sign: Sign,
    /// None uses the product mark, including while the organization's picture is on its way.
    pub mark: Option<Mark>,
    /// The client can show a richer view in place of the tooltip.
    pub preview: bool,
    /// What a resting pointer says.
    pub words: String,
    pub lines: Vec<Line>,
}

/// Is told the name of what was pressed, on a thread of the system's.
pub type Heard = Arc<dyn Fn(&'static str) + Send + Sync>;

#[cfg(windows)]
pub use windows::show_window;

/// It is there for as long as it is held.
pub struct Tray {
    system: system::Tray,
    shown: Shown,
}

impl Tray {
    /// On the main thread. `name` is the client's.
    pub fn new(name: &str, shown: Shown, heard: Heard) -> Option<Self> {
        let system = system::Tray::new(name, &shown, heard)?;
        Some(Self { system, shown })
    }
    /// The notification icon on its monitor, in fractions of the display's width and height.
    #[cfg(windows)]
    pub fn anchor(&self) -> Option<(u64, f32, f32)> {
        self.system.anchor()
    }
    /// Shows something else, on the main thread. What is shown already is not drawn again.
    pub fn show(&mut self, shown: Shown) {
        if self.shown != shown {
            self.system.show(&shown);
            self.shown = shown;
        }
    }
}
