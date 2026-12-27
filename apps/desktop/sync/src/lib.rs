//! The sync folder: files of Drive as ordinary files on this computer, kept the same on both sides.
//!
//! `decide.rs` holds the rules, pure and with a table of every combination. `tree.rs` looks at the synced folder,
//! `view.rs` at Drive, `known.rs` keeps what both last agreed on; `plan.rs` makes acts of the three. `act.rs`
//! and `moves.rs` carry them out, `carry.rs` moves the bytes, `settle.rs` puts them in place and `mend.rs` clears up
//! after a break. `versions.rs` has the versions that do not have the name: copies after a conflict, and what a newer
//! one took the place of. `folder.rs` is the synced folder itself, and `first.rs` says beforehand what a first sync will do.
//! `stand.rs` has the files whose bytes are only in Drive, `placeholder.rs` those of Windows' own, and `opening.rs` gets
//! their bytes for a program that opens one.
//! `ignore.rs` holds the person's rules for what stays out, `sums.rs` what of a changed file is new, and `pace.rs` how
//! fast it goes. `nearby.rs` takes files from the person's and colleagues' computers in the same network.
//! `engine.rs` holds it together without a thread or a clock of its own; `run.rs` gives it both, and `watch.rs` ears.
//!
//! What touches the computer's files is behind `files::Files`, and what asks Drive behind `remote::Remote`.

mod act;
pub mod carry;
pub mod decide;
pub mod disk;
pub mod drive;
#[cfg(target_os = "linux")]
mod emblems;
pub mod engine;
pub mod files;
pub mod first;
pub mod folder;
pub mod ignore;
pub mod known;
pub mod link;
mod mend;
mod moves;
pub mod names;
pub mod nearby;
pub mod opening;
pub mod pace;
#[cfg(windows)]
pub mod placeholder;
pub mod plan;
pub mod remote;
pub mod report;
pub mod run;
mod settle;
pub mod stand;
pub mod sums;
#[cfg(feature = "testing")]
pub mod testing;
pub mod tree;
pub mod versions;
pub mod view;
mod watch;
