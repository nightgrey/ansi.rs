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
extern crate core;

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
