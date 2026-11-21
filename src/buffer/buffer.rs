use super::BufferIndex;
use crate::{
    Arena, BufferIndexWithin, BufferPosition, BufferRangeBounds, Cell, CellsExt, Grapheme,
    GraphemeContext, GraphemeSource, GraphemeSources,
};
use ansi::{Style, Styled};
use core::slice;
use derive_more::{AsMut, AsRef, Deref, DerefMut, IntoIterator};
use geometry::{Bounded, Contains, Outer, Point, Resolve, Row, Size};
use std::borrow::{Borrow, BorrowMut, Cow};
use std::fmt;
use std::fmt::{Debug, Display, Write};
use std::iter::StepBy;
use std::ops::{Bound, Index, IndexMut, Range, RangeBounds};
use std::slice::{Iter, IterMut, SliceIndex};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// A styled 2D grid of terminal cells — the framebuffer.
///
/// Stored as a flat, row-major `Vec<Cell>` with explicit `width` and `height`.
/// Derefs to `&[Cell]` / `&mut [Cell]` so all slice operations work directly.
///
/// # Example
///
/// ```
/// use ansi::{Color, Styled};
/// use kosmos::{Buffer, Cell};
///
/// let mut buf = Buffer::new(10, 3);
/// buf[(0u16, 0u16)] = Cell::from('>').foreground(Color::Green);
/// buf.text(1.., "Hello!", None);
/// ```
#[derive(Deref, DerefMut, IntoIterator, AsRef, AsMut, Clone, PartialEq)]
pub struct Buffer {
    #[deref(forward)]
    #[deref_mut(forward)]
    #[into_iterator(owned, ref, ref_mut)]
    #[as_ref]
    #[as_mut]
    inner: Vec<Cell>,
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
    /// use kosmos::Buffer;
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
    pub fn from_rows(
        width: u16,
        height: u16,
        iter: impl IntoIterator<Item = impl GraphemeSources>,
    ) -> Self {
        let mut rows = iter.into_iter();
        let mut buffer = Self::new(width, height);
        for (y, line) in rows.enumerate() {
            buffer.row_mut(y as u16).write(line, None);
        }
        buffer
    }

    /// Creates a [`Buffer`] by calling `f` for each cell position, in
    /// row-major order, with the row first.
    ///
    /// # Example
    ///
    /// ```
    /// use kosmos::{Buffer, Cell};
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

