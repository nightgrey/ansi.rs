//! The terminal framebuffer — a styled 2D cell grid.
//!
//! [`Buffer`] is the central data structure of the rendering pipeline. It
//! stores a flat, row-major `Vec<Cell>` together with its grid dimensions
//! (`width` × `height`), and derefs to `&[Cell]` / `&mut [Cell]` for seamless
//! slice-based access.
//!
//! # Indexing
//!
//! [`Buffer`] implements `Index<I>` and `IndexMut<I>` for every `I:
//! BufferIndex`, so you can write `buf[(x, y)]` or `buf[0..5]` as if it were
//! a native array. Geometry-aware queries (`x`, `y`, `contains`, …) are
//! available through [`BufferIndexExt`] methods dispatched on the index
//! value — e.g. `buf.index_of((3, 7))` yields the flat `usize` offset.
//!
//! # Text writing
//!
//! [`set_string`](Buffer::set_text) and [`set_line`](Buffer::set_line) accept
//! any index type and any [`Sources`] — text, containers, iterators, or a
//! [`Graphemes`](crate::Graphemes) carrying an arena — delegate the writing to
//! [`CellsExt::write`], and clip gracefully at the end of the row.
//!
//! # Resize
//!
//! [`resize`](Self::resize) reallocates in-place when the dimensions change,
//! preserving existing content where the old and new grids overlap. Cells that
//! fall outside the new bounds are dropped; new cells are initialised to
//! [`Cell::EMPTY`].

use super::{BufferIndex, BufferIndexExt, BufferIndexMany};
use crate::{Arena, BufferSingleIndex, Cell, CellsExt, Cluster, Grapheme, GraphemeContext, GraphemeError, Source, Sources};
use ansi::{Style, Styled};
use derive_more::{Deref, DerefMut, IntoIterator};
use geometry::{Bounded, Contains, Outer, Point, Row, Size};
use std::borrow::{Borrow, BorrowMut};
use std::fmt::{Debug, Display, Formatter, Write};
use std::{iter, ops};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Deref, DerefMut, IntoIterator, Clone, PartialEq)]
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
/// buf[(0u16, 0u16)] = Cell::new('>').foreground(Color::Green);
/// buf.set_text(1.., "Hello!", None);
/// ```
pub struct Buffer {
    #[deref(forward)]
    #[deref_mut(forward)]
    #[into_iterator(owned, ref, ref_mut)]
    pub(crate) inner: Vec<Cell>,
    width: u16,
    height: u16,
}

impl Buffer {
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
    /// ```ignore
    /// let mut buf = Buffer::new(80, 24);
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

    /// Create a buffer filled with [`Cell::EMPTY`] cells, based on the given [`Bounded`].
    ///
    /// # Example
    ///
    /// ```ignore
    /// let mut buf = Buffer::bounded(Rect::new(Point::Zero, Point::new(80, 24));
    /// assert_eq!(buf.width(), 80);
    /// assert_eq!(buf.height(), 24);
    /// assert_eq!(buf.len(), 80 * 24);
    /// ```
    pub fn bounds(bounded: impl Bounded) -> Self {
        Self::new(bounded.width(), bounded.height())
    }

    /// Create a buffer from a slice of `(index, char, style)` tuples.
    ///
    /// Each tuple places a styled character at the given index. Indices can
    /// be any [`BufferIndexExt`] type — points set a single cell, ranges fill
    /// a region.
    ///
    /// Mostly used for constructing expected buffers in tests.
    pub fn from_elements<I: BufferIndexExt<Output = Cell>, const N: usize>(
        width: u16,
        height: u16,
        elements: [(I, impl TryInto<Grapheme, Error = GraphemeError>, Style); N],
    ) -> Self {
        let mut buffer = Self::new(width, height);
        for (index, source, style) in elements {
            if let Some(cell) = buffer.get_mut(index) {
                cell.set(source.try_into().unwrap()).styled(style);
            }
        }
        buffer
    }

