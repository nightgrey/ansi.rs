use super::*;
use crate::{Border, FontStyle, FontWeight, PaintSurface, Source, Sources, TextDecoration};
use ansi::{Attribute, Color, PartialStyle, Style};
use geometry::{Bounded, Contains, Intersect, Outer, Point, Rect, Translate};
use maybe::Maybe;
use number::Zero;
use thiserror::Error;
use unicode_width::UnicodeWidthChar;

/// [`Painter`]'s drawing state
///
/// Paired with [`Painter::save`] and [`Painter::restore`], this lets a
/// caller nest coordinate/clip/style changes.
#[derive(Clone, Copy, Debug, Default)]
pub struct PainterState {
    pub clip: Rect,
    pub origin: Point,
    pub style: PartialStyle,
}


#[derive(Clone, Copy)]
pub struct Painter<S> {
    pub state: PainterState,
    surface: S,
}

impl<S: PaintSurface> Painter<S> {
    pub fn new(surface: S) -> Self {
        Self {
            state: PainterState {
                clip: surface.bounds(),
                origin: Point::ZERO,
                style: PartialStyle::None,
            },
            surface
        }
    }

    /// Capture the drawing state (clip, origin, style) without touching the
    /// surface.
    ///
    /// This is how nesting is expressed. An alternative, deriving a child
    /// painter that reborrows the surface, changes the surface type at every
    /// level (`Painter<S>` becomes `Painter<&mut S>`, then `Painter<&mut
    /// &mut S>`, and so on). That grows the type on each recursive step and
    /// makes a tree walk fail to monomorphize. Snapshotting the `Copy` state
    /// instead keeps the entire walk on a single `Painter<S>`.
    ///
    /// # Returns
    ///
    /// A copy of the current drawing state.
    pub fn save(&self) -> PainterState {
        self.state
    }