    /// Returns the cell at `index`, if in bounds.
    #[inline]
    pub fn get<I: BufferIndex>(&self, index: I) -> Option<&I::Output> {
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
    /// use kosmos::{Buffer, Cell};
    /// let v = Buffer::new(10, 10);
    /// assert_eq!(Some(&Cell::EMPTY), v.get(0));
    /// assert_eq!(Some(&Cell::EMPTY), v.get((0, 0)));
    /// assert_eq!(Some(&[Cell::EMPTY, Cell::EMPTY][..]), v.get((0, 0)..(2, 0)));
    /// assert_eq!(None, v.get(101));
    /// ```
    #[inline]
    pub fn get_mut<I: BufferIndex>(&mut self, index: I) -> Option<&mut I::Output> {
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
    pub unsafe fn get_unchecked<I: BufferIndex>(&self, index: I) -> &I::Output {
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
    pub unsafe fn get_unchecked_mut<I: BufferIndex>(&mut self, index: I) -> &mut I::Output {
        let index = index.into_slice_index(self);
        self.inner.get_unchecked_mut(index)
    }

    /// Returns a grapheme.
    #[inline]
    pub fn grapheme(&self, position: impl BufferIndex<Output = Cell>) -> Option<&Grapheme> {
        self.cell(position).map(|cell| &cell.grapheme)
    }

    /// Returns a mutable grapheme.
    #[inline]
    pub fn grapheme_mut(
        &mut self,
        position: impl BufferIndex<Output = Cell>,
    ) -> Option<&mut Grapheme> {
        self.cell_mut(position).map(|cell| &mut cell.grapheme)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub fn cell(&self, position: impl BufferIndex<Output = Cell>) -> Option<&Cell> {
        self.get(position)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub unsafe fn cell_unchecked(&self, position: impl BufferIndex<Output = Cell>) -> &Cell {
        self.get_unchecked(position)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub fn cell_mut(&mut self, position: impl BufferIndex<Output = Cell>) -> Option<&mut Cell> {
        self.get_mut(position)
    }

    /// Returns a cell of the given coordinate.
    #[inline]
    pub unsafe fn cell_unchecked_mut(
        &mut self,
        position: impl BufferIndex<Output = Cell>,
    ) -> &mut Cell {
        self.get_unchecked_mut(position)
    }

    /// Returns a slice of the given row.
    #[inline]
    pub fn row(&self, y: u16) -> Option<&[Cell]> {
        self.get(Row(y))
    }

    /// Returns a slice of the given row.
    #[inline]
    pub unsafe fn row_unchecked(&self, y: u16) -> &[Cell] {
        self.get_unchecked(Row(y))
    }

    /// Returns a mutable slice of the given row.
    #[inline]
    pub fn row_mut(&mut self, y: u16) -> Option<&mut [Cell]> {
        self.get_mut(Row(y))
    }

    /// Returns a mutable slice of the given row.
    #[inline]
    pub unsafe fn row_unchecked_mut(&mut self, y: u16) -> &mut [Cell] {
        self.get_unchecked_mut(Row(y))
    }

    /// Returns an iterator of the given column.
    #[inline]
    pub fn column(&self, x: u16) -> Option<StepBy<Iter<Cell>>> {
        self.get(x..)
            .map(|cells| cells.iter().step_by(self.width as usize))
    }

    /// Returns an iterator of the given column.
    #[inline]
    pub unsafe fn column_unchecked(&self, x: u16) -> StepBy<Iter<Cell>> {
        self.get_unchecked(x..).iter().step_by(self.width as usize)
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
    pub fn contains(&self, index: impl BufferIndexWithin) -> bool {
        index.is_within(self.size())
    }

    #[inline]
    pub fn index_of(&self, index: impl BufferPosition<usize>) -> usize {
        index.into_index(self.size())
    }

    #[inline]
    pub fn point_of(&self, index: impl BufferPosition<Point>) -> Point {
        index.into_index(self.size())
    }

    #[inline]
    pub fn row_of(&self, y: u16) -> impl RangeBounds<usize> {
        Row(y).into_index(self.size())
    }

    #[inline]
    pub fn range_of<R: BufferRangeBounds<T>, T>(&self, index: R) -> R::RangeBounds {
        index.into_range(self.size())
    }

    /// Write a grapheme at the given index.
    ///
    /// Returns the number of cells written, or `None` when the grapheme does
    /// not fit between the index's column and the row's end.
    ///
    /// # Example
    ///
    /// ```
    /// # use geometry::Point;
    /// # use kosmos::{Arena, Buffer, Cell};
    ///
    /// let mut buf = Buffer::new(10, 5);
    /// let mut arena = Arena::new();
    /// // A skin-tone sequence is multi-scalar, so it interns.
    /// let grapheme = arena.insert("👴🏿");
    /// let written = buf.put((0, 0), grapheme, None);
    /// assert_eq!(written, Some(2));
    /// assert_eq!(arena.get(buf[Point::ZERO].grapheme).unwrap(), "👴🏿");
    /// assert_eq!(buf[(1u16, 0u16)], Cell::CONTINUATION);
    /// ```
    pub fn put(
        &mut self,
        index: impl BufferIndex + BufferRangeBounds<Point, RangeBounds = Range<Point>>,
        grapheme: Grapheme,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        if (match index.end(self.size()) {
            Bound::Included(point) => point.x + grapheme.column_width() as u16 > self.width,
            Bound::Excluded(point) => point.x + 1 + grapheme.column_width() as u16 > self.width,
            Bound::Unbounded => true,
        }) {
            return None;
        }

        self.put_unchecked(range, grapheme, style)
    }

    /// Unchecked version of [`put`](Self::put): assumes the index is in
    /// bounds and the grapheme fits before the row's end.
    ///
    /// Returns the number of cells written.
    ///
    /// # Example
    ///
    /// ```
    /// # use geometry::Point;
    /// # use kosmos::{Arena, Buffer, Cell};
    ///
    /// let mut buf = Buffer::new(10, 5);
    /// let mut arena = Arena::new();
    /// let grapheme = arena.insert("👴🏿");
    /// let written = buf.put_unchecked((0, 0), grapheme, None);
    /// assert_eq!(written, 2);
    /// assert_eq!(arena.get(buf[Point::ZERO].grapheme).unwrap(), "👴🏿");
    /// assert_eq!(buf[(1u16, 0u16)], Cell::CONTINUATION);
    /// ```
    pub fn put_unchecked(
        &mut self,
        index: impl BufferIndex + BufferRangeBounds<usize>,
        grapheme: Grapheme,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        let a = self.range_of(index);
        (&mut self[a.start_bound()..]).put(grapheme, style)
    }

    /// Write sources from `index` to the end of the range it names.
    ///
    /// Returns the number of cells written, or `None` when `index` is out of
    /// bounds. Anything [`GraphemeSources`] works — text, a container of sources,
    /// an iterator, or a [`Glyphs`](crate::Graphemes) carrying an arena for
    /// clusters that need one.
    ///
    /// # Example
    ///
    /// ```
    /// # use kosmos::{Arena, Buffer, Cell, GraphemeSources};
    ///
    /// let mut buf = Buffer::new(20, 2);
    /// let mut arena = Arena::new();
    ///
    /// assert_eq!(buf.text(0.., "Hello World", None), Some(11));
    /// assert_eq!(buf[0], Cell::from("H"));
    ///
    /// // A multi-scalar cluster needs a context; it rides in with the sources.
    /// buf.text(20.., "e\u{0301}".with_arena(&mut arena), None);
    /// assert_eq!(arena.get(buf[20usize].grapheme).unwrap(), "e\u{0301}");
    /// ```
    pub fn text(
        &mut self,
        index: impl BufferIndex,
        graphemes: impl IntoIterator<Item = Grapheme>,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        if !self.contains(&index) {
            return None;
        }

        self.text_unchecked(index, graphemes, style)
    }

    /// Unchecked version of [`set_text`](Self::text): assumes `index` is
    /// in bounds.
    pub fn text_unchecked(
        &mut self,
        index: impl BufferIndex,
        graphemes: impl IntoIterator<Item = Grapheme>,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        let point = self.point_of(index);
        self.row_mut(point.y)
            .iter_mut()
            .skip(point.x.saturating_sub(1) as usize)
            .write(graphemes, style)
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

impl<I: BufferIndex> Index<I> for Buffer {
    type Output = I::Output;
    fn index(&self, index: I) -> &Self::Output {
        let index = index.into_slice_index(self);
        Index::index(&self.inner, index)
    }
}

impl<I: BufferIndex> IndexMut<I> for Buffer {
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        let index = index.into_slice_index(self);
        IndexMut::index_mut(&mut self.inner, index)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, BasePaintContext, Graphemes, Painter, SurfaceRef};

    fn buf(rows: [&str; 4]) -> Buffer {
        Buffer::from_rows(
            rows.iter().map(|row| row.width()).max().unwrap_or(0) as u16,
            rows.len() as u16,
            rows.iter().map(|row| Graphemes::new(*row)),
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
        buffer.text((0, 199), Graphemes::new("bottom row"), None);
        buffer.put((490, 150), Grapheme::new('中'), None);
        assert_eq!(buffer[(0, 199)].text_or(" "), ("b"));
        assert_eq!(buffer[(490, 150)].text_or(" "), ("中"));
        // The drawing context takes the same index path.
        let mut surface = SurfaceRef {
            buffer: &mut buffer,
            arena: &mut arena,
        };
        let mut ctx = Painter::new(&mut surface);
        (ctx).text(Point::new(3, 180), "deep write").unwrap();
        assert_eq!(buffer[(3u16, 180u16)].text_or(" "), ("d"));

        // Content-preserving resize across the u16 boundary.
        buffer.resize(Size::new(400, 180));
        assert_eq!(buffer.area(), 72_000);
        assert_eq!(buffer[(3u16, 179u16)].text_or(" "), (" "));
    }
}