    /// Create a buffer from an iterator of string slices, one per row.
    ///
    /// The buffer's width is the display width of the longest line;
    /// its height is the number of lines. Shorter lines are padded with
    /// empty cells. Every line is written via [`set_line`](Self::set_line),
    /// so wide characters and style handling go through the normal path.
    ///
    /// Empty input produces a zero-sized buffer.
    pub fn from_strings<'a>(
        width: u16,
        height: u16,
        text: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut buffer = Self::new(width, height);
        for (y, line) in text.into_iter().enumerate() {
            unsafe { buffer.get_many_unchecked_mut(Row(y as u16)) }.write(line, None);
        }
        buffer
    }

    /// Create a buffer from an iterator of iterators of grapheme sources, one per row.
    ///
    /// The buffer's width is the display width of the longest line;
    /// its height is the number of lines. Shorter lines are padded with
    /// empty cells. Every line is written via [`set_line`](Self::set_line),
    /// so wide characters and style handling go through the normal path.
    ///
    /// Empty input produces a zero-sized buffer.
    #[must_use]
    pub fn from_lines<'a, I: IntoIterator<Item = &'a str>>(iter: I) -> Self
    where
        I::IntoIter: Clone,
    {
        let mut lines = iter.into_iter();
        let (width, height) = lines.clone().fold((0, 0), |(width, height), line| {
            (width.max(UnicodeWidthStr::width(line)), height + 1)
        });
        let mut buffer = Self::new(width as u16, height as u16);
        for (y, line) in lines.enumerate() {
            unsafe { buffer.get_many_unchecked_mut(Row(y as u16)) }.write(line, None);
        }
        buffer
    }

    /// Creates a [`Buffer`] by calling `f` for each cell position.
    ///
    /// # Example
    /// ```ignore
    /// let buf = Buffer::from_fn(10, 5, |row, col| Cell::inline(char::from(b'A' + (row * 10 + col) as u8 % 26)));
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

    /// Create a buffer from an iterator of cells.
    pub fn from_iter(width: u16, height: u16, iter: impl IntoIterator<Item = Cell>) -> Self {
        Self {
            inner: Vec::from_iter(
                iter.into_iter()
                    .chain(std::iter::repeat(Cell::EMPTY))
                    // `usize`, not `u16`: 65536 cells is an ordinary terminal.
                    .take(width as usize * height as usize),
            ),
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
    ///
    /// Items are anything `Into<Cell>`, which subsumes the `from_cells`
    /// constructor that used to sit next to this one: it differed only in
    /// accepting `Into<Cell>` and in sizing itself by display width rather than
    /// column count, and its body was a `todo!()` that would have panicked on
    /// any call.
    pub fn from_cells(
        iter: impl IntoIterator<Item = impl IntoIterator<Item = impl Into<Cell>>>,
    ) -> Self {
        let rows = iter
            .into_iter()
            .map(|row| row.into_iter().map(Into::into).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let height = rows.len() as u16;
        let width = rows
            .iter()
            .map(|row| row.len() as u16)
            .max()
            .unwrap_or_default();
        let mut inner = Vec::with_capacity(width as usize * height as usize);
        for mut row in rows {
            row.resize(width as usize, Cell::EMPTY);
            inner.append(&mut row);
        }
        Self {
            inner,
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

    /// Returns a shared reference to the output at this location, if in
    /// bounds.
    #[inline]
    pub fn get<I: BufferIndex>(&self, index: I) -> Option<&I::Output> {
        index.get(self)
    }

    /// Returns a slice of shared references to the output at this location, if in
    /// bounds.
    #[inline]
    pub fn get_many<I: BufferIndexMany>(&self, index: I) -> Option<&[Cell]> {
        index.get_many(self)
    }

    /// Returns a mutable reference to the output at this location, if in
    /// bounds.
    #[inline]
    pub fn get_mut<I: BufferIndex>(&mut self, index: I) -> Option<&mut I::Output> {
        index.get_mut(self)
    }

    /// Returns a slice of mutable references to the output at this location, if in
    /// bounds.
    #[inline]
    pub fn get_many_mut<I: BufferIndexMany>(&mut self, index: I) -> Option<&mut [Cell]> {
        index.get_many_mut(self)
    }

    /// Iterate over the cells covered by `index`.
    ///
    /// Out-of-bounds indices produce an empty iterator — no panic, no `None`
    /// wrapper. This is the ergonomic alternative to `get`/`get_mut` for
    /// loops that should silently skip invalid ranges.
    ///
    /// # Example
    ///
    /// ```ignore
    /// for cell in buf.get_iter(Row(3)) {
    ///     // operates on row 3, does nothing if row 3 is out of bounds
    /// }
    /// ```
    #[inline]
    pub fn get_iter(&self, index: impl BufferIndexExt) -> impl Iterator<Item = &Cell> {
        index.get_iter(self)
    }

    /// Iterate mutably over the cells covered by `index`.
    ///
    /// See [`get_iter`](Self::get_iter) for the borrowing equivalent.
    #[inline]
    pub fn get_iter_mut(&mut self, index: impl BufferIndexExt) -> impl Iterator<Item = &mut Cell> {
        index.get_iter_mut(self)
    }

    /// Returns a pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    pub unsafe fn get_unchecked<I: BufferIndex>(&self, index: I) -> &I::Output {
        index.get_unchecked(self).as_ref_unchecked()
    }

    /// Returns a slice of pointers to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    pub unsafe fn get_many_unchecked<I: BufferIndexMany>(&self, index: I) -> &[Cell] {
        index.get_many_unchecked(self).as_ref_unchecked()
    }

    /// Returns a mutable pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    pub unsafe fn get_unchecked_mut<I: BufferIndex>(&mut self, index: I) -> &mut I::Output {
        index.get_unchecked_mut(self).as_mut_unchecked()
    }

    /// Returns a slice of mutable pointers to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    pub unsafe fn get_many_unchecked_mut<I: BufferIndexMany>(&mut self, index: I) -> &mut [Cell] {
        index.get_many_unchecked_mut(self).as_mut_unchecked()
    }

    /// Returns a slice of the given row.
    #[inline]
    pub fn row(&self, y: u16) -> &[Cell] {
        &self[Row(y)]
    }

    /// Returns a mutable slice of the given row.
    #[inline]
    pub fn row_mut(&mut self, y: u16) -> &mut [Cell] {
        &mut self[Row(y)]
    }

    /// Returns an iterator of the given column.
    #[inline]
    pub fn column(&self, x: u16) -> impl Iterator<Item = &Cell> {
        self.inner[x as usize..].iter().step_by(self.width as usize)
    }

    /// Returns a mutable iterator of the given column.
    #[inline]
    pub fn column_mut(&mut self, x: u16) -> impl Iterator<Item = &mut Cell> {
        self.inner[x as usize..].iter_mut().step_by(self.width as usize)
    }

    pub fn cluster<'a>(&'a self, index: impl BufferIndexExt<Output = Cell>, arena: &'a Arena) -> Option<Cluster<'a>>{
        self.get(index).map(|cell| arena.get(cell.grapheme)).flatten()
    }

    pub fn clusters<'a>(&'a self, index: impl BufferIndexExt<Output = [Cell]>, arena: &'a Arena) -> impl Iterator<Item = Option<Cluster<'a>>>{
        self.get(index).unwrap_or(&[]).iter().map(|cell| arena.get(cell.grapheme))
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
    pub fn contains(&self, index: &impl BufferIndexExt) -> bool {
        index.within(self)
    }

    /// Returns `true` if `index` lies within the buffer's bounds and is valid.
    ///
    /// Point-like indices require `x < width` and `y < height` so a point past the row edge is
    /// rejected rather than aliased into the next row.
    #[inline]
    pub fn contains_valid(&self, index: &impl BufferIndexExt) -> bool {
        self.contains(index) && self.validate(index)
    }

    /// Returns `true` if `index` is valid for this buffer.
    ///
    ///  Point-like indices require `x < width` and `y < height` so a point past the row edge is
    /// rejected rather than aliased into the next row.
    ///
    /// # Example
    ///
    /// ```ignore
    /// # use kosmos::{Buffer, BufferIndex, BufferIndexExt};
    /// let buf = Buffer::new(10, 5);
    /// assert!(buf.validate(&(5, 3)));          // valid point
    /// assert!(!buf.validate(&(15, 3)));         // x out of bounds
    /// assert!(buf.validate(&(0usize..50usize)));  // valid range
    ///
    /// buf[(10, 5)] // index out of bounds: the buffer is 10x5 but the index is (10, 5)
    /// ```
    #[inline]
    pub fn validate(&self, index: &impl BufferIndexExt) -> bool {
        index.validate(self)
    }

    /// Write a grapheme at the given index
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
    /// // A skin-tone sequence is multi-scalar, so it interns.
    /// let grapheme = arena.insert("👴🏿");
    /// let written = buf.set_grapheme((0, 0), grapheme, None);
    /// assert_eq!(written, Some(2));
    /// assert_eq!(arena.get(buf[Point::ZERO].grapheme()).unwrap(), "👴🏿");
    /// assert_eq!(buf[(1u16, 0u16)], Cell::CONTINUATION);
    /// ```
    pub fn set_grapheme(
        &mut self,
        index: impl BufferIndexExt<Output = Cell>,
        grapheme: Grapheme,
        style: Option<Style>,
    ) -> Option<usize> {
        if self.x_of(&index) + grapheme.column_width() as u16 > self.width {
            return None;
        }

        Some(self.set_grapheme_unchecked(index, grapheme, style))
    }

    /// Write a grapheme at the given index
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
    /// let written = buf.set_grapheme_unchecked((0, 0), grapheme, None);
    /// assert_eq!(written, 2);
    /// assert_eq!(arena.get(buf[Point::ZERO].grapheme()).unwrap(), "👴🏿");
    /// assert_eq!(buf[(1u16, 0u16)], Cell::CONTINUATION);
    /// ```
    pub fn set_grapheme_unchecked(
        &mut self,
        index: impl BufferIndexExt<Output = Cell>,
        source: impl Source,
        style: Option<Style>,
    ) -> usize {
        let grapheme = source.inline();
        let width = grapheme.column_width() as usize;
        let index = self.index_of(&index);
        if let Some((cell, rest)) =
            unsafe { self.get_many_unchecked_mut(index..index + width) }.split_first_mut()
        {
            cell.set(grapheme.inline());
            if let Some(style) = style {
                cell.style = style;
            }
            for cell in rest.iter_mut().take(width - 1) {
                *cell = Cell::CONTINUATION;
            }
        }

        width
    }

    /// Write sources from `index` to the end of the range it names.
    ///
    /// Returns the number of cells written, or `None` when `index` is out of
    /// bounds. Anything [`Sources`] works — text, a container of sources,
    /// an iterator, or a [`Graphemes`](crate::Graphemes) carrying an arena for
    /// clusters that need one.
    ///
    /// # Example
    ///
    /// ```
    /// # use kosmos::{Arena, Buffer, Cell, Graphemes};
    ///
    /// let mut buf = Buffer::new(20, 2);
    /// let mut arena = Arena::new();
    ///
    /// assert_eq!(buf.set_text(0.., "Hello World", None), Some(11));
    /// assert_eq!(buf[0], Cell::new("H"));
    ///
    /// // A multi-scalar cluster needs a context; it rides in with the sources.
    /// buf.set_text(20.., Graphemes::extended("e\u{0301}", &mut arena), None);
    /// assert_eq!(arena.get(buf[20usize].grapheme()).unwrap(), "e\u{0301}");
    /// ```
    pub fn set_text(
        &mut self,
        index: impl BufferIndexExt,
        sources: impl Sources,
        style: Option<Style>,
    ) -> Option<usize> {
        if !self.contains(&index) {
            return None;
        }

        self.set_text_unchecked(index, sources, style)
    }

    pub fn set_text_unchecked(
        &mut self,
        index: impl BufferIndexExt,
        sources: impl Sources,
        style: Option<Style>,
    ) -> Option<usize> {
        unsafe { self.get_many_unchecked_mut(index) }.write(sources, style)
    }

    /// Write sources across row `y`, from column 0 to the row's end.
    pub fn set_line(
        &mut self,
        index: impl BufferSingleIndex,
        sources: impl Sources,
        style: Option<Style>,
    ) -> Option<usize> {
        if !self.contains(&index) {
            return None;
        }

        let start = self.point_of(&index);
        let end = Point::new(self.width, start.y);

        unsafe { self.get_unchecked_mut(start..end) }.write(sources, style)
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
    pub fn resize(&mut self, next: Size) {
        let current = self.size();

        if current == next {
            return;
        }

        if next.width != current.width {
            // Row offsets are *cell* counts, so every stride here must be
            // computed in `usize`. Multiplying two `u16`s overflows at 65536
            // cells — a 500x150 buffer, which is an ordinary terminal.
            let copy_w = next.width.min(self.width) as usize;
            let (old_w, new_w) = (current.width as usize, next.width as usize);

            if next.width > current.width {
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

            self.width = next.width;
        }

        if next.height > current.height {
            self.inner.resize(next.len(), Cell::EMPTY);
        } else if next.height < current.height {
            self.inner.truncate(next.len());
        }

        self.height = next.height;
    }

    /// Iterate over each row, yielding an iterator over the row's cells.
    ///
    /// The outer iterator yields one inner iterator per row; each inner
    /// iterator walks the cells of that row left-to-right. Uses
    /// [`chunks_exact`](slice::chunks_exact) for zero-overhead row slicing.
    pub fn rows(&self) -> impl Iterator<Item = impl Iterator<Item = &Cell>> {
        self.inner
            .chunks_exact(self.width as usize)
            .map(|row| row.iter())
    }

    /// Iterate over each column, yielding an iterator over the column's cells.
    ///
    /// The outer iterator yields one inner iterator per column; each inner
    /// iterator walks the cells of that column top-to-bottom. Uses
    /// [`step_by`](Iterator::step_by) on a slice window, so column access is
    /// strided rather than contiguous.
    pub fn cols(&self) -> impl Iterator<Item = impl Iterator<Item = &Cell>> {
        let width = self.width as usize;
        (0..width).map(move |col| self[col..].iter().step_by(width))
    }

    /// Convert `index` to a flat `usize` offset into the backing `Vec<Cell>`.
    ///
    /// This is the `y * width + x` calculation for point-like indices and the
    /// start offset for range-like indices. Does **not** perform bounds
    /// checking — use [`contains`](Self::contains) or
    /// [`within`](BufferIndexExt::within) first if needed.
    #[inline]
    pub fn index_of(&self, index: &impl BufferIndexExt) -> usize {
        index.to_index(self)
    }

    /// Convert `index` to a [`Point`] representing the first cell covered.
    ///
    /// For range indices this returns the `(x, y)` of the range's start.
    #[inline]
    pub fn point_of(&self, index: &impl BufferIndexExt) -> Point {
        index.to_point(self)
    }

    /// The column (`x`) of the first cell covered by `index`.
    #[inline]
    pub fn x_of(&self, index: &impl BufferIndexExt) -> u16 {
        index.x(self)
    }

    /// The row (`y`) of the first cell covered by `index`.
    #[inline]
    pub fn y_of(&self, index: &impl BufferIndexExt) -> u16 {
        index.y(self)
    }

    /// Convert `index` to a `Range<usize>` in flat storage.
    #[inline]
    pub fn range_of(&self, index: &impl BufferIndexExt) -> ops::Range<usize> {
        index.to_range(self)
    }

    /// The number of cells covered by `index`.
    ///
    /// Returns `1` for point-like indices and the slice length for range
    /// indices.
    #[inline]
    pub fn len_of(&self, index: &impl BufferIndexExt) -> usize {
        index.len(self)
    }

    /// The flat offset of the first cell covered by `index`.
    #[inline]
    pub fn start_of(&self, index: &impl BufferIndexExt) -> usize {
        index.start(self)
    }

    /// The flat offset just past the last cell covered by `index`.
    #[inline]
    pub fn end_of(&self, index: &impl BufferIndexExt) -> usize {
        index.end(self)
    }

    /// Scroll the whole buffer up by `n` rows: rows `n..` move to the top
    /// and the bottom `n` rows become blank — what SU does to a
    /// full-screen scroll region. `n >= height` clears the buffer.
    pub fn scroll_up(&mut self, n: u16) {
        if self.height > 0 {
            self.scroll_region(0, self.height - 1, n.min(self.height) as i16);
        }
    }

    /// Scroll the whole buffer down by `n` rows: rows `..height - n` move
    /// to the bottom and the top `n` rows become blank — what SD does to a
    /// full-screen scroll region. `n >= height` clears the buffer.
    pub fn scroll_down(&mut self, n: u16) {
        if self.height > 0 {
            self.scroll_region(0, self.height - 1, -(n.min(self.height) as i16));
        }
    }

    pub fn scroll_by(&mut self, n: i16) {
        if self.height > 0 {
            self.scroll_region(0, self.height - 1, n.min(self.height as i16));
        }
    }

    /// Scroll rows `top..=bottom` by `by` rows (positive = up, toward the
    /// top; negative = down), the way a terminal scrolls a DECSTBM region:
    /// rows leave through the moving edge and the exposed rows are blank
    /// ([`Cell::EMPTY`]). Rows outside the region are untouched.
    ///
    /// A no-op when the region is empty or inverted; a shift of at least
    /// the region height blanks the whole region.
    pub fn scroll_region(&mut self, top: u16, bottom: u16, by: i16) {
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

    pub fn as_slice(&self) -> &[Cell] {
        &self.inner
    }

    pub fn as_mut_slice(&mut self) -> &mut [Cell] {
        &mut self.inner
    }

    /// Reset every cell in the buffer to [`Cell::EMPTY`].
    ///
    /// This is O(n) in the number of cells. It does **not** release the
    /// allocation — capacity is preserved for reuse. If you also need to
    /// reclaim grapheme arena storage, call [`Arena::clear`] separately.
    pub fn clear(&mut self) {
        self.inner.fill(Cell::EMPTY);
    }
}
const impl Default for Buffer {
    fn default() -> Self {
        Self::EMPTY
    }
}
const impl AsRef<[Cell]> for Buffer {
    fn as_ref(&self) -> &[Cell] {
        &self.inner
    }
}
const impl AsMut<[Cell]> for Buffer {
    fn as_mut(&mut self) -> &mut [Cell] {
        &mut self.inner
    }
}
const impl Borrow<[Cell]> for Buffer {
    fn borrow(&self) -> &[Cell] {
        self.as_ref()
    }
}
const impl BorrowMut<[Cell]> for Buffer {
    fn borrow_mut(&mut self) -> &mut [Cell] {
        self.as_mut()
    }
}
impl Debug for Buffer {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "[")?;
        if self.width > 0 {
            if f.alternate() {
                writeln!(f)?;
                /*
                    WARNING

                    Compound types becoming enormous as the entire `fmt::Debug` width is applied to each item individually.
                    For tuples and structs define padding and precision arguments manually to improve readability.
                */
                let width = f.width().unwrap_or_else(|| {
                    // Conditionally calculate the longest item by default.
                    self.iter()
                        .map(|i| format!("{i:?}").len())
                        .max()
                        .unwrap_or(0)
                });
                let precision = f.precision().unwrap_or(2);
                for mut row in self.rows().map(Iterator::peekable) {
                    write!(f, "    [")?;
                    while let Some(item) = row.next() {
                        write!(f, " {item:width$.precision$?}")?;
                        if row.peek().is_some() {
                            write!(f, ",")?;
                        }
                    }
                    writeln!(f, "]")?;
                }
            } else {
                for row in self.rows() {
                    f.debug_list().entries(row).finish()?;
                }
            }
        }
        write!(f, "]")
    }
}

impl Display for Buffer {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.height == 0 || self.width == 0 {
            return Ok(());
        }

        for y in 0..self.height {
            if y > 0 {
                f.write_char('\n')?;
            }

            let start = y as usize * self.width as usize;
            let end = start + self.width as usize;

            for cell in &self.inner[start..end] {
                write!(f, "{cell:?}")?;
            }
        }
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
    use crate::{Arena, Painter, Surface};
    use super::*;

    fn buf(rows: [&str; 4]) -> Buffer {
        Buffer::from_lines(rows)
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
        b.scroll_region(1, 2, 1);
        assert_eq!(b, buf(["aaa", "ccc", "   ", "ddd"]));
    }

    #[test]
    fn buffers_larger_than_u16_cells() {
        // 500 × 200 = 100,000 cells > u16::MAX.
        let mut buffer = Buffer::new(500, 200);
        assert_eq!(buffer.len(), 100_000);

        let mut arena = Arena::new();
        // Writes in the region beyond cell index 65,535 must land correctly.
        buffer.set_line(199, "bottom row", None);
        buffer.set_grapheme((490u16, 150u16), Grapheme::inline('中'), None);
        assert_eq!(buffer[(0u16, 199u16)].as_cluster_or(" "), ("b"));
        assert_eq!(buffer[(490u16, 150u16)].as_cluster_or(" "), ("中"));
        // The drawing context takes the same index path.
        let mut surface = Surface {
            buffer: &mut buffer,
            arena: &mut arena,
        };
        let mut ctx = Painter::new(&mut surface);
        (ctx).text(Point::new(3, 180), "deep write").unwrap();
        assert_eq!(buffer[(3u16, 180u16)].as_cluster_or(" "), ("d"));

        // Content-preserving resize across the u16 boundary.
        buffer.resize(Size::new(400, 180));
        assert_eq!(buffer.len(), 72_000);
        assert_eq!(buffer[(3u16, 179u16)].as_cluster_or(" "), (" "));
    }

}
