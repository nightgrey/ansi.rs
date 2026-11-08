//! The next-generation frame pipeline.
//!
//! > **Mode is policy. Geometry is the solved result.**
//!
//! ```text
//! Program ──► Renderer ──► Presenter ──► Encoder ──► tty
//! control     compose       diff         bytes
//! ```
//!
//! Each stage reads the same solved [`Viewport`], passed by reference every
//! frame, and keeps only its own belief about the terminal. [`ViewportMode`] is
//! branched on in exactly two places, both named: [`Viewport::compute`] /
//! [`Viewport::available`] for layout, and [`crate::Anchor`] for addressing.
//!
//! See `README.md` for the design record, and the crate root for the
//! vocabulary every stage shares.

mod content;
mod context;
mod runtime;
mod viewport;

pub use content::*;
pub use context::*;
pub use runtime::*;
pub use viewport::*;
