use super::BufferSliceIndex;
use crate::{
    Arena, Brush, BufferIndex, BufferWithin, Cell, Classification, Cluster, Context, Grapheme,
    Graphemes, IntoGraphemes, SegmentationExt, StyleBrush,
};
use core::slice;
use derive_more::{AsMut, AsRef, Deref, DerefMut, IntoIterator};
use geometry::{Bounded, Contains, Intersect, Outer, Point, Rect, Row, Size};
use std::borrow::{Borrow, BorrowMut, Cow};
use std::fmt::Write;
use std::iter::StepBy;
use std::ops::{Bound, Index, RangeBounds};
use std::slice::{Iter, IterMut, SliceIndex};
use std::{fmt, ops};
use unicode_width::UnicodeWidthStr;

/// A styled 2D grid of terminal cells — the framebuffer.
///
/// Stored as a flat, row-major `Vec<Cell>` with explicit `width` and `height`.
/// Derefs to `&[Cell]` / `&mut [Cell]` so all slice operations work directly.
///
/// # Example
///
/// ```
/// use ansi::{Color, Styled};
/// use main::{Buffer, Cell};
///
/// let mut buf = Buffer::new(10, 3);
/// buf[(0u16, 0u16)] = Cell::from('>').foreground(Color::Green);
/// buf.text(1u16.., "Hello!", None);
/// ```
#[derive(Deref, DerefMut, IntoIterator, AsRef, AsMut, Clone, PartialEq)]
pub struct Buffer {
    #[deref(forward)]
    #[deref_mut(forward)]
    #[into_iterator(owned, ref, ref_mut)]
    #[as_ref]
    #[as_mut]
    pub(crate) inner: Vec<Cell>,
    width: u16,
    height: u16,
}

impl Buffer {
    /// An empty, zero-sized buffer.
    pub const EMPTY: Self = Self {
        inner: Vec::new(),
        width: 0,
        height: 0,
    };

