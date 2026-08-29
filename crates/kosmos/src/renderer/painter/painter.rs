use super::*;
use crate::{Border, DrawingContext, DrawingContextError, FontStyle, FontWeight, TextDecoration};
use ansi::{Attribute, Color, PartialStyle, Style};
use geometry::{Bounded, Contains, Intersect, Outer, Point, Rect, Translate};
use maybe::Maybe;
use number::{Max, Zero};
use unicode_width::UnicodeWidthChar;
use std::io;
use thiserror::Error;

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

#[derive(Debug)]
pub struct Painter<'a, S: Surface> {
    pub clip: Rect,
    pub origin: Point,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub attributes: Option<Attribute>,
    pub border: Option<Border>,
    surface: &'a mut S,
    error: Option<PainterError>,
}

impl<'a, S: Surface> Painter<'a, S> {
    pub fn new(surface: &'a mut S) -> Self {
        let clip = surface.default_clip().unwrap_or(Rect::MAX);
        Self {
            surface,
            clip,
            origin: Point::ZERO,
            foreground: None,
            background: None,
            attributes: None,
            border: None,
            error: None,
        }
    }

    /// Record an error for later retrieval.
    fn fail(&mut self, error: PainterError) -> &mut Self {
        self.error = Some(error);
        self
    }

    /// Convert the given value to an absolute point.
    fn to_absolute<T: Translate<Point>, I: Into<T>>(&self, value: I) -> T {
        value.into().translate(&self.origin)
    }

    fn resolve_clip(&self, rect: impl Into<Option<Rect>>) -> Rect {
        rect.into().unwrap_or(self.clip)
    }

    fn resolve_style(&self) -> Option<Style> {
        if self.attributes.is_some()  ||self.background.is_some() || self.foreground.is_some() {
            Some(Style {
                attributes: self.attributes.unwrap_or_default(),
                background: self.background.unwrap_or_default(),
                foreground: self.foreground.unwrap_or_default()
            })
        } else {
            None
        }
    }

