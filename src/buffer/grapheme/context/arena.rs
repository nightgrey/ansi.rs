use std::collections::BTreeMap;
use std::fmt;

use super::super::{
    ClassExt, Glyph, Grapheme, GraphemeContext, GraphemeContextMut, GraphemeError, GraphemeSource,
};
use crate::GraphemeSources;
use smallvec::SmallVec;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// The interning table for clusters that do not fit in a [`Grapheme`].
///
/// # Append-only
///
/// An earlier design had a free list. Dedup plus free implies refcounting — one
/// holder releasing a shared cluster dangles every other holder's handle — and
/// there are no spare bits in a glyph for a generation counter, so the ABA hole
/// could not be closed. The deciding argument was propagation cost: refcounts
/// mean every cell overwrite, everywhere, forever, must release what it
/// replaced.
///
/// Append-only drops all of it. Growth is bounded by *cluster diversity*, not
/// text volume — a terminal session plateaus within seconds at tens of KiB.
/// [`clear`](Self::clear) is the pressure valve for the rare case that doesn't.
///
/// # Interning
///
/// Equal clusters yield equal handles, so a repaint cannot grow the arena and
/// handle equality is text equality — which is what lets cell diffing compare
/// `u32`s instead of strings.
///
/// # Two seams, one table
///
/// [`GraphemeContextMut`] writes, [`GraphemeContext`] reads. The inherent methods on this type are
/// the ones to call — [`insert`](Self::insert) for the paint path,
/// [`text`](Self::get) for resolution — and the trait impls at the bottom exist
/// so a `&mut dyn Intern` / `&dyn Lookup` can be handed to code that should not
/// know about arenas. There is one implementation of each rule, behind both
/// spellings.
///
/// # One arena per renderer
///
/// A handle carries no provenance (there are no spare bits), so a handle minted
/// by one arena must not be resolved against another. [`insert`](Self::insert)
/// checks that in debug builds.
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeContext};
/// let mut arena = Arena::new();
///
/// // A scalar never spends a slot.
/// assert_eq!(arena.insert("中"), Grapheme::from('中'));
/// assert!(arena.is_empty());
///
/// // A cluster does, once.
/// let a = arena.insert("👨\u{200D}👩");
/// let b = arena.insert("👨\u{200D}👩");
/// assert_eq!(a, b);
/// assert_eq!(arena.len(), 1, "a repaint must not grow the arena");
/// assert_eq!(arena.get(a).unwrap(), "👨\u{200D}👩");
/// ```
#[derive(Default, Clone, PartialEq)]
pub struct Arena {
    /// Cluster bytes, concatenated. Contiguous and append-only — no headers,
    /// no holes.
    inner: Vec<u8>,

    /// One entry per slot, indexed by a handle's payload.
    slots: Vec<Slot>,

    /// Cluster hash -> candidate slots. `SmallVec` absorbs collisions without a
    /// heap allocation in the overwhelmingly common case of none.
    ///
    /// A `HashMap` with an identity hasher was measured and rejected: real
    /// sessions intern a *handful* of distinct clusters, where one `BTreeMap`
    /// node is a single cache line, while the hash-table probe plus its
    /// `BuildHasher` plumbing costs ~4–5ns more per dedup hit.
    index: BTreeMap<u64, SmallVec<u32, 4>>,
}

/// What the arena stores per interned cluster.
///
/// The `handle` is the answer [`GraphemeContextMut::intern`] returns, cached rather than
/// recomputed: re-minting it means reclassifying the cluster, and classifying a
/// ZWJ family costs ~29ns — most of a dedup hit's total. Since every repaint
/// re-interns the same clusters, that reclassification was the steady-state cost
/// of drawing emoji. It is redundant as well as slow, because the width and
/// class it derives are exactly what the stored handle's tag bits already hold.
///
/// Keeping it in the same entry as the span (rather than a parallel `Vec`) means
/// the byte-compare that confirms a hit and the handle it returns share a cache
/// line, and there is no second length to keep in step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Slot {
    /// Start offset into [`Arena::inner`].
    start: u32,
    /// End offset into [`Arena::inner`]. Since `inner` is contiguous this is
    /// derivable from the next entry's start, which would save 4 bytes a slot —
    /// not worth the edge case at a few thousand clusters.
    end: u32,
    /// The handle minted for this cluster.
    handle: Grapheme,
}

