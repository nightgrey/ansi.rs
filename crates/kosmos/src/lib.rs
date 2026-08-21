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
#![feature(slice_get_slice)]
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
extern crate core;

pub mod next;

mod buffer;
pub use buffer::*;

mod document;
pub use document::*;

mod style;
pub use style::*;

// The old pipeline — superseded by `next`; deleted once its encoder features
// are ported (see ROADMAP.md Phase 3).
mod rendering;

mod layout;
pub mod symbols;

pub use symbols::*;

pub use layout::*;

mod drawing;
pub use drawing::*;