    /// Create a buffer filled with [`Cell::EMPTY`] cells.
    ///
    /// The backing storage is a flat `Vec<Cell>` of length `width × height`,
    /// laid out row-major. Every cell starts as a blank space with default
    /// style.
    ///
    /// # Example
    ///
    /// ```
    /// use main::Buffer;
    ///
    /// let buf = Buffer::new(80, 24);
    /// assert_eq!(buf.width(), 80);
    /// assert_eq!(buf.height(), 24);
    /// assert_eq!(buf.len(), 80 * 24);
    /// ```
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            inner: vec![Cell::EMPTY; width as usize * height as usize],
            width,
            height,
        }
    }

    /// Create a buffer from rows.
    ///
    /// The buffer is created with the explicit `width` × `height`, so lines
    /// are clipped at the row edge and rows past the end of `text` stay
    /// blank. Every line is written via [`CellsExt::write`](crate::CellsExt::write),
    /// so wide characters go through the normal path.
    pub fn from_rows<'a>(width: u16, height: u16, iter: impl IntoIterator<Item = &'a str>) -> Self {
        let mut rows = iter.into_iter();
        let mut buffer = Self::new(width, height);
        for (y, sources) in rows.enumerate() {
            unsafe {
                buffer.write_unchecked(
                    Point::new(0, y as u16),
                    sources.segment().graphemes().unwrap_or_replacement(),
                    None,
                )
            };
        }
        buffer
    }

    /// Creates a [`Buffer`] by calling `f` for each cell position, in
    /// row-major order, with the row first.
    ///
    /// # Example
    ///
    /// ```
    /// use main::{Buffer, Cell};
    ///
    /// let buf = Buffer::from_fn(10, 5, |row, col| Cell::from((b'A' + (row * 10 + col) as u8 % 26) as char));
    /// assert_eq!(buf[(0u16, 0u16)], Cell::from('A'));
    /// ```
    pub fn from_fn(width: u16, height: u16, f: impl Fn(u16, u16) -> Cell) -> Self {
        let mut inner = Vec::with_capacity(width as usize * height as usize);
        for row in 0..height {
            for col in 0..width {
                inner.push(f(row, col));
            }
        }
        Self {
            inner,
            width,
            height,
        }
    }

    /// Create a buffer from a grid of cells.
    ///
    /// Rows shorter than the widest row are padded with [`Cell::EMPTY`], so
    /// the buffer always holds exactly `width * height` cells. One item is one
    /// **column**, so a wide grapheme's continuation cell is the caller's to
    /// supply — which is what makes this the constructor for building expected
    /// buffers by hand.
    pub fn from_cells(
        iter: impl IntoIterator<
            IntoIter: ExactSizeIterator<Item = impl IntoIterator<Item = Cell>> + Clone,
        >,
    ) -> Self {
        let cells = iter.into_iter().map(|cells| cells.into_iter());
        let height = cells.len() as u16;
        let width = cells
            .clone()
            .map(|row| row.map(|cell| cell.display_width() as u16).sum())
            .max()
            .unwrap_or_default();

        Self {
            inner: Vec::from_iter(
                cells
                    .flatten()
                    .chain(std::iter::repeat(Cell::EMPTY))
                    .take(width as usize * height as usize),
            ),
            width,
            height,
        }
    }
    /// The width of the buffer in terminal columns.
    #[inline]
    #[must_use]
    pub fn width(&self) -> u16 {
        self.width
    }

    /// The height of the buffer in terminal rows.
    #[inline]
    #[must_use]
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub fn cell(&self, position: impl BufferSliceIndex<Output = Cell>) -> Option<&Cell> {
        self.get(position)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub fn cell_mut(
        &mut self,
        position: impl BufferSliceIndex<Output = Cell>,
    ) -> Option<&mut Cell> {
        self.get_mut(position)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub unsafe fn cell_unchecked(&self, position: impl BufferSliceIndex<Output = Cell>) -> &Cell {
        self.get_unchecked(position)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub unsafe fn cell_unchecked_mut(
        &mut self,
        position: impl BufferSliceIndex<Output = Cell>,
    ) -> &mut Cell {
        self.get_unchecked_mut(position)
    }

    /// Returns a grapheme.
    #[inline]
    pub fn grapheme(&self, position: impl BufferSliceIndex<Output = Cell>) -> Option<&Grapheme> {
        self.cell(position).map(|cell| &cell.grapheme)
    }

    /// Returns a mutable grapheme.
    #[inline]
    pub fn grapheme_mut(
        &mut self,
        position: impl BufferSliceIndex<Output = Cell>,
    ) -> Option<&mut Grapheme> {
        self.cell_mut(position).map(|cell| &mut cell.grapheme)
    }

    /// Returns a cluster.
    #[inline]
    pub fn cluster<'a>(
        &self,
        position: impl BufferSliceIndex<Output = Cell>,
        context: &'a impl Context,
    ) -> Option<Cluster<'a>> {
        self.get(position)
            .map(|cell| context.get(cell.grapheme))
            .flatten()
    }

    /// Returns a cluster.
    #[inline]
    pub fn cluster_or<'a>(
        &self,
        position: impl BufferSliceIndex<Output = Cell>,
        context: &'a impl Context,
        default: Cluster<'a>,
    ) -> Cluster<'a> {
        self.cluster(position, context).unwrap_or(default)
    }

    /// Returns the cell at `index`, if in bounds.
    #[inline]
    pub fn get<I: BufferSliceIndex>(&self, index: I) -> Option<&I::Output> {
        self.inner.get(index.into_slice_index(self))
    }

    /// Returns a reference to an element or subslice depending on the type of
    /// index.
    ///
    /// - If given a position, returns a reference to the element at that
    ///   position or `None` if out of bounds.
    /// - If given a range, returns the subslice corresponding to that range,
    ///   or `None` if out of bounds.
    ///
    /// # Examples
    ///
    /// ```
    /// use geometry::Point;
    /// use main::{Buffer, Cell};
    /// let v = Buffer::new(10, 10);
    /// assert_eq!(Some(&Cell::EMPTY), v.get(0usize));
    /// assert_eq!(Some(&Cell::EMPTY), v.get((0u16, 0u16)));
    /// assert_eq!(
    ///     Some(&[Cell::EMPTY, Cell::EMPTY][..]),
    ///     v.get((0u16, 0u16)..(2u16, 0u16))
    /// );
    /// assert_eq!(None, v.get(101usize));
    /// ```
    #[inline]
    pub fn get_mut<I: BufferSliceIndex>(&mut self, index: I) -> Option<&mut I::Output> {
        let index = index.into_slice_index(self);
        self.inner.get_mut(index)
    }

    /// Returns a reference to an element or subslice, without doing bounds
    /// checking.
    ///
    /// For a safe alternative see [`get`].
    ///
    /// # Safety
    ///
    /// Calling this method with an out-of-bounds index is *[undefined behavior]*
    /// even if the resulting reference is not used.
    ///
    /// You can think of this like `.get(index).unwrap_unchecked()`.  It's UB
    /// to call `.get_unchecked(len)`, even if you immediately convert to a
    /// pointer.  And it's UB to call `.get_unchecked(..len + 1)`,
    /// `.get_unchecked(..=len)`, or similar.
    ///
    /// [`get`]: slice::get
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    pub unsafe fn get_unchecked<I: BufferSliceIndex>(&self, index: I) -> &I::Output {
        self.inner.get_unchecked(index.into_slice_index(self))
    }

    /// Returns a mutable reference to an element or subslice, without doing
    /// bounds checking.
    ///
    /// For a safe alternative see [`get_mut`].
    ///
    /// # Safety
    ///
    /// Calling this method with an out-of-bounds index is *[undefined behavior]*
    /// even if the resulting reference is not used.
    ///
    /// You can think of this like `.get_mut(index).unwrap_unchecked()`.  It's
    /// UB to call `.get_unchecked_mut(len)`, even if you immediately convert
    /// to a pointer.  And it's UB to call `.get_unchecked_mut(..len + 1)`,
    /// `.get_unchecked_mut(..=len)`, or similar.
    ///
    /// [`get_mut`]: slice::get_mut
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    #[inline]
    pub unsafe fn get_unchecked_mut<I: BufferSliceIndex>(&mut self, index: I) -> &mut I::Output {
        let index = index.into_slice_index(self);
        self.inner.get_unchecked_mut(index)
    }

    /// Returns a slice of the given row.
    #[inline]
    pub fn row(&self, y: u16) -> Option<&[Cell]> {
        self.get(Row(y))
    }

    /// Returns a mutable slice of the given row.
    #[inline]
    pub fn row_mut(&mut self, y: u16) -> Option<&mut [Cell]> {
        self.get_mut(Row(y))
    }

    /// Returns a slice of the given row.
    #[inline]
    pub unsafe fn row_unchecked(&self, y: u16) -> &[Cell] {
        self.get_unchecked(Row(y))
    }

    /// Returns a mutable slice of the given row.
    #[inline]
    pub unsafe fn row_unchecked_mut(&mut self, y: u16) -> &mut [Cell] {
        self.get_unchecked_mut(Row(y))
    }

    /// Returns an iterator of the given column.
    #[inline]
    pub fn column(&self, x: u16) -> Option<StepBy<Iter<Cell>>> {
        self.get(x as usize..)
            .map(|cells| cells.iter().step_by(self.width as usize))
    }

    /// Returns a mutable iterator of the given column.
    #[inline]
    pub fn column_mut(&mut self, x: u16) -> Option<StepBy<IterMut<Cell>>> {
        let width = self.width;
        self.get_mut(x..)
            .map(|cells| cells.iter_mut().step_by(width as usize))
    }

    /// Returns an iterator of the given column.
    #[inline]
    pub unsafe fn column_unchecked(&self, x: u16) -> StepBy<Iter<Cell>> {
        self.get_unchecked(x..).iter().step_by(self.width as usize)
    }

    /// Returns an iterator of the given column.
    #[inline]
    pub unsafe fn column_unchecked_mut(&mut self, x: u16) -> StepBy<IterMut<Cell>> {
        let width = self.width;

        self.get_unchecked_mut(x..)
            .iter_mut()
            .step_by(width as usize)
    }

    /// Returns `true` if `index` lies within the buffer's bounds.
    ///
    /// Accepts any index type — points, rows, ranges, and raw `usize`
    /// offsets — and delegates to [`BufferIndexExt::within`].
    ///
    /// # Example
    ///
    /// ```ignore
    /// let buf = Buffer::new(10, 5);
    /// assert!(buf.contains((5, 3)));          // valid point
    /// assert!(!buf.contains((15, 3)));         // x out of bounds
    /// assert!(buf.contains(0usize..50usize));  // valid range
    /// ```
    #[inline]
    pub fn contains(&self, index: &impl BufferSliceIndex) -> bool {
        index.is_within(self)
    }

    #[inline]
    pub fn index_of(&self, index: impl BufferIndex) -> usize {
        index.into_index(self)
    }

    #[inline]
    pub fn point_of(&self, index: impl BufferIndex) -> Point {
        index.into_index(self)
    }

    #[inline]
    pub fn range_of(&self, index: impl BufferSliceIndex) -> ops::Range<usize> {
        index.into_range(self)
    }

    #[inline]
    pub fn bounds_of(&self, index: impl BufferSliceIndex) -> (Bound<usize>, Bound<usize>) {
        index.into_bounds(self)
    }

    /// Write a grapheme at the given index.
    ///
    /// Returns the number of cells written, or `None` when the grapheme does
    /// not fit.
    #[inline]
    pub fn put(
        &mut self,
        index: impl BufferIndex,
        grapheme: Grapheme,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let index = self.index_of(index);
        if !self.contains(&(index + grapheme.column_width() as usize)) {
            return None;
        }
        unsafe { self.put_unchecked(index, grapheme, style) }
    }

    /// Unchecked version of [`put`](Self::put).
    ///
    /// Returns the number of cells written.
    #[inline]
    pub unsafe fn put_unchecked(
        &mut self,
        index: impl BufferIndex,
        grapheme: Grapheme,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let index = self.index_of(index);
        self.write_unchecked(index, [grapheme], style)
    }

    /// Write sources to `index`.
    ///
    /// Returns the number of cells written, or `None` when `index` is out of
    /// bounds.
    #[inline]
    pub fn write(
        &mut self,
        index: impl BufferSliceIndex,
        sources: impl IntoGraphemes<Item = Grapheme>,
        style: impl StyleBrush,
    ) -> Option<usize> {
        if !self.contains(&index) {
            return None;
        }
        unsafe { self.write_unchecked(index, sources, style) }
    }

    /// Unchecked version of [`Self::write`]: assumes `index` is
    /// in bounds.
    #[inline]
    pub unsafe fn write_unchecked(
        &mut self,
        index: impl BufferSliceIndex,
        sources: impl IntoIterator<Item = Grapheme>,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let range = self.range_of(index);
        let mut count = 0;

        (range.zip(sources.unwrap_or_replacement())).for_each(|(idx, grapheme)| {
            let point = self.point_of(idx);
            grapheme
                .and(style)
                .paint(self.get_unchecked_mut(idx), point);

            count += 1;
        });

        Some(count)
    }

    /// Write text in the given index range.
    ///
    /// Returns the number of cells written, or `None` when out of bounds.
    #[inline]
    pub fn text(
        &mut self,
        index: impl BufferSliceIndex,
        text: &str,
        style: impl StyleBrush,
    ) -> Option<usize> {
        self.write(
            index,
            text.segment().graphemes().unwrap_or_replacement(),
            style,
        )
    }

    /// Unchecked version of [`set_text`](Self::text): assumes `index` is
    /// in bounds.
    #[inline]
    pub unsafe fn text_unchecked(
        &mut self,
        index: impl BufferSliceIndex,
        text: &str,
        style: impl StyleBrush,
    ) -> Option<usize> {
        self.write_unchecked(
            index,
            text.segment().graphemes().unwrap_or_replacement(),
            style,
        )
    }

    /// Write text starting at the given index for `n` amount of cells.
    ///
    /// Returns the number of cells written, or `None` when out of bounds.
    #[inline]
    pub fn text_until(
        &mut self,
        index: impl BufferIndex,
        n: usize,
        text: &str,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let index = self.index_of(index);
        self.write(
            index..index + n,
            text.segment().graphemes().unwrap_or_replacement(),
            style,
        )
    }

    /// Unchecked version of [`Self::text_until`].
    #[inline]
    pub unsafe fn text_until_unchecked(
        &mut self,
        index: impl BufferIndex,
        until: usize,
        text: &str,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let index = self.index_of(index);
        self.write_unchecked(
            index..index + until,
            text.segment().graphemes().unwrap_or_replacement(),
            style,
        )
    }

    /// Write text at index until the end of the row.
    ///
    /// Returns the number of cells written, or `None` when out of bounds.
    #[inline]
    pub fn line(
        &mut self,
        index: impl BufferIndex,
        text: &str,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let index = self.point_of(index);
        self.text(index..Point::new(self.width, index.y), text, style)
    }

    /// Unchecked version of [`set_text`](Self::line): assumes `index` is
    /// in bounds.
    #[inline]
    pub unsafe fn line_unchecked(
        &mut self,
        index: impl BufferIndex,
        text: &str,
        style: impl StyleBrush,
    ) -> Option<usize> {
        let index = self.point_of(index);
        self.text_unchecked(index..Point::new(self.width, index.y), text, style)
    }

    /// Fill the given bounds with a brush.
    pub fn fill(&mut self, rect: impl Bounded, brush: impl Brush) -> Option<Rect> {
        match self.try_intersect(&rect) {
            Some(intersection) => {
                for y in intersection.range_y() {
                    for x in intersection.range_x() {
                        let point = Point::new(x, y);
                        brush.paint_many(
                            &mut self[point..Point::new(intersection.max_x(), y)],
                            point,
                        );
                    }
                }
                Some(intersection)
            }
            None => None,
        }
    }

    /// Resize the buffer to new dimensions, preserving existing content.
    ///
    /// Cells that fall within the overlap of the old and new grids keep
    /// their values. New cells (from widening or growing taller) are
    /// initialised to [`Cell::EMPTY`]. Cells that fall outside the new
    /// bounds are dropped.
    ///
    /// When only the height changes, rows are appended or truncated in
    /// place. When the width changes, each row is shifted to its new offset
    /// and new columns are filled with [`Cell::EMPTY`].
    ///
    /// This is O(n) in the total number of cells. It does **not** interact
    /// with the grapheme arena — release arena storage separately if needed.
    pub fn resize(&mut self, size: Size) {
        let current = self.size();

        if current == size {
            return;
        }

        if size.width != current.width {
            // Row offsets are *cell* counts, so every stride here must be
            // computed in `usize`. Multiplying two `u16`s overflows at 65536
            // cells — a 500x150 buffer, which is an ordinary terminal.
            let copy_w = size.width.min(self.width) as usize;
            let (old_w, new_w) = (current.width as usize, size.width as usize);

            if size.width > current.width {
                // Growing: extend first, then shift rows back-to-front
                self.inner
                    .resize(new_w * current.height as usize, Cell::EMPTY);
                for y in (1..current.height as usize).rev() {
                    let (src, dst) = (y * old_w, y * new_w);
                    self.inner.copy_within(src..src + copy_w, dst);
                    // Fill the new columns
                    self.inner[(dst + copy_w)..(dst + new_w)].fill(Cell::EMPTY);
                }
                // Row 0: just fill the tail (a zero-height buffer has no
                // row 0 — nothing to fill, the height pass allocates).
                if current.height > 0 {
                    self.inner[copy_w..new_w].fill(Cell::EMPTY);
                }
            } else {
                // Shrinking: shift rows front-to-back, then truncate
                for y in 1..current.height as usize {
                    let (src, dst) = (y * old_w, y * new_w);
                    self.inner.copy_within(src..src + copy_w, dst);
                }
                self.inner.truncate(new_w * current.height as usize);
            }

            self.width = size.width;
        }

        if size.height > current.height {
            self.inner.resize(size.area(), Cell::EMPTY);
        } else if size.height < current.height {
            self.inner.truncate(size.area());
        }

        self.height = size.height;
    }

    /// Scroll the whole buffer up by `n` rows: rows `n..` move to the top
    /// and the bottom `n` rows become blank — what SU does to a
    /// full-screen scroll region. `n >= height` clears the buffer.
    pub fn scroll_up(&mut self, y: u16) {
        if self.height > 0 {
            self.scroll(0, self.height - 1, y.min(self.height) as i16);
        }
    }

    /// Scroll the whole buffer down by `n` rows: rows `..height - n` move
    /// to the bottom and the top `n` rows become blank — what SD does to a
    /// full-screen scroll region. `n >= height` clears the buffer.
    pub fn scroll_down(&mut self, y: u16) {
        if self.height > 0 {
            self.scroll(0, self.height - 1, -(y.min(self.height) as i16));
        }
    }

    /// Scroll the whole buffer by `n` rows — positive is up (see
    /// [`scroll_up`](Self::scroll_up)), negative is down (see
    /// [`scroll_down`](Self::scroll_down)).
    pub fn scroll_by(&mut self, y: i16) {
        if self.height > 0 {
            self.scroll(0, self.height - 1, y.min(self.height as i16));
        }
    }

    /// Scroll rows `top..=bottom` by `by` rows (positive = up, toward the
    /// top; negative = down), the way a terminal scrolls a DECSTBM region:
    /// rows leave through the moving edge and the exposed rows are blank
    /// ([`Cell::EMPTY`]). Rows outside the region are untouched.
    ///
    /// A no-op when the region is empty or inverted; a shift of at least
    /// the region height blanks the whole region.
    pub fn scroll(&mut self, top: u16, bottom: u16, by: i16) {
        let bottom = bottom.min(self.height.saturating_sub(1));
        if by == 0 || top > bottom {
            return;
        }
        let w = self.width as usize;
        let rows = usize::from(bottom - top + 1);
        let region = &mut self.inner[usize::from(top) * w..usize::from(bottom + 1) * w];
        let k = (by.unsigned_abs() as usize).min(rows) * w;
        if by > 0 {
            region.rotate_left(k);
            let n = region.len();
            region[n - k..].fill(Cell::EMPTY);
        } else {
            region.rotate_right(k);
            region[..k].fill(Cell::EMPTY);
        }
    }

    /// Iterate over each row, yielding an iterator over the row's cells.
    pub fn rows(&self) -> impl Iterator<Item = &[Cell]> {
        self.inner.chunks_exact(self.width as usize)
    }

    pub fn rows_mut(&mut self) -> impl Iterator<Item = &mut [Cell]> {
        self.inner.chunks_exact_mut(self.width as usize)
    }

    /// Iterate over each column, yielding an iterator over the column's cells.
    pub fn columns(&self) -> impl Iterator<Item = Option<StepBy<Iter<Cell>>>> {
        (0..self.width).map(|col| self.column(col))
    }

    /// Returns `true` if every cell is [`Cell::EMPTY`] — i.e. the buffer has
    /// no visible content. A zero-sized buffer counts as empty.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.iter().all(|c| c.is_empty())
    }

    /// Reset every cell in the buffer to [`Cell::EMPTY`].
    ///
    /// This is O(n) in the number of cells. It does **not** release the
    /// allocation — capacity is preserved for reuse. If you also need to
    /// reclaim grapheme arena storage, call [`Arena::clear`] separately.
    pub fn clear(&mut self) {
        self.inner.fill(Cell::EMPTY);
    }

    /// The buffer's text content, one line per row.
    ///
    /// [`Cell::EMPTY`] cells become spaces and continuation cells are folded
    /// into their cluster by the arena lookup, so the result reads the way
    /// the buffer is meant to be displayed.
    #[must_use]
    pub fn to_string(&self, arena: &Arena) -> Cow<'_, str> {
        if self.is_empty() {
            return Cow::Borrowed("");
        }

        let mut out = String::with_capacity(self.area());
        for y in 0..self.height {
            if y > 0 {
                out.push('\n');
            }
            for x in 0..self.width {
                arena
                    .get(self[(x, y)].grapheme)
                    .map(|s| out.push_str(s.as_str()));
            }
        }

        Cow::Owned(out)
    }
}

