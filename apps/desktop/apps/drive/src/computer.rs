//! Drive's files on this computer: the place that chooses the folder and what is kept in it, and says how things stand,
//! what waits, what the person has to decide and what did not go. The engine is the crate `ows-sync`.

mod activity;
mod begin;
mod choose;
mod folder;
mod here;
mod kept;
mod on;
mod open;
mod settings;
mod trouble;
mod view;

pub use folder::{Folder, Means, Stands, begin};
pub(crate) use here::Here;
pub use open::open_file;
pub use trouble::stands;
pub(crate) use view::{At, SetsUp};
pub use view::{Begun, SyncFolder};
