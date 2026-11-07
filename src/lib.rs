#![feature(derive_const)]
#![feature(const_trait_impl)]
#![feature(const_cmp)]
#![feature(const_convert)]
#![feature(const_option_ops)]
#![feature(slice_index_methods)]
#![feature(iter_intersperse)]
#![feature(pattern)]
#![feature(exact_size_is_empty)]
#![feature(slice_range)]
#![feature(const_ops)]
#![feature(const_default)]
#![feature(const_heap)]
#![feature(const_index)]
#![feature(const_try)]
#![feature(bound_copied)]
#![feature(const_clone)]
#![feature(int_roundings)]
#![feature(str_internals)]
#![feature(const_range)]
#![feature(ascii_char_variants)]
#![feature(ascii_char)]
#![feature(const_destruct)]
#![feature(const_iter)]
#![feature(const_result_trait_fn)]
#![feature(iter_collect_into)]
#![feature(once_cell_get_mut)]
#![feature(const_closures)]
#![feature(reentrant_lock)]
//! A terminal UI toolkit built around a solved frame geometry and one paint
//! path.
//!
//! # The pipeline
//!
//! ```text
//! Content ──► Renderer ──► Presenter ──► Encoder ──► tty
//! measure     compose       diff          bytes
//! ```
//!
//! Every stage reads the same solved [`ViewportState`] and keeps only its own belief
//! about the terminal. [`ViewportMode`] is branched on in exactly two places:
//! the layout solve ([`ViewportState::spacing`]) and addressing ([`Anchor`]).
//!
//! # Vocabulary
//!
//! One concept, one name, one owner:
//!
//! | Concept | Type | Owns |
//! |---|---|---|
//! | cells | [`Buffer`] | the flat `Cell` grid |
//! | glyph store | [`Arena`] | interned extended clusters |
//! | paint target | [`BufferSurface`] | `&mut Buffer` + `&mut Arena` |
//! | drawing state | [`Painter`] | clip, origin, style |
//! | retained content | [`Document`] | the element tree |
//! | frame driver | [`App`] | `Delta<Viewport>`, session, the stages |
//! | compose | [`Renderer`] | arena + back buffer |
//! | diff | [`Presenter`] | front buffer + span scratch |
//! | bytes | [`Encoder`] | out, pen, anchor |
//!
//! [`Painter`] is the immediate-mode API over a `Surface`; [`Document`] is the
//! retained-mode `Content`. Both paint through the same `Surface`, so clipping
//! and damage have exactly one implementation.
extern crate core;

// Frame driver: `App`, `Viewport`, `Content`.
mod app;
pub use app::*;

// Retained content: `Document`, `Element`, layout and style.
mod document;
pub use document::*;

// The frame pipeline: `Renderer`, `Presenter`, `Encoder`, `Surface`, `Painter`.
mod renderer;
pub use renderer::*;

// Cells and their grid.
mod cell;
pub use cell::*;

// Glyph storage: `Grapheme`, `Arena`, resolution.
mod grapheme;
pub use grapheme::*;

// The cell grid: `Buffer` and its slices.
mod buffer;
pub use buffer::*;

// Immediate-mode layout tree: `Mono` and the element wrappers.
pub mod mono;

// Line, block and shade symbols: borders, rules, gradients.
pub mod symbols;
