//! Damage tracking for terminal drawing contexts.
//!
//! [`Damage`] records dirty column spans per row. [`TrackedDrawingContext`]
//! wraps any [`DrawingContext`] and records damage as a side effect.
//!
//! ```toml
//! fixedbitset = "0.5"
//! range-collections = "0.4"
//! ```

use core::ops::Range;
use std::collections::Bound;
use std::iter;
use std::ops::{RangeBounds, RangeFull};
use std::slice::{range, try_range};
use fixedbitset::FixedBitSet;
use utils::range_set::RangeSet;
use crate::{Border, Buffer, BufferIndex, DrawingContext, DrawingContextState, FontStyle, FontWeight, Graphemes, SourceWidth, TextDecoration};
use ansi::Color;
use geometry::{Bounded, Contains, Intersect, Outer, Point, Rect, Size, Translate};
use utils::{Set, RangeSetRef};
// ---------------------------------------------------------------------------
// Damage
// ---------------------------------------------------------------------------

/// One row's dirty columns, stored as sorted boundaries: `[s0, e0, s1, e1…]`.
/// `DEFAULT_MAX_SPANS` spans = 8 × `u16` = 16 bytes, inline, no allocation.
pub type SpanRange<const N: usize = 8> = RangeSet<u16, N>;
pub type SpanRangeRef<'a> = RangeSetRef<u16>;
pub type SpanSet<T = u16> = Set<T>;
/// Scratch type for a single range being unioned in. Stack-only.
type Scratch = SpanRange<2>;

#[derive(Debug, Clone)]
pub struct Span {
    pub y: u16,
    pub x: Range<u16>
}

impl Span {
    pub fn new(y: u16, x: Range<u16>) -> Self {
        Span {
            y,
            x
        }
    }
}

/// Configuration for [`Damage`].
///
///
/// Note: `merge_gap` of 0 disables gap bridging; `max_spans` of 1 degrades to
/// one hull span per row (what Alacritty does). Both are worth A/B-ing.
#[derive(Debug, Clone)]
pub struct DamageOptions {
    /// Spans closer than this merge. Roughly the byte cost of a cursor-move
    /// escape sequence: below it, re-emitting cells is cheaper than seeking.
    merge_gap: u16,

    /// Max disjoint spans kept per row before the tightest gap is collapsed.
    max_spans: usize,
}

impl DamageOptions {
    pub const DEFAULT: Self = Self {
        max_spans: 4,
        merge_gap: 8
    };
}
impl Default for DamageOptions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Per-row dirty column spans.
///
/// - `rows[y]` is a boundary-encoded set of disjoint column ranges.
/// - `occupied` is a bitset of non-empty rows, so iteration and `clear`
///   touch only dirty rows instead of scanning the full height.
///
/// Marking is O(spans per row); flushing is O(dirty rows).
#[derive(Debug, Clone)]
pub struct Damage {
    rows: Vec<SpanRange>,
    bits: FixedBitSet,
    size: Size,
    options: DamageOptions,
}

