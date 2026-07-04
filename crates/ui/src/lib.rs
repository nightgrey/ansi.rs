#![feature(derive_const)]
#![feature(const_trait_impl)]
#![feature(const_cmp)]
#![feature(const_convert)]
#![feature(const_option_ops)]
#![feature(slice_index_methods)]
#![feature(iter_intersperse)]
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
extern crate core;

pub mod buffer;
pub mod presenter;

pub use buffer::*;
