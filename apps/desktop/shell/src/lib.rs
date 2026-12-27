//! The client once someone is signed in: the bar over the window, the apps on the left, what is open beside them,
//! search, notifications and settings. It knows the apps only as the list it is given.

use gpui::AppContext;
use ows_ui::inside::{self, Inside};

mod account;
pub mod announce;
mod computer;
mod feedback;
mod notices;
pub mod report;
mod search;
mod settings;
mod setup;
mod shell;
#[cfg(feature = "testing")]
pub mod testing;
pub mod updates;

pub use computer::keeps_running;
pub use settings::arrived;
pub use setup::{Offered, Setup};
pub use shell::{Appearance, Begin, Ended, Shell};

/// The keys of the shell and its search.
pub fn keys(cx: &mut gpui::App) {
    shell::keys(cx);
    search::keys(cx);
    ows_ui::apart::keys(cx);
}

/// Adds the shell's texts, and what it draws inside an app. Called once, before a window opens.
pub fn init() {
    inside::add(Inside {
        app: "notifications",
        id: settings::told::NAME,
        page: |_, cx| Box::new(cx.new(settings::told::Told::new)),
    });
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shells_texts() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("account.rs"),
                include_str!("announce.rs"),
                include_str!("computer.rs"),
                include_str!("feedback.rs"),
                include_str!("notices.rs"),
                include_str!("report.rs"),
                include_str!("search.rs"),
                include_str!("search/ask.rs"),
                include_str!("search/ask/lists.rs"),
                include_str!("search/chips.rs"),
                include_str!("search/draw.rs"),
                include_str!("search/faces.rs"),
                include_str!("search/filters.rs"),
                include_str!("search/known.rs"),
                include_str!("search/looking.rs"),
                include_str!("search/own.rs"),
                include_str!("search/room.rs"),
                include_str!("search/scope.rs"),
                include_str!("search/shown.rs"),
                include_str!("search/ways.rs"),
                include_str!("settings.rs"),
                include_str!("settings/list.rs"),
                include_str!("settings/look.rs"),
                include_str!("settings/profile.rs"),
                include_str!("settings/region.rs"),
                include_str!("settings/told.rs"),
                include_str!("shell.rs"),
                include_str!("shell/rail.rs"),
                include_str!("updates.rs"),
            ],
            &["shell."],
        );
    }
}