impl Arena {
    /// Maximum number of distinct clusters — the addressable range of the
    /// 26-bit payload in an interned [`Grapheme`], i.e. slots `0..CAPACITY`.
    pub const CAPACITY: usize = Grapheme::PAYLOAD_MASK as usize + 1;
    /// Longest cluster the arena will store, in bytes.
    ///
    /// This is the ZWJ-bomb guard: a legitimate family emoji is 25 bytes and a
    /// long Devanagari cluster well under 100, but a synthesised sequence of
    /// combining marks is unbounded. Rejecting is better than interning a
    /// megabyte behind a handle that can never be freed.
    pub const MAX_CLUSTER_BYTES: usize = 256;

    /// Create a new, empty arena.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inner: Vec::new(),
            slots: Vec::new(),
            index: BTreeMap::new(),
        }
    }

    /// Create an arena with room for `capacity` bytes of cluster text.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: Vec::with_capacity(capacity),
            // Clusters average well over one byte, so sizing `slots` by byte
            // capacity would over-allocate badly. Let it grow.
            ..Self::new()
        }
    }

    /// Resolve a glyph to its text.
    ///
    /// Works for **both** kinds of glyph — scalar ones materialise their scalar,
    /// interned ones borrow from the arena. `None` means the glyph is an
    /// interned slot this arena doesn't have.
    #[inline]
    #[must_use]
    pub fn get(&self, glyph: Grapheme) -> Option<Glyph<'_>> {
        match glyph.slot() {
            Some(slot) => self.get_impl(slot).map(Glyph::from_str),
            None => glyph.glyph(),
        }
    }

    /// [`text`](Self::get) with a fallback for handles that do not resolve.
    #[inline]
    pub fn get_or<'a>(&'a self, glyph: Grapheme, default: &'a str) -> Glyph<'a> {
        self.get(glyph).unwrap_or_else(|| Glyph::from_str(default))
    }

    /// `true` when the glyph resolves here.
    #[inline]
    #[must_use]
    pub fn contains(&self, glyph: Grapheme) -> bool {
        self.get(glyph).is_some()
    }

    /// Number of distinct clusters stored.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.slots.len()
    }

    /// `true` when nothing is interned. Says nothing about scalar glyphs.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Turn a source into a glyph, using the arena only if it must.
    ///
    /// Scalar sources come back **without touching the arena** — no allocation,
    /// no probe. Everything else is interned and deduplicated. A cluster the
    /// arena will not take becomes [`Grapheme::REPLACEMENT`], which keeps a row's
    /// columns aligned; use [`GraphemeContextMut::intern`] to see the error.
    ///
    /// # Panics
    ///
    /// In debug builds, if a passed-in handle belongs to a *different* arena.
    /// Handles carry no provenance, so this is a debug-only check.
    #[inline]
    pub fn insert(&mut self, source: impl GraphemeSource) -> Grapheme {
        if let Some(glyph) = source.grapheme() {
            debug_assert!(
                glyph.is_scalar() || self.contains(glyph),
                "arena: inserting a grapheme stored by a different arena ({glyph:?})"
            );
            return glyph;
        }
        self.try_intern(source).unwrap_or(Grapheme::REPLACEMENT)
    }

    /// Bytes of memory held by the cluster text, its span table and the index.
    ///
    /// Not a precise allocator figure — a size estimate for logging and tests.
    #[inline]
    #[must_use]
    pub fn count(&self) -> usize {
        self.inner.len()
            + self.slots.len() * size_of::<Slot>()
            + self.index.len() * size_of::<(u64, SmallVec<u32, 4>)>()
    }

    /// Drop every interned cluster.
    ///
    /// **Invalidates every interned handle in existence.** Only safe once no
    /// buffer holds one — after a full invalidate, typically. Scalar glyphs are
    /// unaffected; they store no arena state.
    pub fn clear(&mut self) {
        self.inner.clear();
        self.slots.clear();
        self.index.clear();
    }

    /// Every interned cluster, in insertion order. For snapshots, persistence,
    /// and debugging.
    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        (0..self.slots.len() as u32).filter_map(|slot| self.get_impl(slot))
    }

    /// Raw slot lookup — the one place a [`Slot`]'s span is decoded.
    #[inline]
    pub(crate) fn get_impl(&self, slot: u32) -> Option<&str> {
        let Some(&Slot { start, end, .. }) = self.slots.get(slot as usize) else {
            return None;
        };
        // SAFETY: `inner` is only ever extended with `str` bytes, and `slots`
        // only ever records the boundaries of one such extension, so every span
        // is a whole valid UTF-8 string.
        Some(unsafe { std::str::from_utf8_unchecked(&self.inner[start as usize..end as usize]) })
    }

    /// Inline `FxHash`. Deterministic across runs and builds, which
    /// `DefaultHasher` only *happens* to be — std documents its output as
    /// unspecified, so relying on it for anything persisted is a latent break.
    ///
    /// Clusters are capped at [`MAX_CLUSTER_BYTES`](Self::MAX_CLUSTER_BYTES), so
    /// this is a bounded number of rounds.
    pub(crate) fn hash(source: &str) -> u64 {
        const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;
        let mut h: u64 = 0;
        let bytes = source.as_bytes();
        let (chunks, rem) = bytes.as_chunks::<8>();

        for chunk in chunks {
            h = (h.rotate_left(5) ^ u64::from_le_bytes(*chunk)).wrapping_mul(SEED);
        }

        if !rem.is_empty() {
            let mut tail = [0u8; 8];
            tail[..rem.len()].copy_from_slice(rem);
            h = (h.rotate_left(5) ^ u64::from_le_bytes(tail)).wrapping_mul(SEED);
        }

        // Fold in the length so trailing-zero tails can't collide with a shorter
        // cluster that happens to share a prefix.
        h ^ (bytes.len() as u64).wrapping_mul(SEED)
    }
}

