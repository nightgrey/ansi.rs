//! # [`Class`]
//!
//! The single authority on a grapheme's display width and [`Category`]
//!
//! # How it works
//!
//! `table.rs` evaluates the policy for all of `U+0000..=U+10FFFF` against
//! `icu_properties` and emits a two-stage table (deduplicated blocks). At run
//! time a scalar is one table read (Latin-1: one read from a flat array). There
//! is no ICU data, `LazyLock`, guard or prefilter on the hot path, and nothing
//! left to drift: the tests re-derive every code point from the ICU properties.
mod category;
mod class;
mod classification;
pub use category::*;
pub use class::*;
pub use classification::*;
mod table {
    include!(concat!(env!("OUT_DIR"), "/table.rs"));
}
