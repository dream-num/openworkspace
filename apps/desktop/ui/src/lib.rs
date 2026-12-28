//! What every app of the desktop client is drawn with and works through: colors, texts, times, parts, and the
//! workspace itself. An app is a crate that depends on this one and on no other app.

pub mod annotator;
pub mod announce;
pub mod apart;
pub mod assets;
pub mod beside;
pub mod board;
pub mod capture;
pub mod cards;
pub mod cells;
pub mod checkbox;
pub mod cited;
pub mod clear;
pub mod collect;
pub mod cut;
pub mod desk;
pub mod drafts;
pub mod drive;
pub mod edge;
pub mod enter;
pub mod fields;
pub mod files;
pub mod form;
pub mod formatted;
pub mod frame;
pub mod inside;
pub mod kind;
pub mod lists;
pub mod loading;
pub mod look;
pub mod markdown;
pub mod marks;
pub mod mention;
pub mod money;
pub mod offer;
pub mod palette;
pub mod pane;
pub mod parts;
pub mod passage;
pub mod pen;
pub mod people;
pub mod pick;
pub mod picture;
pub mod pieces;
pub mod place;
pub mod program;
pub mod prose;
pub mod quiet;
pub mod radio;
pub mod records;
pub mod report;
pub mod route;
pub mod said;
pub mod setup;
pub mod share;
pub mod start;
pub mod switch;
pub mod telephone;
pub mod texts;
pub mod tip;
#[cfg(feature = "testing")]
pub mod tour;
pub mod voice;
pub mod when;
pub mod who;
pub mod work;
pub mod workspace;

pub use look::{Look, MEDIUM, Paints};
pub use ows_client::{CallError, api::Answer};
pub use parts::{Named, Off};
pub use route::Route;
pub use texts::Language;
pub use when::When;
pub use workspace::{
    Calls, Entry, Loaded, News, Page, SettingsPart, Words, Workspace, open, open_link, speak,
};