impl fmt::Debug for Arena {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Arena")
            .field("len", &self.len())
            .field("memory_used", &self.count())
            .finish()
    }
}

impl GraphemeContextMut for Arena {
    /// The interning body, and **only** the interning body.
    ///
    /// `#[cold]` is measured, not decorative. Nearly every source is a single
    /// scalar that never gets here, and keeping this out of line is what lets
    /// the scalar-or-intern dispatch in [`GraphemeContextMut::insert`] inline into its
    /// callers: against a 120-column ASCII row write, `#[cold]` cost 497ns, no
    /// attribute 526ns, and `#[inline(never)]` 559ns — forbidding the inline is
    /// the *worst* option, since the caller then sets up a real call it almost
    /// never takes.
    #[cold]
    fn intern(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError> {
        debug_assert!(
            UnicodeSegmentation::graphemes(cluster, true).count() <= 1,
            "arena: expected at most one grapheme cluster, got: {}",
            UnicodeSegmentation::graphemes(cluster, true).count()
        );
        let len = cluster.len();
        if len > Self::MAX_CLUSTER_BYTES {
            return Err(GraphemeError::TooLong { len });
        }

        // Single-scalar text must never consume a slot, whoever asked. The
        // handle for "中" has to be the same `u32` whether it arrived here or
        // was inlined upstream, because handle equality is how cell diffing
        // decides two cells hold the same glyph. A scalar is at most four bytes,
        // so a longer cluster cannot be one and skips the check entirely.
        if len <= Grapheme::MAX_INLINE_BYTES
            && let Ok(scalar) = Grapheme::try_from(cluster)
        {
            return Ok(scalar);
        }

        let hash = Self::hash(cluster);

        // Dedup first, and return the slot's *stored* handle: classification is
        // the expensive part (~29ns for a ZWJ family, against ~12ns for the
        // hash and compare), and a hit already knows the answer. Every repaint
        // re-interns the same clusters, so this is the steady-state path.
        // Resolving to a handle before mutating also ends the borrow of
        // `self.index` before `self.slots` is touched.
        if let Some(candidates) = self.index.get(&hash)
            && let Some(handle) = candidates
                .iter()
                .find(|&&slot| self.get_impl(slot) == Some(cluster))
                .and_then(|&slot| self.slots.get(slot as usize))
                .map(|slot| slot.handle)
        {
            return Ok(handle);
        }

        let slot = match u32::try_from(self.slots.len()) {
            Ok(slot) if (slot as usize) < Self::CAPACITY => slot,
            _ => return Err(GraphemeError::Full),
        };
        let Ok(start) = u32::try_from(self.inner.len()) else {
            return Err(GraphemeError::Full);
        };

        // Only a miss pays for classification.
        let metrics = cluster.classify();
        let handle = Grapheme::from_extended_raw_parts(slot, metrics);

        self.inner.extend_from_slice(cluster.as_bytes());
        self.slots.push(Slot {
            start,
            end: self.inner.len() as u32,
            handle,
        });
        self.index.entry(hash).or_default().push(slot);

        Ok(handle)
    }
}

impl GraphemeContext for Arena {
    #[inline]
    fn get(&self, glyph: Grapheme) -> Option<Glyph<'_>> {
        Self::get(self, glyph)
    }