const impl Default for Buffer {
    fn default() -> Self {
        Self::EMPTY
    }
}
impl AsRef<[Cell]> for Buffer {
    fn as_ref(&self) -> &[Cell] {
        self.inner.as_ref()
    }
}
impl AsMut<[Cell]> for Buffer {
    fn as_mut(&mut self) -> &mut [Cell] {
        self.inner.as_mut()
    }
}
impl Borrow<[Cell]> for Buffer {
    fn borrow(&self) -> &[Cell] {
        self.inner.borrow()
    }
}
impl BorrowMut<[Cell]> for Buffer {
    fn borrow_mut(&mut self) -> &mut [Cell] {
        self.inner.borrow_mut()
    }
}

impl fmt::Debug for Buffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!("Buffer {{\n    {:?}", self.size()))?;

        if self.area() == 0 {
            return f.write_str("\n}");
        }

        f.write_str(",\n    content: [\n")?;
        let mut last_style = None;
        let mut styles = vec![];
        for (y, line) in self.rows().enumerate() {
            let mut overwritten = vec![];
            let mut skip: u16 = 0;
            f.write_str("        \"")?;
            for (x, cell) in line.iter().enumerate() {
                let grapheme = cell.grapheme;
                if skip == 0 {
                    write!(f, "{}", grapheme)?;
                } else {
                    overwritten.push((x, grapheme));
                }
                skip = skip.max(cell.column_width() as u16).saturating_sub(1);

                let style = cell.style;
                if last_style != Some(style) {
                    last_style = Some(style);
                    styles.push((x, y, cell.style));
                }
            }
            f.write_str("\",")?;
            if !overwritten.is_empty() {
                f.write_fmt(format_args!(
                    " // hidden by multi-width symbols: {overwritten:?}"
                ))?;
            }
            f.write_str("\n")?;
        }
        f.write_str("    ],\n    styles: [\n")?;
        for s in styles {
            #[cfg(feature = "underline-color")]
            f.write_fmt(format_args!(
                "        x: {}, y: {}, fg: {:?}, bg: {:?}, underline: {:?}, modifier: {:?},\n",
                s.0, s.1, s.2, s.3, s.4, s.5
            ))?;
            #[cfg(not(feature = "underline-color"))]
            f.write_fmt(format_args!(
                "        x: {}, y: {}, style: {:?},\n",
                s.0, s.1, s.2
            ))?;
        }
        f.write_str("    ]\n}")?;
        Ok(())
    }
}

