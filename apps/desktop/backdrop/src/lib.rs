//! What stands behind a person in the picture of their camera: their own room out of focus, colours, or a picture.
//!
//! - It has no window, no camera and no call. [`Stage`] takes the pictures of a camera and hands on others, and
//!   [`Effects`] is what the person chose and how it goes.
//! - The rules are those of the page (`modules/meet/client/call/background.ts`), and so is the network that finds the
//!   person. While an effect is on and it is not known where the person is, a dark ground is handed on and never the
//!   room as it is.
//! - It has no dependencies: the network is read and run in `model`.

mod budget;
mod course;
mod effects;
mod finish;
mod mix;
pub mod model;
mod picture;
mod stage;

pub use effects::{Effects, Listening, State};
pub use finish::{Finish, Touch};
pub use mix::Behind;
pub use picture::{Canvas, Picture, Plane, Sample};
pub use stage::{Eye, Open, Outlet, Stage, eye};