    fn resolve_partial_style(&self) -> Option<PartialStyle> {
        if self.attributes.is_some() || self.background.is_some() || self.foreground.is_some() {
            Some(PartialStyle {
                attributes: self.attributes,
                background: self.background,
                foreground: self.foreground
            })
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
            foreground: self.foreground,
            background: self.background,
            attributes: self.attributes,
            border: self.border,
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

    pub fn try_with<R, E>(
        &mut self,
        f: impl FnOnce(&mut Painter<'_, S>) -> Result<R, E>,
    ) -> &mut Self {
        let mut child = self.save();
        let result = f(&mut child);
        let error = child.error;

        if let Some(error) = error {
            self.fail(error);
        }
        if result.is_err() {
            self.fail(PainterError::Other);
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
    pub fn within(
        &mut self,
        rect: impl Into<Option<Rect>>,
        f: impl FnOnce(&mut Painter<'_, S>),
    ) -> &mut Self {
        let rect = self.resolve_clip(rect);
        self.with(|p| {
            p.translate(rect.min).intersect(rect.size());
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
        self.fill(self.clip)
    }

    /// Set the surface of the painter.
    ///
    /// All subsequent drawing operations will be on the given `surface`.
    ///
    /// # Arguments
    ///
    /// - `surface` - The new surface.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn surface<S2: Surface>(&mut self, surface: &'a mut S2) -> Painter<'a, S2> {
        Painter {
            surface,
            clip: self.clip,
            origin: self.origin,
            foreground: self.foreground,
            background: self.background,
            attributes: self.attributes,
            border: self.border,
            error: self.error.take(),
        }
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
    pub fn fill(&mut self, rect: impl Into<Option<Rect>>) -> &mut Self {
        let rect: Rect = self.to_absolute(self.resolve_clip(rect));
        if let Some(clipped) = self.clip.try_intersect(&rect) {
            let style = self.resolve_style();
            if let Err(error) = self.surface.fill(clipped, ' ', style) {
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
            if let Err(error) = self.surface.text(
                position..Point::new(clip.right(), position.y),
                text,
                style,
            ) {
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
    pub fn put(&mut self, position: impl Into<Point>, char: char) -> &mut Self {
        let position: Point = self.to_absolute(position);
        let width = char.width().unwrap_or(0);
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

    /// Set the border style for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `border` – A `Border` value, or `None` to use the default (no border).
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn border(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.border = border.into();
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
        self.foreground = color.into();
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
        self.background = background.into();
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
        self.attributes = attributes.into();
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
        match self.attributes.as_mut() {
            Some(a) => a.insert(attributes),
            None => self.attributes = Some(attributes)
        };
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
        match self.attributes.as_mut() {
            Some(a) => a.remove(attributes),
            None => ()
        };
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


    /// Set the style for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `style` – A `Style` value.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn style(&mut self, style: impl Into<Option<PartialStyle>>) -> &mut Self {
        if let Some(style) = style.into() {
            self.attributes = style.attributes;
            self.foreground = style.foreground;
            self.background = style.background;
        } else {
            self.attributes = None;
            self.foreground = None;
            self.background = None;
        }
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
    /// The border characters used are determined by the current border style,
    /// not the style of the interior.
    ///
    /// # Errors
    ///
    /// Returns an error if any of the underlying draw calls fail.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn outline(&mut self, rect: impl Into<Option<Rect>>) -> &mut Self {
        let rect = self.resolve_clip(rect);

        self.horizontal_line(rect.min, rect.width());

        if rect.height() > 1 {
            self.horizontal_line(Point::new(rect.left(), rect.bottom() - 1), rect.width());
        }

        if rect.height() > 2 {
            self.vertical_line(Point::new(rect.left(), rect.top() + 1), rect.height() - 2);
        }

        if rect.width() > 1 && rect.height() > 2 {
            self.vertical_line(
                Point::new(rect.right() - 1, rect.top() + 1),
                rect.height() - 2,
            );
        }

        self
    }

    /// Draw a rectangle with a full border (four corners, top, bottom, left, right).
    ///
    /// The border is drawn using the current border style. The interior of the rectangle
    /// is left untouched (use `fill` to fill it).
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle to border.
    ///
    /// # Border Symbol Selection
    ///
    /// The border style is obtained from the current state via `self.border_style`.
    /// If no style is set (`None`), the border symbols default to `Border::None`, which
    /// draws nothing. The border style provides four corner glyphs (top‑left, top‑right,
    /// bottom‑left, bottom‑right), a horizontal edge glyph, and a vertical edge glyph.
    ///
    /// # Note on Rectangle Dimensions
    ///
    /// The right and bottom edges are reduced by the border width so that the border
    /// does not overflow the original rectangle. This is particularly important when
    /// the border has a thickness greater than 1 character.
    ///
    /// # Errors
    ///
    /// Returns an error if any underlying character draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn borders(&mut self, rect: impl Into<Option<Rect>>) -> &mut Self {
        let rect = rect.into().unwrap_or(self.clip);
        let border = match self.border {
            Some(b) => b.into_symbols(),
            None => return self,
        };

        // Adjust the rectangle to the interior of the border.
        let left = rect.left();
        let top = rect.top();
        let right = rect.right().saturating_sub(border.right_width() as u16);
        let bottom = rect.bottom().saturating_sub(border.bottom_width() as u16);

        if right <= left || bottom <= top {
            return self;
        }

        // Corners
        self.put(Point::new(left, top), border.top_left);
        self.put(Point::new(right - 1, top), border.top_right);
        self.put(Point::new(left, bottom - 1), border.bottom_left);
        self.put(Point::new(right - 1, bottom - 1), border.bottom_right);

        // Top and bottom edges
        let x_start = left.saturating_add(border.left_width() as u16);
        let x_end = right.saturating_sub(border.right_width() as u16);
        for x in x_start..x_end {
            self.put(Point::new(x, top), border.top);
            self.put(Point::new(x, bottom - 1), border.bottom);
        }

        // Left and right edges
        let y_start = top.saturating_add(border.top_width() as u16);
        let y_end = bottom.saturating_sub(border.bottom_width() as u16);
        for y in y_start..y_end {
            self.put(Point::new(left, y), border.left);
            self.put(Point::new(right - 1, y), border.right);
        }

        self
    }

    /// Draw a horizontal line from `position` to the right, `n` characters long.
    ///
    /// This is equivalent to `self.rect(Rect::new(position.x, position.y, n, 1))`.
    ///
    /// # Arguments
    ///
    /// * `position` – The starting point (left end) of the line.
    /// * `n` – The number of characters (width) of the line.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying rectangle draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn horizontal_line(&mut self, position: impl Into<Point>, width: u16) -> &mut Self {
        let position = position.into();
        self.fill(Rect::bounds(position.x, position.y, width, 1))
    }

    /// Draw a vertical line from `position` downwards, `n` characters long.
    ///
    /// This is equivalent to `self.rect(Rect::new(position.x, position.y, 1, n))`.
    ///
    /// # Arguments
    ///
    /// * `position` – The starting point (top end) of the line.
    /// * `n` – The number of characters (height) of the line.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying rectangle draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    pub fn vertical_line(&mut self, position: impl Into<Point>, height: u16) -> &mut Self {
        let position = position.into();
        self.fill(Rect::bounds(position.x, position.y, 1, height))
    }

}
impl<'a, S: SurfaceMut> Painter<'a, S> {
    pub fn as_surface(&mut self) -> &mut S {
        self.surface
    }
}