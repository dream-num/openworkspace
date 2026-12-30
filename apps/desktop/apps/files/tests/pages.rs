//! Files of a running workspace in the app, in real windows that nobody sees:
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-files --test pages`. Without them it does nothing. A word after `--`
//! names the one part to run.

/// Only a Mac's window can be walked through without the screen, the keyboard or the focus of whoever is there.
#[cfg(target_os = "macos")]
#[path = "pages/bars.rs"]
mod bars;
#[cfg(target_os = "macos")]
#[path = "pages/chosen.rs"]
mod chosen;
#[cfg(target_os = "macos")]
#[path = "pages/frame.rs"]
mod frame;
#[cfg(target_os = "macos")]
#[path = "pages/hands.rs"]
mod hands;
#[cfg(target_os = "macos")]
#[path = "pages/linked.rs"]
mod linked;
#[cfg(target_os = "macos")]
#[path = "pages/offline.rs"]
mod offline;
#[cfg(target_os = "macos")]
#[path = "pages/walk.rs"]
mod walk;

fn main() {
    #[cfg(target_os = "macos")]
    walk::main();
}