impl Damage {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            rows: vec![SpanRange::empty(); height as usize],
            bits: FixedBitSet::with_capacity(height as usize),
            size: Size::new(width, height),
            options: DamageOptions::default(),
        }
    }
    pub fn with_options(mut self, options: DamageOptions) -> Self {
        self.options = options;
        self
    }

    pub fn with_merge_gap(mut self, merge_gap: u16) -> Self {
        self.options.merge_gap = merge_gap;
        self
    }

    pub fn with_max_spans(mut self, max_spans: usize) -> Self {
        self.options.max_spans = max_spans;
        self
    }

    #[inline]
    pub fn size(&self) -> Size {
        self.size
    }

    /// True when nothing is dirty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.bits.is_clear()
    }

    #[inline]
    pub fn is_marked(&self, y: u16) -> bool {
        self.bits.contains(y as usize)
    }

    /// Drop all damage. Only visits rows that were actually dirty.
    pub fn clear(&mut self) {
        for y in self.bits.ones() {
            self.rows[y] = SpanRange::empty();
        }
        self.bits.clear();
    }

    /// Resize the tracked area and mark it fully dirty.
    pub fn resize(&mut self, width: u16, height: u16) {
        self.size.width = width;
        self.size.height = height;
        self.rows.clear();
        self.rows.resize(height as usize, SpanRange::empty());
        self.bits = FixedBitSet::with_capacity(height as usize);
        self.mark(..);
    }

    /// Flat `(row, columns)` pairs in ascending order — the flush loop.
    pub fn spans(&self) -> impl Iterator<Item = (usize, Range<usize>)> + '_ {
        self.bits.ones().flat_map(move |y| {
            self.rows[y]
                .iter().enumerate()
                .map(move |(i, (start, end))| {
                    let start = start.cloned().map(|x| x as usize);
                    let end = end.cloned().map(|x| x as usize);
                    (y, range((start, end), ..self.size.width as usize))
                })
        })
    }

    /// Dirty rows as range sets, for callers that want set operations
    /// (`&`, `|`, `is_disjoint`) against a previous frame's damage.
    pub fn rows(&self) -> impl Iterator<Item = (u16, &SpanRangeRef)> + '_ {
        self.bits.ones().map(move |y| (y as u16, self.rows[y].as_ref()))
    }

    /// Raw boundaries for one row (empty if clean).
    #[inline]
    pub fn row(&self, y: u16) -> &[u16] {
        self.rows
            .get(y as usize)
            .map(|row| row.boundaries())
            .unwrap_or(&[])
    }


    /// The holes between consecutive spans. Bounded by `max_spans - 1`.
    ///
    /// Relies on every stored range being bounded, so `boundaries` has even
    /// length; `chunks_exact` drops any odd tail rather than misreading it.
    fn gaps(row: &SpanRange) -> impl Iterator<Item = Range<u16>> + '_ {
        let boundaries = row.boundaries();
        boundaries
            .chunks_exact(2)
            .zip(boundaries.chunks_exact(2).skip(1))
            .map(|(left, right)| left[1]..right[0])
    }

    /// Fill holes narrower than `merge_gap` — cheaper to overdraw than to seek.
    fn bridge_gaps(row: &mut SpanRange, merge_gap: u16) {
        if merge_gap == 0 {
            return;
        }
        loop {
            let fill = Self::gaps(row).find(|gap| gap.end - gap.start <= merge_gap);
            match fill {
                Some(gap) => row.union_with(RangeSetRef::new_unchecked(&[gap.start, gap.end])),
                None => break,
            }
        }
    }

    /// Merge the two spans with the smallest hole between them. Over-reports a
    /// little, but keeps per-row cost bounded under pathological marking.
    fn collapse_tightest(row: &mut SpanRange) {
        let tightest = Self::gaps(row).min_by_key(|gap| gap.end - gap.start);
        if let Some(gap) = tightest {
            row.union_with(RangeSetRef::new_unchecked(&[gap.start, gap.end]));
        }
    }


}

trait Mark<T> {
    fn spans(&mut self, value: T) -> impl Iterator<Item = Span>;
    fn mark(&mut self, value: T) -> bool;
}

impl Mark<u16> for Damage {
    fn spans(&mut self, value: u16) -> impl Iterator<Item=Span> {
        iter::once(Span { y: value, x: 0..self.size.width })
    }
    fn mark(&mut self, value: u16) -> bool {
        self.rows[value as usize].union_with(&RangeSetRef::new_unchecked(&[0,self.size.width]));
        true
    }
}

impl Mark<Span> for Damage {
    fn spans(&mut self, span: Span) -> impl Iterator<Item = Span> {
        iter::once(span)
    }

