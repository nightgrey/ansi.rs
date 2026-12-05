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
#![feature(str_as_str)]
#![feature(control_flow_into_value)]
#![feature(duration_millis_float)]
#![feature(slice_iter_mut_as_mut_slice)]
#![feature(range_into_bounds)]
extern crate core;

mod compositor;
pub use compositor::*;

mod document;
pub use document::*;

mod renderer;
pub use renderer::*;

// The cell grid: `Buffer` and its slices.
mod buffer;
pub use buffer::*;

// Immediate-mode layout tree: `Mono` and the element wrappers.
mod layout_style;
pub mod mono;
pub use layout_style::*;
