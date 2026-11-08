use super::*;
use crate::{BorderStyle, Source, Sources, Surface};
use ansi::{Attribute, Color, PartialStyle, Style};
use geometry::{Bounded, Bounds, Contains, Intersect, Outer, Point, Rect, Size, Translate};
use maybe::Maybe;
use smallvec::SmallVec;
use std::ops::BitOrAssign;
use thiserror::Error;
use unicode_width::UnicodeWidthChar;

/// An error from a drawing operation.
///
/// No operation in the current pipeline can actually fail yet — the type
/// exists so surfaces that can (a locked region, a failed measure) can be
/// added without changing every signature.
#[derive(Debug, Error)]
pub enum PainterError {
    /// A function was passed an invalid input.
    #[error("A function was passed an invalid input.")]
    Input,
    /// Something else went wrong.
    #[error("An error occured.")]
    Other(#[from] Box<dyn std::error::Error>),
}

/// The drawing state carried by a [`RenderContext`] stack frame.
///
/// Structurally identical to [`PainterState`](super::PainterState) — one of
/// them is redundant if both APIs survive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PainterState {
    /// The current clip, in absolute surface coordinates.
    pub clip: Rect,
    /// The current coordinate origin, applied to every drawing call.
    pub translate: Point,
    /// The current style.
    pub style: PartialStyle,
}

impl PainterState {
    pub fn new(clip: impl Bounded) -> Self {
        Self {
            clip: clip.rect(),
            ..Default::default()
        }
    }
}

/// A drawing context over a [`Surface`], carrying the state that
/// drawing methods need: the clip region, the coordinate origin, and the
/// current style.
///
/// Every drawing call is translated through the origin and clipped
/// against the clip region before reaching the surface.
pub struct Painter<'a, S: Surface = BufferSurface<'a>, const N: usize = 4> {
    /// The current clip, origin, and style.
    pub state: PainterState,
    stack: SmallVec<PainterState, N>,
    /// The target being painted into.
    surface: &'a mut S,
}

impl<'a, S: Surface> Painter<'a, S> {
    pub fn new(surface: &'a mut S) -> Self {
        Self {
            state: PainterState::new(surface.bounds()),
            stack: SmallVec::new(),
            surface,
        }
    }
}

impl<'a, S: Surface, const N: usize> Painter<'a, S, N> {
    /// A painter over `surface`, clipped to its bounds with the default
    /// (empty) style and the origin at `(0, 0)`.
    pub fn with_capacity(surface: &'a mut S, capacity: usize) -> Painter<'a, S, N> {
        Self {
            state: PainterState::new(surface.bounds()),
            stack: SmallVec::with_capacity(capacity),
            surface,
        }
    }
    /// Save the current state onto the stack.
    pub fn save(&mut self) {
        self.stack.push(self.state);
    }

    /// Restore a state previously saved onto the stack.
    pub fn restore(&mut self) {
        self.state = self.stack.pop().expect("unbalanced pop");
    }

    /// Do graphics operations with the context state saved and then restored.
    ///
    /// Equivalent to [`save`], calling `f`, then
    /// [`restore`]. See those methods for more details.
    ///
    /// [`restore`]: Self::restore
    /// [`save`]: Self::state
    pub fn with(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<(), PainterError>,
    ) -> Result<(), PainterError> {
        self.save();
        let result = f(&mut *self);
        self.restore();
        result
    }

    /// Fill the entire clipping region with a space, in the current style.
    ///
    /// This is a shorthand for [`fill`](Self::fill) of the clip itself.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying fill fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn clear(&mut self) -> Result<&mut Self, PainterError> {
        self.fill(self.state.clip)
    }