    #[inline]
    fn len(&self) -> usize {
        Self::len(self)
    }

    #[inline]
    fn is_empty(&self) -> bool {
        Self::is_empty(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧\u{200D}👦";

    #[test]
    fn new_arena_is_empty() {
        let arena = Arena::new();
        assert!(arena.is_empty());
        assert_eq!(arena.len(), 0);
        assert_eq!(arena.count(), 0);
    }

    #[test]
    fn insert_and_resolve() {
        let mut arena = Arena::new();
        let g = arena.intern(FAMILY).unwrap();
        assert!(g.is_stored());
        assert_eq!(arena.get(g).unwrap(), FAMILY);
        assert_eq!(arena.len(), 1);
        assert!(arena.count() > FAMILY.len());
    }

    #[test]
    fn single_scalars_never_reach_the_arena() {
        let mut arena = Arena::new();
        for s in ["a", "中", "🎉", " "] {
            let g = arena.insert(s);
            assert!(g.is_scalar(), "{s:?}");
            assert_eq!(arena.get(g).unwrap(), s);
        }
        assert!(arena.is_empty(), "arena must be untouched");
    }

    #[test]
    fn insert_accepts_every_source_shape() {
        let mut arena = Arena::new();
        let from_char = arena.insert('中');
        let from_str = arena.insert("中");
        let from_string = arena.insert(String::from("中"));
        let round_trip = arena.insert(from_char);
        assert_eq!(from_char, from_str);
        assert_eq!(from_char, from_string);
        assert_eq!(from_char, round_trip);
    }

    #[test]
    fn equal_clusters_intern_to_equal_handles() {
        let mut arena = Arena::new();
        let a = arena.insert(FAMILY);
        let b = arena.insert(FAMILY);
        assert_eq!(a, b);
        assert_eq!(arena.len(), 1, "a repaint must not grow the arena");
    }

    #[test]
    fn insert_multiple() {
        let mut arena = Arena::new();
        let entries = ["e\u{0301}", "👍\u{1F3FD}", FAMILY];
        let handles: Vec<_> = entries.iter().map(|s| arena.insert(s)).collect();
        for (&h, &expected) in handles.iter().zip(entries.iter()) {
            assert_eq!(arena.get(h).unwrap(), expected);
        }
        assert_eq!(arena.len(), entries.len());
        assert_eq!(arena.iter().collect::<Vec<_>>(), entries);
    }

    #[test]
    fn oversized_clusters_are_rejected() {
        let mut arena = Arena::new();
        let bomb: String = std::iter::repeat_n('\u{0301}', Arena::MAX_CLUSTER_BYTES).collect();
        assert_eq!(
            arena.intern(bomb.as_str()),
            Err(GraphemeError::TooLong { len: bomb.len() })
        );
        assert!(arena.is_empty());
    }

    #[test]
    fn interned_width_matches_the_scalar_width() {
        // The invariant the classifier exists to hold: a single scalar must
        // classify the same whether it went scalar or through the arena.
        let mut arena = Arena::new();
        for s in ["a", "中", "🎉"] {
            let scalar = arena.insert(s);
            let interned = arena.intern(s).unwrap();
            assert_eq!(scalar.display_width(), interned.display_width(), "{s:?}");
            assert_eq!(scalar.category(), interned.category(), "{s:?}");
        }
    }

    #[test]
    fn clear_drops_everything() {
        let mut arena = Arena::new();
        let g = arena.insert(FAMILY);
        arena.clear();
        assert!(arena.is_empty());
        assert_eq!(arena.get(g), None, "interned handles dangle after clear");
        // Re-interning starts from slot 0 again.
        assert_eq!(arena.insert(FAMILY), g);
    }

    #[test]
    fn width_accepts_glyphs_and_raw_sources() {
        let mut arena = Arena::new();
        assert_eq!(arena.insert(FAMILY).display_width(), 2);
        assert_eq!(arena.insert('中').display_width(), 2);
        assert_eq!(arena.insert('a').display_width(), 1);
    }

    #[test]
    fn iter_yields_clusters_in_insertion_order() {
        let mut arena = Arena::new();
        arena.insert("e\u{0301}");
        arena.insert(FAMILY);
        assert_eq!(arena.iter().collect::<Vec<_>>(), ["e\u{0301}", FAMILY]);
    }
}