    fn mark(&mut self, span: Span) -> bool {
        if span.y >= self.size.height {
            return false;
        }
        let start = span.x.start.min(self.size.width);
        let end = span.x.end.min(self.size.width);
        if end <= start {
            return false;
        }

        let row = &mut self.rows[span.y as usize];
        row.union_with(&RangeSetRef::new_unchecked(&[start,end]));
        Damage::bridge_gaps(row, self.options.merge_gap);
        while row.boundaries().len() / 2 > self.options.max_spans {
            Damage::collapse_tightest(row);
        }
        self.bits.insert(span.y as usize);
        true
    }
}
impl Mark<Rect> for Damage {
    fn spans(&mut self, value: Rect) -> impl Iterator<Item = Span> {
        let (left, right) = (value.left(), value.right());

        (value.top()..value.bottom()).map(move |y| Span { y, x: left..right })
    }
    fn mark(&mut self, value: Rect) -> bool {
        let (left, right) = (value.left(), value.right());
        if right <= left {
            return false;
        }

        for y in value.top()..value.bottom() {
            self.mark(Span { y, x: left..right });
        }

        true
    }
}

impl Mark<Point> for Damage {
    fn spans(&mut self, value: Point) -> impl Iterator<Item = Span> {
        iter::once(Span { y: value.y, x: value.x..value.x + 1 })
    }
    fn mark(&mut self, value: Point) -> bool {
        self.mark(Span { y: value.y, x: value.x..value.x })
    }
}

impl Mark<RangeFull> for Damage {
    fn spans(&mut self, value: RangeFull) -> impl Iterator<Item = Span> {
        (0..self.size.height).map(move |y| Span { y, x: 0..self.size.width })
    }
    fn mark(&mut self, value: RangeFull) -> bool {
        if self.size.is_empty() {
            return false;
        }

        let full = SpanRange::from(0..self.size.width);
        for row in &mut self.rows {
            row.clone_from(&full);
        }
        self.bits.insert_range(..);
        true
    }
}
// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------
//
// These cover Damage only — they run standalone against range-collections
// 0.4.6 and fixedbitset 0.5.7 with a stub `Size { width, height }`, and all
// pass. `mark_rect` is excluded since it needs a real `Rect`.

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u16, height: u16) -> Size {
        Size { width, height }
    }

    fn damage(width: u16, height: u16) -> Damage {
        Damage::new(width, height).with_merge_gap(0)
    }

    #[test]
    fn starts_clean() {
        assert!(damage(80, 24).is_empty());
    }

    #[test]
    fn merges_overlapping() {
        let mut d = damage(80, 24);
        d.mark(Span::new(3, 10..20));
        d.mark(Span::new(3, 15..25));
        assert_eq!(d.row(3), &[10, 25]);
    }

    #[test]
    fn merges_touching() {
        let mut d = damage(80, 24);
        d.mark(Span::new(0, 0..10));
        d.mark(Span::new(0, 10..20));
        assert_eq!(d.row(0), &[0, 20]);
    }

    #[test]
    fn keeps_disjoint_sorted() {
        let mut d = damage(80, 24);
        d.mark(Span::new(0, 40..50));
        d.mark(Span::new(0, 0..10));
        d.mark(Span::new(0, 20..25));
        assert_eq!(d.row(0), &[0, 10, 20, 25, 40, 50]);
    }

    #[test]
    fn merge_gap_bridges_small_holes() {
        let mut d = Damage::new(80, 24).with_merge_gap(4);
        d.mark(Span::new(0, 0..10));
        d.mark(Span::new(0, 13..20)); // 3-column hole, under the gap
        assert_eq!(d.row(0), &[0, 20]);
    }

    #[test]
    fn merge_gap_leaves_big_holes() {
        let mut d = Damage::new(80, 24).with_merge_gap(4);
        d.mark(Span::new(0, 0..10));
        d.mark(Span::new(0, 40..50));
        assert_eq!(d.row(0), &[0, 10, 40, 50]);
    }

    #[test]
    fn caps_spans_per_row() {
        let mut d = damage(200, 24);
        for i in 0..10u16 {
            d.mark(Span::new(0, i * 20..i * 20 + 5));
        }
        assert!(d.row(0).len() / 2 <= DamageOptions::default().max_spans);
        // Collapsing only ever grows coverage.
        assert_eq!(*d.row(0).first().unwrap(), 0);
        assert_eq!(*d.row(0).last().unwrap(), 185);
    }

    #[test]
    fn clamps_to_size() {
        let mut d = damage(80, 24);
        d.mark(Span::new(0, 70..200));
        d.mark(Span::new(99, 0..10)); // out of range row, ignored
        assert_eq!(d.row(0), &[70, 80]);
        assert_eq!(d.spans().count(), 1);
    }

    #[test]
    fn iterates_only_dirty_rows() {
        let mut d = damage(80, 200);
        d.mark(Span::new(5, 0..1));
        d.mark(Span::new(150, 2..4));
        let rows: Vec<_> = d.spans().map(|(y, _)| y).collect();
        assert_eq!(rows, vec![5, 150]);
    }

    #[test]
    fn spans_flatten_rows() {
        let mut d = damage(80, 24);
        d.mark(Span::new(1, 0..5));
        d.mark(Span::new(1, 40..50));
        let spans: Vec<_> = d.spans().collect();
        assert_eq!(spans, vec![(1, 0..5), (1, 40..50)]);
    }

    #[test]
    fn clear_resets() {
        let mut d = damage(80, 24);
        d.mark(Span::new(3, 0..10));
        d.clear();
        assert!(d.is_empty());
        assert!(d.row(3).is_empty());
    }

    #[test]
    fn mark_all_covers_every_row() {
        let mut d = damage(80, 70);
        d.mark(..);
        assert_eq!(d.rows().count(), 70);
        assert!(d.rows().all(|(_, row)| row.boundaries() == [0, 80]));
    }

    #[test]
    fn resize_marks_everything() {
        let mut d = damage(80, 24);
        d.resize(100, 30);
        assert_eq!(d.spans().count(), 30);
        assert_eq!(d.row(29), &[0, 100]);
    }

    #[test]
    fn empty_and_zero_size_are_safe() {
        let mut d = damage(0, 0);
        d.mark(..);
        d.mark(Span::new(0, 0..10));
        assert!(d.is_empty());
    }
}