impl Bounded<u16> for Buffer {
    fn min_x(&self) -> u16 {
        0
    }

    fn min_y(&self) -> u16 {
        0
    }

    fn max_x(&self) -> u16 {
        self.width
    }

    fn max_y(&self) -> u16 {
        self.height
    }

    fn min(&self) -> Point {
        Point::ZERO
    }

    fn max(&self) -> Point {
        Point::new(self.max_x(), self.max_y())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Painter, SurfaceRef};

    fn buf(rows: [&str; 4]) -> Buffer {
        Buffer::from_rows(
            rows.iter().map(|row| row.width()).max().unwrap_or(0) as u16,
            rows.len() as u16,
            rows.iter().map(|row| (*row)),
        )
    }

    #[test]
    fn scroll_up_moves_rows_toward_the_top_and_blanks_the_bottom() {
        let mut b = buf(["aaa", "bbb", "ccc", "ddd"]);
        b.scroll_up(2);
        assert_eq!(b, buf(["ccc", "ddd", "   ", "   "]));
    }

    #[test]
    fn scroll_down_moves_rows_toward_the_bottom_and_blanks_the_top() {
        let mut b = buf(["aaa", "bbb", "ccc", "ddd"]);
        b.scroll_down(1);
        assert_eq!(b, buf(["   ", "aaa", "bbb", "ccc"]));
    }

