//! # Geometric primitives
//!
//! Provides common operations and properties that are useful for working with geometric shapes.
//!
//! ## General
//! - [`Rect`] - Minimum and maximum points forming a rectangular area.
//! - [`Point`] - `x` (horizontal) and `y` (vertical) screen-space coordinates.
//! - [`Size`] - Width and height.
//!
//! ## Additional
//! - [`Edges`] - For paddings, margins, etc.
//! - [`Sides`] - For axis-specific dimensions.
//!
//! ## Index
//! - [`Row`] - A vertical position.
//! - [`Column`] - A horizontal position.
//! - [`Position`] - `row` (vertical) and `col` (horizontal) index coordinates.
//!
//! ## Traits
//! - [`Location`] - An (x, y) coordinate with getters, setters, and a `from_xy` constructor.
//! - [`Bounded`] - A geometry with a half-open `[min, max)` bounding rectangle.

#![feature(const_clone)]
#![feature(const_default)]
#![feature(const_cmp)]
#![feature(derive_const)]
#![feature(const_trait_impl)]
#![feature(const_ops)]
#![feature(const_destruct)]
#![feature(const_convert)]
#![feature(const_try)]
#![feature(const_bool)]
#![feature(const_option_ops)]
#![feature(step_trait)]
#![feature(const_closures)]

#![feature(const_result_trait_fn)]
mod geometry;
mod index;
mod macros;
pub mod prelude;
mod traits;
mod ops;

pub use geometry::*;
pub use index::*;
pub use traits::*;
pub use ops::*;
