//! Compact grapheme storage — a `u32` handle, an arena, and the seams between.
//!
//! # The handle
//!
//! Terminal framebuffers hold millions of cells, and each cell's visible
//! character should be as small as possible while still covering the whole
//! Unicode repertoire. [`Grapheme`] is 4 bytes with width and class packed into
//! tag bits:
//!
//! - **Inline** — a single Unicode scalar, stored directly in the payload. No
//!   allocation, no indirection, no context needed to resolve it.
//! - **Extended** — a multi-scalar cluster (ZWJ emoji, combining marks, complex
//!   scripts) interned in an [`Arena`] and referenced by slot.
//!
//! Because width and class live in the handle, [`Grapheme::display_width`] and
//! [`Grapheme::category`] are inherent, `const`, infallible and context-free — so
//! layout, diffing, damage and compositing are pure `u32` work. The arena is
//! needed at exactly two boundaries: interning on the way in, [`Cluster`]
//! resolution on the way out.
//!
//! # Types
//!
//! | Type | Role |
//! |---|---|
//! | [`Grapheme`] | The 4-byte handle: inline scalar or arena slot. |
//! | [`GraphemeCategory`] | What a grapheme is — text, whitespace, control, … |
//! | [`Arena`] | Append-only interner for extended clusters. |
//! | [`Cluster`] | Resolved text: borrowed from an arena or materialised. |
//! | [`Source`] / [`Sources`] | Exactly one grapheme, and a run of them. |
//! | [`Sources`] | A run of them: text, containers, iterators, one source. |
//! | [`Graphemes`] | Sources in, handles out, carrying the context. |
//! | [`GraphemeContext`] / [`GraphemeContextMut`] | `dyn`-safe read / write sides. |
//! | [`GraphemeError`] | Insertion and resolution failures. |
//!
//! # The two seams
//!
//! Minting *one* grapheme goes through [`Source`] — pass a `char`, `&str`,
//! `String`, [`Cluster`] or an existing [`Grapheme`] anywhere one is wanted —
//! or explicitly through [`Grapheme::try_extended`] when you hold a context.
//!
//! Minting *many* goes through [`Sources`] and its
//! [`into_graphemes`](Sources::graphemes), or explicitly through
//! [`Graphemes::extended`]. Because a [`Graphemes`] carries its own context,
//! consumers take sources and **no separate arena parameter**:
//!
//! ```
//! use kosmos::{Arena, Buffer, Graphemes};
//!
//! let mut buffer = Buffer::new(20, 2);
//! let mut arena = Arena::new();
//!
//! buffer.line(0, "no arena needed", None);
//! buffer.line(1, Graphemes::extended("family: 👨\u{200D}👩\u{200D}👧", &mut arena), None);
//! ```
//!
//! # Example
//!
//! Derived helpers (`get_or`, `contains`, `is_empty`) live on
//! [`GraphemeContext`] rather than on [`Arena`], so they have exactly one
//! implementation — bring the trait into scope the way you would `io::Read`.
//!
//! ```
//! use kosmos::{Arena, GraphemeCategory, GraphemeContext};
//!
//! let mut arena = Arena::new();
//!
//! // A single scalar never touches the arena.
//! let wide = arena.insert('中');
//! assert!(wide.is_inline());
//! assert_eq!(wide.display_width(), 2);
//! assert!(arena.is_empty());
//!
//! // A ZWJ sequence interns, and classifies as wide emoji.
//! let family = arena.insert("👨\u{200D}👩\u{200D}👧");
//! assert!(family.is_extended());
//! assert_eq!(family.category(), GraphemeCategory::Emoji);
//!
//! // Resolution is uniform across both.
//! assert_eq!(arena.get(wide).unwrap(), "中");
//! assert_eq!(arena.get(family).unwrap(), "👨\u{200D}👩\u{200D}👧");
//! ```

mod arena;
mod class;
mod classifier;
mod cluster;
mod error;
mod grapheme;
mod inline;
mod sources;

pub use arena::*;
pub use class::*;
pub use classifier::*;
pub use cluster::*;
pub use error::*;
pub use grapheme::*;
pub use inline::*;
pub use sources::*;
