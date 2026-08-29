use super::*;
use crate::{Border, FontStyle, FontWeight, Source, Surface, SurfaceMut, TextDecoration};
use ansi::{Attribute, Color, PartialStyle, Style};
use geometry::{Bounded, Contains, Intersect, Outer, Point, Rect, Translate};
use maybe::Maybe;
use number::{Max, Zero};
use std::io;
use thiserror::Error;
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Error)]
pub enum PainterError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("failed to draw character")]
    Char,
    #[error("failed to draw text")]
    Text,
    #[error("failed to draw")]
    Draw,
    #[error("other error")]
    Other,
}

pub struct Painter<'a, S: Surface> {
    pub clip: Rect,
    pub origin: Point,
    pub style: PartialStyle,
    surface: &'a mut S,
    error: Option<PainterError>,
}

impl<'a, S: Surface> Painter<'a, S> {
    pub fn new(surface: &'a mut S) -> Self {
        let clip = surface.bounds().unwrap_or(Rect::MAX);
        Self {
            surface,
            clip,
            origin: Point::ZERO,
            style: PartialStyle::None,
            error: None,
        }
    }

    /// Record an error for later retrieval.
    fn fail(&mut self, error: PainterError) {
        if self.error.is_none() {
            self.error = Some(error);
        }
    }

    /// Convert the given value to an absolute point.
    fn to_absolute<T: Translate<Point>, I: Into<T>>(&self, value: I) -> T {
        value.into().translate(&self.origin)
    }

    fn resolve_style(&self) -> Option<Style> {
        if self.style.is_some() {
            Some(self.style.into())
        } else {
            None
        }
    }

