//! The text layer: grapheme clusters, the four-byte glyphs that stand in for
//! them, and the arena that interns the ones that do not fit.
//!
//! Everything between a `&str` and a [`Cell`](crate::Cell) lives here.
//!
//! The design record — the decisions behind this shape, the invariants, and the
//! measurements that explain the odd-looking code — is
//! [`notes/grapheme.md`](https://github.com/nightgrey/ansi.rs/blob/dev/notes/grapheme.md).
//!
//! # The pipeline
//!
//! ```text
//!   &str ──► Clusters ──┐
//!   char / u8 ──────────┼──► Source ──► Glyphs ──► Glyph (u32) ──► Cell
//!   Glyph ──────────────┤                            │
//!   Vec / iter ─────────┘                            ▼
//!                                          Intern / Lookup (Arena)
//!                                                      ▼
//!                                                Grapheme<'_> ──► bytes
//! ```
//!
//! A [`Source`] is "one grapheme, in whatever form you have it"; [`Sources`] is
//! a run of them. [`Graphemes`] mints one handle per source, optionally carrying an
//! [`GraphemeContextMut`] context with it — which is why the painting APIs take `impl
//! Sources` and never a separate arena parameter.
//!
//! # Vocabulary
//!
//! | Noun | Type | Size | Role |
//! |---|---|---|---|
//! | glyph | [`Grapheme`] | 4 B | what a cell stores; carries width and class in its tag bits |
//! | grapheme | [`Glyph`] | 16 B | the resolved text of one cluster |
//! | class | [`Category`] | 1 B | what a glyph *is* — text, emoji, whitespace, control, … |
//! | metrics | [`Class`] | 2 B | a width and a class, as one value |
//! | one input | [`Source`] | — | the single-symbol seam |
//! | many inputs | [`Sources`] | — | the text-run seam |
//! | intern table | [`Arena`] | — | deduplicates multi-scalar clusters |
//! | read / write seam | [`GraphemeContext`] / [`GraphemeContextMut`] | — | the two halves of resolution |
//!
//! The words are the ones the rest of the ecosystem uses: a *grapheme (cluster)*
//! is the text, and a *glyph* is the thing drawn in a cell. That is why the
//! handle is not called a grapheme — it is not one.
//!
//! # Three doors
//!
//! | You have | You want | Call |
//! |---|---|---|
//! | a `char` | a glyph | [`Grapheme::from`] |
//! | a `&str`, maybe one scalar | a glyph or `None` | [`Grapheme::try_from`] |
//! | any source, no arena | a glyph, exact or panic | [`Grapheme::new`] |
//! | any source + arena | a glyph or [`InternError`] | [`GraphemeContextMut::store`] |
//! | many sources | glyphs, best-effort | [`Sources::graphemes`] |
//! | many sources + arena | glyphs, interned | [`Sources::with_arena`] |
//! | many sources | glyphs or errors | [`Sources::try_graphemes`] |
//! | a cell | its text | [`GraphemeContext::get`] |
//! | a glyph, no arena | inline text or `None` | [`Grapheme::glyph`] |
//!
//! # Invariants
//!
//! - **Glyph equality is text equality.** Equal clusters mint equal handles, or cell diffing
//!   compares unequal `u32`s for the same glyph. That is why a scalar never spends an arena slot,
//!   whoever asks.
//! - **Width and class are frozen at mint time.** They live in the handle's tag bits; changing
//!   [`category`] means rebuilding every arena and buffer.
//! - **A glyph carries no arena provenance.** A handle minted by one arena must be resolved against
//!   that arena. (There is no spare bit to record it; [`Arena::insert`] checks in debug builds.)
//! - **The text layer does not validate segmentation.** `Grapheme::whole("ab")` says "these two
//!   scalars are one glyph" and the crate believes it. Use [`Segmentation`] when boundaries matter.

mod category;
mod context;
mod source;
pub mod iter;

pub use category::*;
pub use iter::*;
pub use context::*;
pub use source::*;