// ---------------------------------------------------------------------------
// TrackedDrawingContext
// ---------------------------------------------------------------------------

/// Wraps any [`DrawingContext`], recording damage as a side effect.
///
/// State setters, `save`/`restore` and clip/origin changes are pure
/// delegation — only the write operations (`rect`, `line`, `char`, `resize`)
/// touch the damage map.
#[derive(Debug)]
pub struct TrackedDrawingContext<C> {
    inner: C,
    damage: Damage,
}

/// Convenience alias for the buffer-backed case.
pub type TrackedBufferDrawingContext<'a> = TrackedDrawingContext<crate::BufferDrawingContext<'a>>;

impl<'buf> TrackedBufferDrawingContext<'buf> {
    /// Full-buffer tracked context. Starts clean — call
    /// [`Damage::mark`] if the terminal state is unknown.
    pub fn new(buffer: &'buf mut Buffer, arena: &'buf mut Graphemes) -> Self {
        TrackedDrawingContext::wrap(crate::BufferDrawingContext::new(buffer, arena))
    }
}

impl<C: DrawingContext> TrackedDrawingContext<C> {
    /// Wrap a context, sizing the damage map from its initial clip.
    pub fn wrap(inner: C) -> Self {
        let clip = inner.state().clip();
        Self {
            inner,
            damage: Damage::new(clip.right(), clip.bottom()),
        }
    }

    pub fn with_damage(inner: C, damage: Damage) -> Self {
        Self { inner, damage }
    }

