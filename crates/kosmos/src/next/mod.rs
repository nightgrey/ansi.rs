//! The next-generation frame pipeline.
//!
//! > **Mode is policy. Geometry is the solved result.**
//!
//! ```text
//! Program ──► Renderer ──► Presenter ──► Encoder ──► tty
//! control     compose       diff         bytes
//! ```
//!
//! Each stage reads the same solved [`Geometry`], passed by reference every
//! frame, and keeps only its own belief about the terminal. `Screen` is
//! branched on in exactly two places, both named: [`Geometry::compute`] /
//! [`Geometry::spacing`] for layout, and [`Anchor`] for addressing.
//!
//! See `README.md` for the design record.
//!
//! Reachable as `kosmos::next::*` while it is built out; the crate root still
//! re-exports the current pipeline.
mod app;
mod double_buffer;
pub mod renderer;
mod screen;

#[cfg(test)]
mod tests;

pub use app::*;
pub use double_buffer::*;
pub use renderer::*;
pub use screen::*;
