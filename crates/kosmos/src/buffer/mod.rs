//! Terminal framebuffer — the 2D cell grid that backs every rendered frame.
//!
//! # Architecture
//!
//! The buffer subsystem is organised around a flat, row-major `Vec<Cell>` with
//! grid-aware indexing, styled text-writing primitives, and an efficient on-disk
//! representation for grapheme clusters.
//!
//! ## Core types
//!
//! | Type | Role |
//! |---|---|
//! | [`Buffer`] | Owned 2D cell grid; derefs to `Vec<Cell>` for slice-based access. |
//! | [`Cell`]   | A single grid cell: grapheme, display width, and [`Style`]. |
//! | [`Grapheme`] | 4-byte niche-packed handle: inline UTF-8 or arena slot. |
//! | [`Arena`] | Arena for extended grapheme clusters (>4 bytes). |
//! | [`Cells`] | Row-writing helpers and cell iteration. |
//!
//! ## Indexing
//!
//! The buffer accepts many index types — `usize`, [`Point`], [`PointLike`],
//! [`Row`], and all `std::ops::Range` variants — via a layered trait system:
//!
//! - [`BufferIndex`] — the foundation: converts an index into a [`SliceIndex`]
//!   for `[]` access.
//! - [`BufferIndexMany`] — extends single-cell indices to return `&[Cell]`
//!   slices.
//! - [`BufferIndexExt`] — geometry queries: `x()`, `y()`, `len()`, `within()`,
//!   conversions to `Point` and `Range<usize>`.
//! - [`BufferIndexIter`] — turns any index into a cell iterator, handling
//!   out-of-bounds gracefully with empty iterators.
//!
//! ## Grapheme lifecycle
//!
//! A single Unicode **scalar** is stored directly inside [`Grapheme`] — zero
//! allocation, zero indirection. Multi-scalar clusters (ZWJ emoji, combining
//! marks, complex scripts) are interned in an [`Arena`], which is append-only:
//! equal clusters yield equal handles, so a repaint cannot grow it.
//!
//! Note the unit. *Inline is not "≤4 UTF-8 bytes"* — the payload holds a
//! scalar, so `"中"` (3 bytes) is inline while `"e\u{0301}"` (also 3 bytes, but
//! two scalars) interns. See [`graphemes`] for why the handle is packed that
//! way.
//!
//! # Example
//!
//! ```
//! use ansi::Style;
//! use kosmos::{Arena, Buffer, Graphemes};
//!
//! let mut arena = Arena::new();
//! let mut buf = Buffer::new(80, 24);
//!
//! // The arena rides in with the text, so writing takes no extra parameter.
//! buf.set_line(0, Graphemes::extended("Hello, 世界!", &mut arena), Some(Style::None));
//! ```

mod buffer;
pub use buffer::*;

mod cell;
pub use cell::*;

mod cells;
pub use cells::*;

mod graphemes;
pub use graphemes::*;

pub mod index;
pub use index::*;

mod procedural;
pub use procedural::*;

pub mod diff;
pub use diff::*;

mod debug;
pub use debug::*;
mod damage;

pub use damage::*;
