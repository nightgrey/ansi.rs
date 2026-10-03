//! The next-generation frame pipeline.
//!
//! > **Mode is policy. Geometry is the solved result.**
//!
//! ```text
//! Program ──► Renderer ──► Presenter ──► Encoder ──► tty
//! control     compose       diff         bytes
//! ```
//!
//! Each stage reads the same solved [`Screen`], passed by reference every
//! frame, and keeps only its own belief about the terminal. `Screen` is
//! branched on in exactly two places, both named: [`Screen::compute`] /
//! [`Screen::spacing`] for layout, and [`Anchor`] for addressing.
//!
//! See `README.md` for the design record.
//!
//! Reachable as `kosmos::next::*` while it is built out; the crate root still
//! re-exports the current pipeline.

mod app;
mod screen;

pub use app::*;

pub use screen::*;

pub mod content;
mod contexts;

pub use content::*;
pub use contexts::*;
