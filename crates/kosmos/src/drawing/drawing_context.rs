use crate::{Border, FontStyle, FontWeight, Layout, Source, SourceWidth, TextDecoration};
use ansi::{Attribute, Color, Style};
use bon::Builder;
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
use maybe::Maybe;
use smallvec::SmallVec;
use std::io;
use std::ops::Deref;
use thiserror::Error;
use tinyvec::SliceVec;
use utils::NestedInfallibleMut;

#[derive(Debug, Error)]
pub enum DrawingContextError {
    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("failed to draw character")]
    Char,
    #[error("failed to draw text")]
    Text,
    #[error("failed to draw")]
    Draw,
}

impl From<DrawingContextError> for io::Error {
    fn from(value: DrawingContextError) -> Self {
        match value {
            DrawingContextError::Char => {
                Self::new(io::ErrorKind::InvalidData, "failed to draw character")
            }
            DrawingContextError::Text => {
                Self::new(io::ErrorKind::InvalidData, "failed to draw text")
            }
            DrawingContextError::Draw => Self::new(io::ErrorKind::InvalidData, "failed to draw"),
            DrawingContextError::Io(error) => error,
        }
    }
}

pub trait DrawingContextState: Clone + Default {
    fn clip(&self) -> Rect;
    fn origin(&self) -> Point;
    fn border_style(&self) -> Option<Border>;
    fn color(&self) -> Option<Color>;
    fn background(&self) -> Option<Color>;
    fn text_decoration(&self) -> Option<TextDecoration>;
    fn font_style(&self) -> Option<FontStyle>;
    fn font_weight(&self) -> Option<FontWeight>;
}

/// A trait representing a drawing context with matrix and style state management.
///
/// Implementors provide a state that holds all current drawing parameters (color, border,
/// font, clipping rectangles, transformation offsets, etc.) and allow the manipulation
/// of these parameters via a builder-like API. The context is designed for 2D terminal
/// graphics, but could be adapted for other backends.
///
/// # State Layer
///
/// The context maintains a current state (`Self::State`) and a stack of saved states.
/// The `save`/`restore` pair allows for temporary modifications, similar to a canvas
/// context in web graphics.
///
/// # Errors
///
/// Several methods return `Result` where the error type `Self::Error` is implementation‑defined.
/// For example, a rendering context might return an error when a buffer is too small.
///
/// # Examples
///
/// Basic usage:
///
/// ```ignore
/// fn example(ctx: &mut impl DrawingContext) -> Result<(), <impl DrawingContext as DrawingContext>::Error> {
///     ctx.save();
///     ctx.color(Color::Red);
///     ctx.fill(Rect::new(0, 0, 10, 10))?;
///     ctx.restore();
///     Ok(())
/// }
/// ```
pub trait DrawingContext<const N: usize = 16> {
    /// The error type returned by fallible drawing operations.
    type Error;

    /// The concrete type that holds the current drawing state (clip, color, fonts, etc.).
    type State: DrawingContextState;

    /// Returns an immutable reference to the current drawing state.
    fn state(&self) -> &Self::State;

    /// Returns a mutable reference to the current drawing state.
    fn state_mut(&mut self) -> &mut Self::State;

    /// Returns a slice of all saved states (the stack).
    fn stacks(&self) -> &[Self::State];

    /// Returns a mutable reference to a `SmallVec` of saved states.
    ///
    /// This is used internally by `save`/`restore` to push and pop states.
    fn stacks_mut(&mut self) -> &mut SmallVec<Self::State, N>;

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
    fn intersect(&mut self, rect: impl Into<Rect>) -> &mut Self;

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
    fn translate(&mut self, point: impl Into<Point>) -> &mut Self;

    /// Set the border style for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `border` – A `Border` value, or `None` to use the default (no border).
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn border_style(&mut self, border: impl Into<Option<Border>>) -> &mut Self;

    /// Set the foreground color for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `color` – A `Color` value, or `None` to reset to the default color.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn color(&mut self, color: impl Into<Option<Color>>) -> &mut Self;

    /// Set the background color for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `background` – A `Color` value, or `None` to reset to the default background.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self;

    /// Set the text decoration (underline, strikethrough, etc.) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `decoration` – A `TextDecoration` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self;

    /// Set the font style (normal / italic / oblique) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `style` – A `FontStyle` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self;

    /// Set the font weight (thin / normal / bold / etc.) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `weight` – A `FontWeight` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self;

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
    fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error>;

