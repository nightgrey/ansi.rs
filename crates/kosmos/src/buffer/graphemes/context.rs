//! The two sides of grapheme storage, as `dyn`-compatible traits.
//!
//! Splitting read from write means a paint pass can take `&dyn
//! GraphemeContext` and provably not grow the arena, while the recording pass
//! takes `&mut dyn GraphemeContextMut`.
//!
//! # Where the logic lives
//!
//! Each trait declares the smallest set of *primitives* an implementor must
//! supply — [`get`](GraphemeContext::get) / [`len`](GraphemeContext::len) and
//! [`intern`](GraphemeContextMut::intern) — and defines everything else on top
//! of them as provided methods. So the inline-or-intern policy in
//! [`try_insert`](GraphemeContextMut::try_insert) is written once and every
//! context obeys it; [`Arena`]'s inherent methods are thin forwards that add
//! generics the traits can't carry without losing `dyn` compatibility.

use super::arena::Slot;
use crate::{Arena, Cluster, Grapheme, GraphemeError, Source};

/// Read side: resolve handles to text.
///
/// `dyn`-compatible — no generic methods, no `Self: Sized`.
pub trait GraphemeContext {
    /// Resolve a handle to its text.
    ///
    /// Works for **both** kinds of handle: an extended one borrows from the
    /// context, an inline one materialises its scalar into the returned
    /// [`Cluster`]. Only a dangling extended slot yields `None`.
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>>;

    /// [`get`](Self::get) with a fallback for unresolvable handles.
    fn get_or<'a>(&'a self, grapheme: Grapheme, default: impl Into<Cluster<'a>>) -> Cluster<'a> {
        self.get(grapheme).unwrap_or_else(|| default.into())
    }
    /// `true` when this context can resolve `grapheme`.
    fn contains(&self, grapheme: Grapheme) -> bool {
        self.get(grapheme).is_some()
    }

    /// Number of interned clusters. Inline graphemes aren't counted — they
    /// aren't stored.
    fn len(&self) -> usize;

    /// `true` when nothing is interned. Says nothing about inline handles.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Write side: turn text into handles.
pub trait GraphemeContextMut: GraphemeContext {
    /// Turn a source into a handle, using the arena only if it must.
    ///
    /// Single-scalar sources come back **inline** — untouched arena, no
    /// allocation. Everything else is interned, deduplicated against what's
    /// already stored.
    fn try_insert(&mut self, cluster: impl Source) -> Result<Grapheme, GraphemeError>;
}

impl GraphemeContext for Arena {
    #[inline]
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>> {
        Arena::get(self, grapheme)
    }

    #[inline]
    fn len(&self) -> usize {
        Arena::len(self)
    }
}

impl GraphemeContextMut for Arena {
    /// The dispatch, and **only** the dispatch.
    ///
    /// Nearly every source is a single scalar and resolves inline without
    /// touching the arena, so this must be small enough to inline into the
    /// caller. With the interning body inlined here too it was not: writing a
    /// row of ASCII called a large monomorphised function per cluster that did
    /// nothing but return, which cost about 1ns a cell — 20% of
    /// `DrawingContext::text`. Hence the outlined [`Arena::intern_cluster`].
    #[inline]
    fn try_insert(&mut self, source: impl Source) -> Result<Grapheme, GraphemeError> {
        match source.try_inline() {
            Ok(grapheme) => Ok(grapheme),
            Err(GraphemeError::AllocationRequested { len }) => self.intern_cluster(source, len),
            error => error,
        }
    }
}

impl Arena {
    /// Intern a cluster that could not be inlined.
    ///
    /// `#[cold]`, and the attribute is load-bearing rather than decorative — all
    /// three options were measured against a 120-column ASCII `set_line`, where
    /// this branch never runs at all:
    ///
    /// | on `intern_cluster` | `set_line_ascii_120` |
    /// |---|---|
    /// | `#[cold]` | **497ns** |
    /// | nothing | 526ns |
    /// | `#[inline(never)]` | 559ns |
    ///
    /// `#[inline(never)]` is the worst of the three: forbidding the inline makes
    /// the caller set up a real call it almost never takes, spilling the source
    /// to the stack to do it. `#[cold]` instead tells the optimiser the branch is
    /// unlikely and lets it lay the code out accordingly, which is the actual
    /// intent.
    #[cold]
    fn intern_cluster(
        &mut self,
        source: impl Source,
        len: usize,
    ) -> Result<Grapheme, GraphemeError> {
        if len > Self::MAX_LEN {
            return Err(GraphemeError::AllocationTooLarge { len });
        }

        let cluster = source.as_cluster();
        let str = cluster.as_str();
        let hash = Arena::hash(str);

        // Dedup first, and return the slot's *stored* handle: classification is
        // the expensive part (~29ns for a ZWJ family, against ~12ns for the
        // hash and compare), and a hit already knows the answer. Every repaint
        // re-interns the same clusters, so this is the steady-state path.
        // Resolving to a handle before mutating also ends the borrow of
        // `self.index` before `self.slots` is touched.
        if let Some(candidates) = self.index.get(&hash)
            && let Some(handle) = candidates
                .iter()
                .find(|&&slot| self.lookup(slot) == Some(str))
                .and_then(|&slot| self.slots.get(slot as usize))
                .map(|slot| slot.handle)
        {
            return Ok(handle);
        }

        let slot = match u32::try_from(self.slots.len()) {
            Ok(slot) if (slot as usize) < Self::MAX_SLOTS => slot,
            _ => return Err(GraphemeError::ArenaOverflow),
        };
        let start = match u32::try_from(self.inner.len()) {
            Ok(start) => start,
            Err(_) => return Err(GraphemeError::ArenaOverflow),
        };

        // Only a miss pays for classification.
        let (width, class) = source.classify();
        let handle = Grapheme::from_extended_raw_parts(slot, width, class);

        self.inner.extend_from_slice(str.as_bytes());
        self.slots.push(Slot {
            start,
            end: self.inner.len() as u32,
            handle,
        });
        self.index.entry(hash).or_default().push(slot);

        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_through_dyn() {
        let mut arena = Arena::new();
        let ctx: &mut Arena = &mut arena;

        let inline = ctx.try_insert("A").unwrap();
        let extended = ctx.try_insert("👨\u{200D}👩").unwrap();

        assert!(inline.is_inline());
        assert!(extended.is_extended());

        let ctx = &arena;
        assert_eq!(ctx.get(inline).unwrap(), "A");
        assert_eq!(ctx.get(extended).unwrap(), "👨\u{200D}👩");
        assert_eq!(ctx.len(), 1, "only the extended cluster is stored");
    }

    #[test]
    fn inline() {
        let mut arena = Arena::new();
        let g = arena.try_insert("A").unwrap();
        assert!(g.is_inline());
        assert_eq!(arena.get(g).unwrap(), "A");
    }

    #[test]
    fn a_dangling_slot_does_not_resolve() {
        let arena = Arena::new();
        let bogus = Grapheme::from_extended_raw_parts(7, 1, crate::GraphemeClass::Text);
        assert_eq!(arena.get(bogus), None);
        assert!(!arena.contains(bogus));
        assert_eq!(arena.get_or(bogus, "?"), "?");
    }
}