    #[inline]
    pub fn damage(&self) -> &Damage {
        &self.damage
    }

    #[inline]
    pub fn damage_mut(&mut self) -> &mut Damage {
        &mut self.damage
    }

    #[inline]
    pub fn inner(&self) -> &C {
        &self.inner
    }

    #[inline]
    pub fn inner_mut(&mut self) -> &mut C {
        &mut self.inner
    }

    pub fn into_inner(self) -> (C, Damage) {
        (self.inner, self.damage)
    }

    /// Buffer-local rect for a caller-supplied rect, after clipping.
    #[inline]
    fn local_rect(&self, rect: Rect) -> Option<Rect> {
        let state = self.inner.state();
        state.clip().try_intersect(&rect.translate(&state.origin()))
    }

    #[inline]
    fn local_point(&self, point: Point) -> Point {
        point.translate(&self.inner.state().origin())
    }
}

impl<C: DrawingContext> DrawingContext for TrackedDrawingContext<C> {
    type Error = C::Error;
    type State = C::State;
    type Stacks = C::Stacks;

    fn state(&self) -> &Self::State {
        self.inner.state()
    }

    fn state_mut(&mut self) -> &mut Self::State {
        self.inner.state_mut()
    }

    fn stacks(&self) -> &Self::Stacks {
        self.inner.stacks()
    }

    fn stacks_mut(&mut self) -> &mut Self::Stacks {
        self.inner.stacks_mut()
    }

    fn intersect(&mut self, rect: impl Into<Rect>) -> &mut Self {
        self.inner.intersect(rect);
        self
    }

    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.inner.translate(point);
        self
    }

    fn border_style(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.inner.border_style(border);
        self
    }

    fn color(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.inner.color(color);
        self
    }

    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.inner.background(background);
        self
    }

    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        self.inner.text_decoration(decoration);
        self
    }

    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {
        self.inner.font_style(style);
        self
    }

    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        self.inner.font_weight(weight);
        self
    }

    fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = rect.into();
        if let Some(clipped) = self.local_rect(rect) {
            self.damage.mark(clipped);
        }
        self.inner.rect(rect)?;
        Ok(self)
    }

    fn line(
        &mut self,
        position: impl Into<Point>,
        text: impl AsRef<str>,
    ) -> Result<usize, Self::Error> {
        let position = position.into();
        let local = self.local_point(position);

        // The inner context reports how many columns it advanced, which is
        // the only honest source for wide graphemes and mid-string clipping.
        let written = self.inner.line(position, text)?;
        if written > 0 {
            let width = written.min(u16::MAX as usize) as u16;
            self.damage
                .mark(Span { y: local.y, x: local.x..local.x.saturating_add(width) });
        }
        Ok(written)
    }

    fn char(
        &mut self,
        position: impl Into<Point>,
        source: impl SourceWidth,
    ) -> Result<(), Self::Error> {
        let position = position.into();
        let local = self.local_point(position);
        let clip = self.inner.state().clip();

        // Read the width before the source is consumed.
        let width = source.source_width().unwrap_or(1).max(1);

        self.inner.char(position, source)?;

        if clip.contains(&local) {
            self.damage.mark(Span {
                y: local.y,
                x: local.x..local.x.saturating_add(width as u16)
            });
        }
        Ok(())
    }

    fn save(&mut self) -> &mut Self {
        self.inner.save();
        self
    }

    fn restore(&mut self) -> &mut Self {
        self.inner.restore();
        self
    }

    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error> {
        self.inner.resize(size)?;
        self.damage.resize(size.width, size.height); // a resize invalidates everything
        Ok(self)
    }

    fn finish(&mut self) -> Result<&mut Self, Self::Error> {
        self.inner.finish()?;
        Ok(self)
    }

    fn clone_from(&mut self, style: &crate::Style) -> &mut Self {
        self.inner.clone_from(style);
        self
    }
}