    /// Translate the coordinate system by the given point offset.
    ///
    /// All subsequent drawing operations will be offset by the cumulative translation.
    /// This is additive – calling `translate` twice sums the offsets.
    ///
    /// # Arguments
    ///
    /// * `point` – An offset to apply to the origin.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state.translate += point.into();
        self
    }

    /// Intersect the current clipping rectangle with the given rectangle.
    ///
    /// After calling this method, all drawing operations will be clipped to the intersection
    /// of the previous clip and `rect`. This is applied in addition to any existing clip.
    ///
    /// # Arguments
    ///
    /// * `rect` – A rectangle to intersect with the current clip region.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn clip(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        self.state.clip = self.state.clip.intersect(&bounds);
        self
    }

    /// Merges the current style with the given style.
    ///
    /// # Arguments
    ///
    /// * `style` – A `Style` value.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn style(&mut self, style: impl Into<PartialStyle>) -> &mut Self {
        self.state.style.bitor_assign(style.into());
        self
    }

    /// Set the foreground color for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `color` – A `Color` value, or `None` to reset to the default color.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn foreground(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state.style.foreground = color.into();
        self
    }

    /// Set the background color for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `background` – A `Color` value, or `None` to reset to the default background.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state.style.background = background.into();
        self
    }

    /// Set the text attributes for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `attributes` – A set of `Attribute` values.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn attributes(&mut self, attributes: impl Into<Option<Attribute>>) -> &mut Self {
        self.state.style.attributes = attributes.into();
        self
    }

    /// Add text attributes for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `attributes` – A set of `Attribute` values.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn insert(&mut self, attributes: Attribute) -> &mut Self {
        self.state.style.insert(attributes);
        self
    }

    /// Remove text attributes for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `attributes` – A set of `Attribute` values.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn remove(&mut self, attributes: Attribute) -> &mut Self {
        self.state.style.remove(attributes);
        self
    }

    /// Sets the style to default.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn reset(&mut self) -> &mut Self {
        self.state.style.reset();
        self
    }

    /// Sets the style to `None`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn none(&mut self) -> &mut Self {
        self.state.style.clear();
        self
    }

    /// Draw a filled rectangle at the given position and size.
    ///
    /// The rectangle is filled using the current foreground and background colors.
    /// It is clipped to the current clipping region.
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails (e.g., out of bounds on a buffer).
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn fill(&mut self, rect: impl Bounded) -> Result<&mut Self, PainterError> {
        self.fill_with(rect, ' ')
    }

    /// Draw a filled rectangle at the given position and size.
    ///
    /// The rectangle is filled using the current foreground and background colors.
    /// It is clipped to the current clipping region.
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails (e.g., out of bounds on a buffer).
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn fill_with(
        &mut self,
        rect: impl Bounded,
        char: impl Source,
    ) -> Result<&mut Self, PainterError> {
        let rect: Rect = self.to_absolute(rect.rect());
        if let Some(rect) = self.state.clip.try_intersect(&rect) {
            let style = self.resolve_style();
            self.surface.fill(rect, char, style)?;
        }

        Ok(self)
    }

    /// Draw a string of text starting at the given position until the end of the row.
    ///
    /// The text is drawn using the current font style, weight, colors, and decoration.
    /// The operation is clipped to the current clipping region and respects the row.
    ///
    /// # Arguments
    ///
    /// * `position` – The top‑left corner of the first character.
    /// * `text` – The string to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    pub fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl Sources,
    ) -> Result<&mut Self, PainterError> {
        let position: Point = self.to_absolute(position.into());
        let (clip, style) = (self.state.clip, self.resolve_style());

        if clip.contains(&position) {
            self.surface
                .text(position..Point::new(clip.right(), position.y), text, style)?;
        }
        Ok(self)
    }

    /// Draw a character (or grapheme) at the given position.
    ///
    /// # Arguments
    ///
    /// * `position` – The character position.
    /// * `source` – The character or grapheme to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    pub fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl Source,
    ) -> Result<&mut Self, PainterError> {
        let position: Point = self.to_absolute(position.into());
        let width = char.display_width();
        if width == 0 {
            return Ok(self);
        }
        let (clip, style) = (self.state.clip, self.resolve_style());
        if !clip.contains(&position) || position.x.saturating_add(width as u16) > clip.right() {
            return Ok(self);
        }
        self.surface.put(position, char, style)?;
        Ok(self)
    }

    /// Draw the outline of a rectangle using the current border style.
    ///
    /// The outline is drawn by placing characters on the perimeter of the given rectangle.
    /// The interior is not filled.
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle whose border is to be drawn.
    ///
    /// # Details
    ///
    /// This method handles the special cases of small rectangles:
    /// - If `rect.height() == 1`, only the top horizontal line is drawn.
    /// - If `rect.height() == 2`, both top and bottom lines are drawn.
    /// - If `rect.height() > 2`, vertical lines are also drawn between top and bottom.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the underlying draw calls fail.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn border(
        &mut self,
        rect: impl Bounded,
        border: BorderStyle,
    ) -> Result<&mut Self, PainterError> {
        if rect.is_degenerate() {
            return Ok(self);
        }

        let border = border.into_symbols();

        let (left, top) = (rect.left(), rect.top());
        let (right, bottom) = (
            rect.right().saturating_sub(1),
            rect.bottom().saturating_sub(1),
        );

        match (rect.width(), rect.height()) {
            (1, 1) => self.put(rect.origin(), border.top_left),
            (_, 1) => self.horizontal_line(rect.top_left(), rect.width(), border.top),
            (1, _) => self.vertical_line(rect.top_left(), rect.height(), border.left),
            (w, h) => self
                .put((left, top), border.top_left)?
                .horizontal_line((left + 1, top), w - 2, border.top)?
                .vertical_line((left, top + 1), h - 2, border.left)?
                .put((left, bottom), border.bottom_left)?
                .horizontal_line((left + 1, bottom), w - 2, border.bottom)?
                .put((right, bottom), border.bottom_right)?
                .vertical_line((right, top + 1), h - 2, border.right)?
                .put((right, top), border.top_right),
        }
    }

    /// Draw a horizontal line from `position` to the right, `n` characters long.
    ///
    /// This is a [`fill_with`](Self::fill_with) of a `n × 1` rectangle.
    ///
    /// # Arguments
    ///
    /// * `position` – The starting point (left end) of the line.
    /// * `width` – The number of characters of the line.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying rectangle draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        width: u16,
        char: impl Source,
    ) -> Result<&mut Self, PainterError> {
        let position = position.into();
        self.fill_with(Rect::new(position.x, position.y, width, 1), char)
    }

    /// Draw a vertical line from `position` downwards, `n` characters long.
    ///
    /// This is a [`fill_with`](Self::fill_with) of a `1 × n` rectangle.
    ///
    /// # Arguments
    ///
    /// * `position` – The starting point (top end) of the line.
    /// * `height` – The number of characters (height) of the line.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying rectangle draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        height: u16,
        char: impl Source,
    ) -> Result<&mut Self, PainterError> {
        let position = position.into();
        self.fill_with(Rect::new(position.x, position.y, 1, height), char)
    }

    fn to_absolute<T: Translate<Point>>(&self, value: T) -> T {
        value.translate(&self.state.translate)
    }

    fn resolve_style(&self) -> Option<Style> {
        if self.state.style.is_some() {
            Some(self.state.style.into())
        } else {
            None
        }
    }
}

