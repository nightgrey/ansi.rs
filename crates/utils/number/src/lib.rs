#![feature(more_float_constants)]
#![feature(const_trait_impl)]
#![feature(const_ops)]
#![feature(const_convert)]
#![feature(const_cmp)]
#![feature(const_default)]
#![feature(integer_cast_extras)]
#![feature(const_option_ops)]
#![feature(const_destruct)]
#![feature(const_closures)]
#![feature(convert_float_to_int)]
#![feature(integer_casts)]
#![feature(const_result_trait_fn)]
#![feature(const_result_unwrap_unchecked)]
pub mod consts;
mod conversion;
pub mod float;
pub mod integer;
pub mod number;
pub mod ops;

pub use consts::*;
pub use conversion::*;
pub use float::*;
pub use integer::*;
pub use number::*;
pub use ops::*;