    /// Duplicates the current painter.
    ///
    /// The current state is copied.
    ///
    /// # Returns
    ///
    /// A new painter with the same state as `self`.
    pub fn save(&mut self) -> Painter<'_, S> {
        Painter {
            surface: &mut *self.surface,
            clip: self.clip,
            origin: self.origin,
            style: self.style,
            error: None,
        }
    }

    /// Execute a closure inside a `save`/`restore` pair.
    ///
    /// The current state is saved before the closure is called, and restored
    /// afterwards. This is useful for temporary modifications without having
    /// to manually manage the stack.
    ///
    /// # Arguments
    ///
    /// * `f` – A closure that receives `&mut Self`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    ///
    /// # Panics
    ///
    /// This method will panic if the internal state stack cannot hold another
    /// entry (implementation‑specific).
    pub fn with(&mut self, f: impl FnOnce(&mut Painter<'_, S>)) -> &mut Self {
        let mut child = self.save();
        f(&mut child);
        let err = child.error.take();
        if let Some(e) = err {
            self.fail(e);
        }
        self
    }

    pub fn try_with<R, E: Into<PainterError>>(
        &mut self,
        f: impl FnOnce(&mut Painter<'_, S>) -> Result<R, E>,
    ) -> &mut Self {
        let mut child = self.save();
        let result = f(&mut child);
        if let Some(error) = child.error.take() {
            self.fail(error);
        }
        if let Err(e) = result {
            self.fail(e.into());
        }
        self
    }

    /// Execute a closure inside a translated and clipped region.
    ///
    /// The origin is translated to `rect.min` and the clipping rectangle is set to
    /// the intersection of the previous clip and the given rectangle's size. This
    /// is a convenient way to draw inside a "sub‑region".
    ///
    /// # Arguments
    ///
    /// * `rect` – The region to isolate.
    /// * `f` – A closure that receives `&mut Self` and performs drawing inside the region.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    ///
    /// # Notes
    ///
    /// The translation and clipping are temporary, applied via `with`. After the
    /// closure returns, the previous translation and clip are restored.
    pub fn within(&mut self, rect: impl Bounded, f: impl FnOnce(&mut Painter<'_, S>)) -> &mut Self {
        self.with(|p| {
            p.translate(rect.min()).intersect(rect.size());
            f(p);
        })
    }

    /// Finish the painter and return any error.
    ///
    /// # Returns
    ///
    /// An error if any operation failed, or `Ok(())` if all operations succeeded.
    pub fn finish(&mut self) -> Result<(), PainterError> {
        if let Some(e) = self.error.take() {
            Err(e)
        } else {
            Ok(())
        }
    }

    /// Clear the entire clipping region using the default background.
    ///
    /// This is a shorthand for `self.blank(self.clip)`.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying blank operation fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn clear(&mut self) -> &mut Self {
        self.fill(self.clip, ' ')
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
        self.origin = point.into();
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
        self.clip = bounds.rect().translate(&self.origin);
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
        self.origin += point.into();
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
        self.clip = self.clip.intersect(&bounds.translate(&self.origin));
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
    pub fn fill(&mut self, rect: impl Bounded, char: impl Source) -> &mut Self {
        let rect: Rect = self.to_absolute(rect.rect());
        if let Some(rect) = self.clip.try_intersect(&rect) {
            let style = self.resolve_style();
            if let Err(error) = self.surface.fill(rect, char, style) {
                self.fail(error);
            }
        }
        self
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
    pub fn text(&mut self, position: impl Into<Point>, text: &str) -> &mut Self {
        let position: Point = self.to_absolute(position);
        let (clip, style) = (self.clip, self.resolve_style());

        if clip.contains(&position) {
            if let Err(error) =
                self.surface
                    .text(position..Point::new(clip.right(), position.y), text, style)
            {
                self.fail(error);
            }
        }
        self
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
    pub fn put(&mut self, position: impl Into<Point>, char: impl Source) -> &mut Self {
        let position: Point = self.to_absolute(position);
        let width = char.display_width();
        if width == 0 {
            return self;
        }
        let (clip, style) = (self.clip, self.resolve_style());
        if !clip.contains(&position) || position.x.saturating_add(width as u16) > clip.right() {
            return self;
        }
        if let Err(e) = self.surface.put(position, char, style) {
            self.fail(PainterError::from(e));
        }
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
        self.style.foreground = color.into();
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
        self.style.background = background.into();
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
        self.style.attributes = attributes.into();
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
        self.style.insert(attributes);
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
        self.style.remove(attributes);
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
        self.style = PartialStyle::None;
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
        self.style = style.into();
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
    pub fn outline(&mut self, rect: impl Bounded, border: Border) -> &mut Self {
        if rect.is_empty() {
            return self;
        }
        let border = border.into_symbols();
        let (l, t) = (rect.left(), rect.top());
        let r = rect.right().saturating_sub(1);
        let b = rect.bottom().saturating_sub(1);
        match (rect.width(), rect.height()) {
            (1, 1) => self.put(rect.origin(), border.top_left),
            (_, 1) => self.horizontal_line(rect.top_left(), rect.width(), border.top), // was bottom
            (1, _) => self.vertical_line(rect.top_left(), rect.height(), border.left), // was vertical
            (w, h) => self
                .horizontal_line((l + 1, t), w - 2, border.top) // was bottom
                .horizontal_line((l + 1, b), w - 2, border.bottom)
                .vertical_line((l, t + 1), h - 2, border.left) // was vertical
                .vertical_line((r, t + 1), h - 2, border.right), // was vertical
                                                                                        // ... corners unchanged
        }
    }

    /// Draw a border (four corners, top, bottom, left, right).
    ///
    /// The interior of the rectangle
    /// is left untouched (use `fill` to fill it).
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle to border.
    ///
    /// # Errors
    ///
    /// Returns an error if any underlying character draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn border(&mut self, rect: impl Bounded, border: Border) -> &mut Self {
        self.outline(rect, border)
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
    ) -> &mut Self {
        let position = position.into();
        self.fill(Rect::bounds(position.x, position.y, width, 1), char)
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
    ) -> &mut Self {
        let position = position.into();
        self.fill(Rect::bounds(position.x, position.y, 1, height), char)
    }
}
impl<'a, S: SurfaceMut> Painter<'a, S> {
    pub fn surface(&mut self) -> &mut S {
        self.surface
    }
}
impl<S: Surface> std::fmt::Debug for Painter<'_, S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter")
            .field("clip", &self.clip)
            .field("origin", &self.origin)
            .field("style", &self.style)
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}