    #[test]
    fn scroll_past_the_height_clears() {
        let mut b = buf(["aaa", "bbb", "ccc", "ddd"]);
        b.scroll_up(9);
        assert!(b.iter().all(|c| *c == Cell::EMPTY));
    }

    #[test]
    fn scroll_region_leaves_outside_rows_untouched() {
        let mut b = buf(["aaa", "bbb", "ccc", "ddd"]);
        b.scroll(1, 2, 1);
        assert_eq!(b, buf(["aaa", "ccc", "   ", "ddd"]));
    }

    #[test]
    fn buffers_larger_than_u16_cells() {
        // 500 × 200 = 100,000 cells > u16::MAX.
        let mut buffer = Buffer::new(500, 200);
        assert_eq!(buffer.area(), 100_000);

        let mut arena = Arena::new();
        // Writes in the region beyond cell index 65,535 must land correctly.
        buffer.text((0, 199), ("bottom row"), None);
        buffer.put((490, 150), Grapheme::from('中'), None);
        assert_eq!(buffer[(0, 199)].cluster_or(" "), ("b"));
        assert_eq!(buffer[(490, 150)].cluster_or(" "), ("中"));
        // The drawing context takes the same index path.
        let mut surface = SurfaceRef {
            buffer: &mut buffer,
            arena: &mut arena,
        };
        let mut ctx = Painter::new(&mut surface);
        (ctx).text(Point::new(3, 180), "deep write", None).unwrap();
        assert_eq!(buffer[(3u16, 180u16)].cluster_or(" "), ("d"));

        // Content-preserving resize across the u16 boundary.
        buffer.resize(Size::new(400, 180));
        assert_eq!(buffer.area(), 72_000);
        assert_eq!(buffer[(3u16, 179u16)].cluster_or(" "), (" "));
    }