    /// Draw a string of text starting at the given position.
    ///
    /// The text is drawn using the current font style, weight, colors, and decoration.
    /// The operation is clipped to the current clipping region.
    ///
    /// # Arguments
    ///
    /// * `position` – The top‑left corner of the first character.
    /// * `text` – The string to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    ///
    /// # Returns
    ///
    /// On success, returns the number of characters actually drawn (may be less than
    /// `text.len()` if the text overflows the clip region).
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl AsRef<str>,
    ) -> Result<usize, Self::Error>;

    /// Draw a single character at the given position.
    ///
    /// # Arguments
    ///
    /// * `position` – The character position.
    /// * `ch` – The character to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    fn char(&mut self, position: impl Into<Point>, char: char) -> Result<(), Self::Error>;

    /// Draw a grapheme at the given position.
    ///
    /// # Arguments
    ///
    /// * `position` – The grapheme position.
    /// * `grapheme` – The grapheme to draw.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    fn grapheme(&mut self, position: impl Into<Point>, grapheme: impl SourceWidth) -> Result<(), Self::Error>;

    /// Save the current drawing state onto the state stack.
    ///
    /// The current state is cloned and pushed onto the stack. Future modifications to
    /// the context do not affect the saved state until `restore` is called.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn save(&mut self) -> &mut Self {
        let state = self.state().clone();
        self.stacks_mut().push(state);
        self
    }

    /// Restore the previous drawing state from the stack.
    ///
    /// Pops the most recently saved state from the stack and replaces the current
    /// state with it. This undoes all changes made since the corresponding `save`.
    ///
    /// If the stack is empty, this method does nothing.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn restore(&mut self) -> &mut Self {
        if let Some(previous) = self.stacks_mut().pop() {
            *self.state_mut() = previous;
        }
        self
    }

    /// Resize the drawing surface to the given size.
    ///
    /// This may invalidate the current clipping rectangle, which is typically reset
    /// to the new surface size.
    ///
    /// # Arguments
    ///
    /// * `size` – The new width and height of the surface.
    ///
    /// # Errors
    ///
    /// Returns an error if the resize fails (e.g., unsupported size).
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error>;

    /// Finish drawing and finalise the context.
    ///
    /// This is a no‑op by default, but can be overridden to flush buffers,
    /// close files, or perform other cleanup.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn finish(&mut self) -> Result<&mut Self, Self::Error> {
        Ok(self)
    }

    /// Clone the layout (position, size, clip) from another `Layout` object.
    ///
    /// This is a convenience method for initialising the context state from an external
    /// layout definition.
    ///
    /// # Arguments
    ///
    /// * `other` – A reference to a `Layout` whose geometry is to be copied.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn clone_from_layout(&mut self, other: &Layout) -> &mut Self;

    /// Clone the visual style (colors, borders, fonts) from a `Style` object.
    ///
    /// This sets all style‑related fields in the current state to the values
    /// specified by `style`.
    ///
    /// # Arguments
    ///
    /// * `style` – The style to apply.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn clone_from_style(&mut self, style: Style) -> &mut Self;
}

/// Extension trait providing higher‑level drawing helpers built on top of `DrawingContext`.
///
/// These methods are automatically available for any type that implements `DrawingContext`.
/// They provide convenient shorthands for common operations such as bold, italic,
/// bordered rectangles, horizontal/vertical lines, and scoped state management.
///
/// # Examples
///
/// ```ignore
/// fn draw_outlined(ctx: &mut impl DrawingContextExt) -> Result<(), <impl DrawingContext as DrawingContext>::Error> {
///     ctx.rect(Rect::new(0, 0, 5, 5))?;
///     ctx.bold().outline(Rect::new(1, 1, 3, 3))?;
///     Ok(())
/// }
/// ```
pub trait DrawingContextExt: DrawingContext {

    /// Convert a value from global to context-local coordinates.
    ///
    /// # Arguments
    ///
    /// * `value` – The value to convert.
    ///
    /// # Returns
    ///
    /// The converted value.
    fn to_local<T: Into<U>, U: Translate<Point>>(&self, value: T) -> U::Output {
        value.into().translate(&self.state().origin())
    }

