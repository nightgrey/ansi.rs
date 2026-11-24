use crate::{BorderStyle, GraphemeError, GraphemeSource, GraphemeSources};
use ansi::{Attribute, Color, PartialStyle};
use geometry::{Bounded, Intersect, Outer, Point, Rect, Translate};
use smallvec::SmallVec;
use std::ops::BitOrAssign;
use thiserror::Error;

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
    Other,
    
    #[error("Grapheme")]
    Grapheme
}

impl From<GraphemeError> for PainterError {
    fn from(value: GraphemeError) -> Self {
        PainterError::Grapheme
    }
}

/// The paint state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PainterState {
    // The current clip, in absolute surface coordinates.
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

pub trait BasePaintContext {
    /// Returns the bounds of the paint context.
    fn bounds(&self) -> Rect;
    /// Returns the current state.
    fn state(&self) -> &PainterState;
    /// Returns the current mutable state.
    fn state_mut(&mut self) -> &mut PainterState;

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
    fn fill(&mut self, rect: impl Bounded) -> Result<&mut Self, PainterError> {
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
    fn fill_with(
        &mut self,
        rect: impl Bounded,
        char: impl GraphemeSource,
    ) -> Result<&mut Self, PainterError>;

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
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl GraphemeSources,
    ) -> Result<&mut Self, PainterError>;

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
    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl GraphemeSource,
    ) -> Result<&mut Self, PainterError>;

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
    fn border(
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
    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        width: u16,
        char: impl GraphemeSource,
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
    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        height: u16,
        char: impl GraphemeSource,
    ) -> Result<&mut Self, PainterError> {
        let position = position.into();
        self.fill_with(Rect::new(position.x, position.y, 1, height), char)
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
    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state_mut().translate += point.into();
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
    fn clip(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        self.state_mut().clip = self.state().clip.intersect(&bounds);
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
    fn style(&mut self, style: impl Into<PartialStyle>) -> &mut Self {
        self.state_mut().style.bitor_assign(style.into());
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
    fn foreground(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state_mut().style.foreground = color.into();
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
    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state_mut().style.background = background.into();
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
    fn attributes(&mut self, attributes: impl Into<Option<Attribute>>) -> &mut Self {
        self.state_mut().style.attributes = attributes.into();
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
    fn insert(&mut self, attributes: Attribute) -> &mut Self {
        self.state_mut().style.insert(attributes);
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
    fn remove(&mut self, attributes: Attribute) -> &mut Self {
        self.state_mut().style.remove(attributes);
        self
    }

    /// Sets the style to default.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn reset(&mut self) -> &mut Self {
        self.state_mut().style.reset();
        self
    }

    /// Sets the style to `None`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn none(&mut self) -> &mut Self {
        self.state_mut().style.clear();
        self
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
    fn clear(&mut self) -> Result<&mut Self, PainterError> {
        self.fill(self.state().clip)
    }
}
impl<T: BasePaintContext> BasePaintContext for &mut T {
    fn bounds(&self) -> Rect {
        BasePaintContext::bounds(*self)
    }

    fn state(&self) -> &PainterState {
        BasePaintContext::state(*self)
    }

    fn state_mut(&mut self) -> &mut PainterState {
        BasePaintContext::state_mut(*self)
    }

    fn fill_with(
        &mut self,
        rect: impl Bounded,
        char: impl GraphemeSource,
    ) -> Result<&mut Self, PainterError> {
        BasePaintContext::fill_with(*self, rect, char)?;
        Ok(self)
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl GraphemeSources,
    ) -> Result<&mut Self, PainterError> {
        BasePaintContext::text(*self, position, text)?;
        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl GraphemeSource,
    ) -> Result<&mut Self, PainterError> {
        BasePaintContext::put(*self, position, char)?;
        Ok(self)
    }
}
pub trait PaintContext: BasePaintContext {
    fn stack(&self) -> &SmallVec<PainterState, 4>;
    fn stack_mut(&mut self) -> &mut SmallVec<PainterState, 4>;

    /// Save the current state onto the stack.
    fn save(&mut self) {
        let state = self.state().clone();
        self.stack_mut().push(state);
    }

    /// Restore a state previously saved onto the stack.
    fn restore(&mut self) {
        *self.state_mut() = self.stack_mut().pop().expect("unbalanced pop");
    }

    /// Do graphics operations with the context state saved and then restored.
    ///
    /// Equivalent to [`save`], calling `f`, then
    /// [`restore`]. See those methods for more details.
    ///
    /// [`restore`]: Self::restore
    /// [`save`]: Self::state
    fn with(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<(), PainterError>,
    ) -> Result<(), PainterError> {
        self.save();
        let result = f(&mut *self);
        self.restore();
        result
    }
}
impl<T: PaintContext> PaintContext for &mut T {
    fn stack(&self) -> &SmallVec<PainterState, 4> {
        PaintContext::stack(*self)
    }

    fn stack_mut(&mut self) -> &mut SmallVec<PainterState, 4> {
        PaintContext::stack_mut(*self)
    }
}
pub trait InlinePaintContext: BasePaintContext + Clone + Copy {
    /// Return a copy of this paint context with the current state.
    fn save(&self) -> Self;

    /// Do graphics operations with the context state saved and then restored.
    ///
    /// Equivalent to [`save`], calling `f`, then
    /// [`restore`]. See those methods for more details.
    ///
    /// [`restore`]: Self::restore
    /// [`save`]: Self::state
    fn with(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<(), PainterError>,
    ) -> Result<(), PainterError> {
        f(&mut self.save())
    }
}