    mod write {
        use super::*;
        use ansi::Color;

        const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

        fn row<const N: usize>() -> [Cell; N] {
            [Cell::EMPTY; N]
        }

        #[test]
        fn text_writes_one_cell_per_cluster() {
            let mut buffer = Buffer::new(8, 1);
            assert_eq!(buffer.text(0, "abc", None), Some(3));
            assert_eq!(buffer[0], Cell::from('a'));
            assert_eq!(buffer[2], Cell::from('c'));
            assert_eq!(buffer[3], Cell::EMPTY, "nothing beyond the text is touched");
        }

        #[test]
        fn a_wide_grapheme_takes_a_continuation_cell() {
            let mut buffer = Buffer::new(8, 1);
            assert_eq!(buffer.text(0, "中a", None), Some(3));
            assert_eq!(buffer[0], Cell::from('中'));
            assert_eq!(buffer[1], Cell::CONTINUATION);
            assert_eq!(buffer[2], Cell::from('a'));
        }

        /// The row used to end at the first cluster needing an arena: `write`
        /// resolved handles with no context, so one family emoji silently lost
        /// everything after it. Now the context rides in with the sources.
        #[test]
        fn an_extended_cluster_neither_stops_the_row_nor_needs_a_parameter() {
            let mut arena = Arena::new();
            let mut buffer = Buffer::new(8, 1);

            let written = buffer.text(0, &format!("a{FAMILY}b"), None);

            assert_eq!(written, Some(4), "1 + 2 + 1 columns");
            assert_eq!(arena.get(buffer[1].grapheme).unwrap(), FAMILY);
            assert_eq!(buffer[2], Cell::CONTINUATION);
            assert_eq!(buffer[3], Cell::from('b'), "the tail survives the cluster");
        }

