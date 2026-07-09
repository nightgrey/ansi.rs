//! The shared text layout engine: the single source of truth for how element
//! text is segmented into graphemes, measured, line-broken, and positioned.
//!
//! Both layout measurement ([`measure::measure_text`], called under taffy) and paint
//! ([`Document::paint`](crate::Document::paint)) run this same engine — that,
//! rather than any cache coherence protocol, is what guarantees measure and
//! paint can never disagree about where a line breaks.
//!
//! Line breaking is UAX #14 via `unicode-linebreak`; grapheme segmentation is
//! UAX #29 via `unicode-segmentation`; cell widths come from `unicode-width`
//! through the one canonical [`CellWidth`].
//!
//! Whitespace policy is `pre-wrap`-like: spaces are preserved, `\n` is a hard
//! break, tabs advance to the next tab stop, and whitespace trailing a *soft*
//! wrap hangs past the edge (it renders if there is room but counts toward
//! neither the line width nor alignment).

mod text_layout;
pub use text_layout::*;
mod cell_width;
pub use cell_width::*;

mod line_builder;
pub use line_builder::*;
mod measure;
pub use measure::*;
