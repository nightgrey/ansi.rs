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

pub mod consts;
pub mod float;
pub mod integer;
pub mod number;
pub mod ops;
mod conversion;

pub use consts::*;
pub use float::*;
pub use integer::*;
pub use number::*;
pub use ops::*;
pub use conversion::*;