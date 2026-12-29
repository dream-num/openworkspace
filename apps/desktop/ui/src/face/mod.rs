//! The agents' faces, drawn and moved by the client itself (decision 0061 and `DESIGN.md`).
//!
//! The page has them of Open Bot Avatar, which is written for a browser. Its shapes come here as data out of
//! `scripts/desktop-faces.ts`, and how they move is its code in Rust. `tests.rs` holds each frame to the package's.

mod animator;
mod color;
mod eyes;
mod frame;
mod living;
mod motion;
mod ribbons;
mod shapes;
#[cfg(test)]
mod tests;

pub(crate) use living::{Living, Moves};
pub use motion::State;