    /// Restore a state previously returned by [`Self::save`].
    ///
    /// # Arguments
    ///
    /// * `state` – The snapshot to restore.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn restore(&mut self, state: PainterState) -> &mut Self {
        self.state = state;
        self
    }

    /// Do graphics operations with the context state saved and then restored.
    ///
    /// Equivalent to [`save`], calling `f`, then
    /// [`restore`]. See those methods for more details.
    ///
    /// [`restore`]: Self::restore
    /// [`save`]: Self::save
    pub fn with(&mut self, f: impl FnOnce(&mut Self) -> Result<(), PaintError>) -> Result<(), PaintError> {
        let state = self.save();
        match f(self) {
            Ok(this) => {
                self.restore(state);
                Ok(this)
            }
            Err(this) => {
                self.restore(state);
                Err(PaintError::Other)
            }
        }
    }


    /// Clear the entire clipping region using the default background.
    ///
    /// This is a shorthand for `self.blank(self.state.clip)`.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying blank operation fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn clear(&mut self) -> Result<&mut Self, PaintError> {
        self.fill(self.state.clip)
    }

    /// Set the origin of the coordinate system. Unlike [`Self::translate`], this method overrides.
    ///
    /// All subsequent drawing operations will be offset by `point`.
    ///
    /// # Arguments
    ///
    /// * `point` – The new origin.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn origin(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state.origin = point.into();
        self
    }

    /// Sets the current clipping rectangle. Unlike [`Self::intersect`], this method overrides.
    ///
    /// After calling this method, all drawing operations will be clipped to this `bounds`.
    ///
    /// # Arguments
    ///
    /// * `rect` – The new clipping rectangle.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn clip(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        self.state.clip = bounds.rect().translate(&self.state.origin);
        self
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
        self.state.origin += point.into();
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
    pub fn intersect(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        self.state.clip = self.state.clip.intersect(&bounds.translate(&self.state.origin));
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
    pub fn fill(&mut self, rect: impl Bounded) -> Result<&mut Self, PaintError> {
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
    pub fn fill_with(&mut self, rect: impl Bounded, char: impl Source) -> Result<&mut Self, PaintError> {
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
    pub fn text(&mut self, position: impl Into<Point>, text: impl Sources) -> Result<&mut Self, PaintError> {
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
    pub fn put(&mut self, position: impl Into<Point>, char: impl Source) -> Result<&mut Self, PaintError> {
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
    pub fn add(&mut self, attributes: Attribute) -> &mut Self {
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

    /// Set the font weight to bold.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn bold(&mut self) -> &mut Self {
        self.add(Attribute::Bold)
    }

    /// Set the font style to italic.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn italic(&mut self) -> &mut Self {
        self.add(Attribute::Italic)
    }

    /// Reset both font style and weight to normal.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn normal(&mut self) -> &mut Self {
        self.remove(Attribute::Bold | Attribute::Italic)
    }

    /// Set the text decoration to underline.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn underline(&mut self) -> &mut Self {
        self.add(Attribute::Underline)
    }

    /// Set the text decoration to underline.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn no_underline(&mut self) -> &mut Self {
        self.remove(Attribute::Underline)
    }

    /// Set the text decoration to strikethrough.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn strikethrough(&mut self) -> &mut Self {
        self.add(Attribute::Strikethrough)
    }

    /// Set the text decoration to strikethrough.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn no_strikethrough(&mut self) -> &mut Self {
        self.remove(Attribute::Strikethrough)
    }

    /// Resets the style.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn reset(&mut self) -> &mut Self {
        self.state.style = PartialStyle::None;
        self
    }

    /// Set the style for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `style` – A `Style` value.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn style(&mut self, style: impl Into<PartialStyle>) -> &mut Self {
        self.state.style = style.into();
        self
    }

    /// Set the text decoration (underline, strikethrough, etc.) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `decoration` – A `TextDecoration` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        match decoration.into() {
            Some(decoration) => match decoration {
                TextDecoration::None => {
                    self.remove(Attribute::Underline | Attribute::Strikethrough)
                }
                TextDecoration::Underline => self.add(Attribute::Underline),
                TextDecoration::Strikethrough => self.add(Attribute::Strikethrough),
            },
            None => self.remove(Attribute::Underline | Attribute::Strikethrough),
        }
    }

    /// Set the font style (normal / italic / oblique) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `style` – A `FontStyle` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {
        match style.into() {
            Some(style) => match style {
                FontStyle::Normal => self.remove(Attribute::Italic),
                FontStyle::Italic => self.add(Attribute::Italic),
            },
            None => self.remove(Attribute::Italic),
        }
    }

    /// Set the font weight (thin / normal / bold / etc.) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `weight` – A `FontWeight` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        match weight.into() {
            Some(weight) => match weight {
                FontWeight::Normal => self.remove(Attribute::Bold),
                FontWeight::Bold => self.add(Attribute::Bold),
            },
            None => self.remove(Attribute::Bold),
        }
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
    pub fn border(&mut self, rect: impl Bounded, border: Border) -> Result<&mut Self, PaintError> {
        if rect.is_empty() {
            return Ok(self);
        }

        let border = border.into_symbols();

        let (left, top) = (rect.left(), rect.top());
        let (right, bottom) = (rect.right().saturating_sub(1), rect.bottom().saturating_sub(1));

        match (rect.width(), rect.height()) {
            (1, 1) => self.put(rect.origin(), border.top_left),
            (_, 1) => self.horizontal_line(rect.top_left(), rect.width(), border.top), // was bottom
            (1, _) => self.vertical_line(rect.top_left(), rect.height(), border.left), // was vertical
            (w, h) => {
                self
                    .put((left, top), border.top_left)?
                    .horizontal_line((left + 1, top), w - 2, border.top)? // was bottom
                    .put((left, bottom), border.bottom_left)?
                    .horizontal_line((left + 1, bottom), w - 2, border.bottom)?
                    .put((left, top), border.top_left)?
                    .vertical_line((left, top + 1), h - 2, border.left)? // was vertical
                    .put((right, top), border.top_right)?
                    .vertical_line((right, top + 1), h - 2, border.right)?
                    .put((right, bottom), border.bottom_right)
            },
        }
    }

    /// Draw a horizontal line from `position` to the right, `n` characters long.
    ///
    /// This is equivalent to `self.rect(Rect::new(position.x, position.y, n, 1))`.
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
    ) -> Result<&mut Self, PaintError> {
        let position = position.into();
        self.fill_with(Rect::bounds(position.x, position.y, width, 1), char)
    }

    /// Draw a vertical line from `position` downwards, `n` characters long.
    ///
    /// This is equivalent to `self.rect(Rect::new(position.x, position.y, 1, n))`.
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
    ) -> Result<&mut Self, PaintError> {
        let position = position.into();
        self.fill_with(Rect::bounds(position.x, position.y, 1, height), char)
    }
}

impl<S: PaintSurface> Painter<S> {
    fn to_absolute<T: Translate<Point>>(&self, value: T) -> T {
        value.translate(&self.state.origin)
    }

    fn resolve_style(&self) -> Option<Style> {
        if self.state.style.is_some() {
            Some(self.state.style.into())
        } else {
            None
        }
    }
}

impl<S: PaintSurface> std::fmt::Debug for Painter<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter")
            .field("clip", &self.state.clip)
            .field("origin", &self.state.origin)
            .field("style", &self.state.style)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Error, Clone)]
pub enum PaintError {
    #[error("failed to draw character")]
    Char,
    #[error("failed to draw text")]
    Text,
    #[error("failed to draw")]
    Draw,
    #[error("other error")]
    Other,
}