impl<'a, S: Surface, const N: usize> Bounded for Painter<'a, S, N> {
    fn min_x(&self) -> u16 {
        Bounded::min_x(&self.state.clip)
    }

    fn min_y(&self) -> u16 {
        Bounded::min_y(&self.state.clip)
    }

    fn max_x(&self) -> u16 {
        Bounded::max_x(&self.state.clip)
    }

    fn max_y(&self) -> u16 {
        Bounded::max_y(&self.state.clip)
    }

    fn min(&self) -> Point {
        Bounded::min(&self.state.clip)
    }

    fn max(&self) -> Point {
        Bounded::max(&self.state.clip)
    }

    fn width(&self) -> u16 {
        Bounded::width(&self.state.clip)
    }

    fn height(&self) -> u16 {
        Bounded::height(&self.state.clip)
    }

    fn area(&self) -> usize {
        Bounded::area(&self.state.clip)
    }

    fn is_degenerate(&self) -> bool {
        Bounded::is_degenerate(&self.state.clip)
    }

    fn rect(&self) -> Rect {
        Bounded::rect(&self.state.clip)
    }

    fn bounds(&self) -> Bounds {
        Bounded::bounds(&self.state.clip)
    }

    fn origin(&self) -> Point {
        Bounded::origin(&self.state.clip)
    }

    fn size(&self) -> Size {
        Bounded::size(&self.state.clip)
    }
}

impl<'a, S: Surface, const N: usize> std::fmt::Debug for Painter<'a, S, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter")
            .field("clip", &self.state.clip)
            .field("translate", &self.state.translate)
            .field("style", &self.state.style)
            .finish_non_exhaustive()
    }
}