    /// Set the font weight to bold.
    ///
    /// This is a shorthand for [`DrawingContext::font_weight`]`(FontWeight::Bold)`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn bold(&mut self) -> &mut Self {
        self.font_weight(FontWeight::Bold)
    }

    /// Set the font style to italic.
    ///
    /// This is a shorthand for [`DrawingContext::font_style`]`(FontStyle::Italic)`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn italic(&mut self) -> &mut Self {
        self.font_style(FontStyle::Italic)
    }

    /// Reset both font style and weight to normal.
    ///
    /// This is equivalent to calling `font_style(FontStyle::Normal)` and
    /// `font_weight(FontWeight::Normal)`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn normal(&mut self) -> &mut Self {
        self.font_style(FontStyle::Normal)
            .font_weight(FontWeight::Normal)
    }

    /// Set the text decoration to underline.
    ///
    /// This is a shorthand for [`DrawingContext::text_decoration`]`(TextDecoration::Underline)`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn underline(&mut self) -> &mut Self {
        self.text_decoration(TextDecoration::Underline)
    }

    /// Set the text decoration to strikethrough.
    ///
    /// This is a shorthand for [`DrawingContext::text_decoration`]`(TextDecoration::Strikethrough)`.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn strikethrough(&mut self) -> &mut Self {
        self.text_decoration(TextDecoration::Strikethrough)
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
    fn rect_outline(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = rect.into();

        self.horizontal_line(rect.min, rect.width())?;

        if rect.height() > 1 {
            self.horizontal_line(Point::new(rect.left(), rect.bottom() - 1), rect.width())?;
        }

        if rect.height() > 2 {
            self.vertical_line(Point::new(rect.left(), rect.top() + 1), rect.height() - 2)?;
        }

        if rect.width() > 1 && rect.height() > 2 {
            self.vertical_line(
                Point::new(rect.right() - 1, rect.top() + 1),
                rect.height() - 2,
            )?;
        }

        Ok(self)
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
    /// The border style is obtained from the current state via `self.state().border_style()`.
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
    fn rect_border(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let mut rect = rect.into();
        let border = self
            .state()
            .border_style()
            .unwrap_or(Border::None)
            .into_symbols();

        rect.max.x = rect.max.x.saturating_sub(border.right_width() as u16);
        rect.max.y = rect.max.y.saturating_sub(border.bottom_width() as u16);

        if rect.is_empty() {
            return Ok(self);
        }

        let draw = |ctx: &mut Self, position: Point, symbol: char| ctx.char(position, symbol);

        draw(self, Point::new(rect.left(), rect.top()), border.top_left)?;
        draw(self, Point::new(rect.right(), rect.top()), border.top_right)?;
        draw(
            self,
            Point::new(rect.left(), rect.bottom()),
            border.bottom_left,
        )?;
        draw(
            self,
            Point::new(rect.right(), rect.bottom()),
            border.bottom_right,
        )?;

        let left_offset = border.left_width() as u16;
        for x in (rect.left() + left_offset)..rect.right() {
            draw(self, Point::new(x, rect.top()), border.top)?;
            draw(self, Point::new(x, rect.bottom()), border.bottom)?;
        }

        let top_offset = border.top_width() as u16;
        for y in (rect.top() + top_offset)..rect.bottom() {
            draw(self, Point::new(rect.left(), y), border.left)?;
            draw(self, Point::new(rect.right(), y), border.right)?;
        }

        Ok(self)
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
    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        n: u16,
    ) -> Result<&mut Self, Self::Error> {
        let position = position.into();
        self.rect(Rect::new(position.x, position.y, n, 1))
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
    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        n: u16,
    ) -> Result<&mut Self, Self::Error> {
        let position = position.into();
        self.rect(Rect::new(position.x, position.y, 1, n))
    }

    /// Fill an area with the current background color.
    ///
    /// This is a semantically named alias for [`rect`](DrawingContext::rect).
    /// It draws a filled rectangle using the current style.
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle to fill.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn fill(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        self.rect(rect)
    }

    /// Blank an area (fill with the default background, ignoring current color).
    ///
    /// This is a semantically named alias for [`rect`](DrawingContext::rect) and
    /// is intended to clear content. The actual behaviour depends on the
    /// implementation – typically it resets to the default background.
    ///
    /// # Arguments
    ///
    /// * `rect` – The rectangle to blank.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn blank(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        self.rect(rect)
    }

    /// Clear the entire clipping region using the default background.
    ///
    /// This is a shorthand for `self.blank(self.state().clip())`.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying blank operation fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn clear(&mut self) -> Result<&mut Self, Self::Error> {
        self.blank(self.state().clip())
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
    fn with(&mut self, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.save();
        f(self);
        self.restore()
    }

    /// Execute a fallible closure inside a `save`/`restore` pair and return its result.
    ///
    /// The state is saved before the closure is called, and restored regardless of
    /// whether the closure returns `Ok` or `Err`. Useful for operations that may fail
    /// but should not leave the context in a modified state.
    ///
    /// # Arguments
    ///
    /// * `f` – A closure that receives `&mut Self` and returns a `Result<R, Self::Error>`.
    ///
    /// # Returns
    ///
    /// `Ok(R)` if the closure succeeded, or `Err(Self::Error)` if it failed.
    ///
    /// # Panics
    ///
    /// This method will panic if the internal state stack cannot hold another entry.
    fn try_with<R>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<R, Self::Error>,
    ) -> Result<R, Self::Error> {
        self.save();
        let result = f(self);
        self.restore();
        result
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
    fn within(&mut self, rect: impl Into<Rect>, f: impl FnOnce(&mut Self)) -> &mut Self {
        let rect = rect.into();

        self.with(|ctx| {
            ctx.translate(rect.min);
            ctx.intersect(Rect::from(rect.size()));
            f(ctx);
        })
    }
}

impl<D: DrawingContext> DrawingContextExt for D {}
