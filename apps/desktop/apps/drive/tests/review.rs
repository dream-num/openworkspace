//! A request read and decided, in a real window that nobody sees:
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_OTHER=… cargo test -p ows-drive --test review`. Without them it does nothing.

/// Only a Mac's window can be walked through without the screen, the keyboard or the focus of whoever is there.
#[cfg(target_os = "macos")]
#[path = "review/walk.rs"]
mod walk;

fn main() {
    #[cfg(target_os = "macos")]
    walk::main();
}