        #[test]
        fn without_a_context_a_cluster_becomes_the_replacement() {
            let mut buffer = Buffer::new(8, 1);
            let text = format!("a{FAMILY}b");

            assert_eq!(buffer.text(0, &text, None), Some(3));
            assert_eq!(buffer[0], Cell::from('a'));
            assert_eq!(buffer[1], Cell::new(Grapheme::REPLACEMENT));
            assert_eq!(
                buffer[2],
                Cell::from('b'),
                "the tail is neither lost nor shifted away"
            );
        }

        #[test]
        fn controls_never_occupy_a_cell() {
            let mut buffer = Buffer::new(8, 1);
            assert_eq!(buffer.text(0, "a\x1b\nb", None), Some(2));
            assert_eq!(buffer[1], Cell::from('b'));
        }

        #[test]
        fn writing_stops_at_the_end() {
            let mut buffer = Buffer::new(3, 1);
            assert_eq!(buffer.text(0, "abcdefgh", None), Some(3));
            assert_eq!(buffer[2], Cell::from('c'));
        }

        /// Any source shape, not just text — the point of taking `Sources`.
        #[test]
        fn every_source_shape_writes() {
            let mut buffer = Buffer::new(8, 1);
            assert_eq!(
                buffer.write(0, ['a', 'b'].graphemes().unwrap_or_replacement(), None),
                Some(2)
            );
            assert_eq!(buffer.write(0, [Grapheme::SPACE], None), Some(1));
            assert_eq!(
                buffer.write(0, ["x"].graphemes().unwrap_or_replacement(), None),
                Some(1)
            );
            assert_eq!(
                buffer.write(
                    0,
                    "cd".chars().rev().graphemes().unwrap_or_replacement(),
                    None
                ),
                Some(2)
            );
            assert_eq!(buffer[0], Cell::from('d'), "the last write starts at 0");
        }

        #[test]
        fn a_style_applies_to_continuations_too() {
            let mut buffer = Buffer::new(4, 1);
            buffer.text(0, "中", (Color::Red).background());

            assert_eq!(buffer[0].style.background, Color::Red);
            assert_eq!(
                buffer[1].style.background,
                Color::Red,
                "a half-styled wide cell would tear"
            );
        }
    }
}
