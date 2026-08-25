

use crate::{Border, FontStyle, FontWeight, Grapheme, IntoSource, Source, Style, TextDecoration};
use ansi::{Attribute, Color};
use derive_more::{AsMut, AsRef, Deref, DerefMut, From, Index, IndexMut, Into, IntoIterator};
use geometry::Translate;
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size};
use maybe::Maybe;
use number::Zero;
use smallvec::SmallVec;
use std::io;
use taffy::CoreStyle;
use thiserror::Error;
use unicode_width::UnicodeWidthChar;
use utils::NestedInfallibleMut;

#[derive(Debug, Copy, Clone)]
pub struct DrawingContextState {
    pub clip: Rect,
    pub origin: Point,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub attributes: Option<Attribute>,
    pub border: Option<Border>,
}

impl DrawingContextState {
    pub fn new(origin: Point, clip: Rect) -> Self {
        Self {
            clip,
            origin,
            ..Default::default()
        }
    }

    pub fn border(&self) -> Option<Border> {
        self.border
    }

    pub fn style(&self) -> Option<ansi::Style> {
        if self.attributes.is_none() && self.foreground.is_none() && self.background.is_none() {
            return None;
        }
        Some(ansi::Style {
            attributes: self.attributes.unwrap_or_default(),
            foreground: self.foreground.unwrap_or(Color::None),
            background: self.background.unwrap_or(Color::None),
        })
    }

    fn text_decoration(&self) -> Option<TextDecoration> {
        if let Some(attributes) = self.attributes {
            return if attributes.contains(Attribute::Underline | Attribute::Strikethrough) {
                Some(TextDecoration::Underline)
            } else if attributes.contains(Attribute::Underline) {
                Some(TextDecoration::Underline)
            } else if attributes.contains(Attribute::Strikethrough) {
                Some(TextDecoration::Strikethrough)
            } else {
                Some(TextDecoration::None)
            };
        }
        None
    }
    fn font_style(&self) -> Option<FontStyle> {
        if let Some(attributes) = self.attributes {
            return if attributes.contains(Attribute::Italic) {
                Some(FontStyle::Italic)
            } else {
                Some(FontStyle::Normal)
            };
        }
        Some(FontStyle::Normal)
    }
    fn font_weight(&self) -> Option<FontWeight> {
        if let Some(attributes) = self.attributes {
            return if attributes.contains(Attribute::Bold) {
                Some(FontWeight::Bold)
            } else {
                Some(FontWeight::Normal)
            };
        }
        Some(FontWeight::Normal)
    }
}

impl Default for DrawingContextState {
    fn default() -> Self {
        Self {
            clip: Rect::ZERO,
            origin: Point::ZERO,
            border: None,
            foreground: None,
            background: None,
            attributes: None,
        }
    }
}

#[derive(
    Debug, Clone, Deref, DerefMut, Index, IndexMut, IntoIterator, From, Into, AsRef, AsMut,
)]
#[repr(transparent)]
pub struct DrawingContextStacks<const N: usize = 8>(SmallVec<DrawingContextState, N>);
impl<const N: usize> Default for DrawingContextStacks<N> {
    fn default() -> Self {
        Self(SmallVec::new())
    }
}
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
    #[error("other error")]
    Other,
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
            DrawingContextError::Other => Self::new(io::ErrorKind::Other, "other error"),
        }
    }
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
/// The context maintains a current state (`DrawingContextState`) and a stack of saved states.
/// The `save`/`restore` pair allows for temporary modifications, similar to a canvas
/// context in web graphics.
///
/// # Errors
///
/// Several methods return `Result` where the error type `DrawingContextError` is implementation‑defined.
/// For example, a rendering context might return an error when a buffer is too small.
///
/// # Examples
///
/// Basic usage:
///
/// ```ignore
/// fn example(ctx: &mut impl DrawingContext) -> Result<(), <impl DrawingContext as DrawingContext>::Error> {
///     ctx.save();
///     ctx.fg(Color::Red);
///     ctx.rect(Rect::new(0, 0, 10, 10))?;
///     ctx.restore();
///     Ok(())
/// }
/// ```
pub trait DrawingContext {
    /// Returns an immutable reference to the current drawing state.
    fn state(&self) -> &DrawingContextState;

    /// Returns a mutable reference to the current drawing state.
    fn state_mut(&mut self) -> &mut DrawingContextState;

    /// Returns a slice of all saved states (the stack).
    fn stacks(&self) -> &DrawingContextStacks;

    /// Returns a mutable reference to a `SmallVec` of saved states.
    ///
    /// This is used internally by `save`/`restore` to push and pop states.
    fn stacks_mut(&mut self) -> &mut DrawingContextStacks;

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
    fn fill(&mut self, rect: impl Into<Option<Rect>>) -> Result<&mut Self, DrawingContextError>;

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
        source: impl IntoSource,
    ) -> Result<&mut Self, DrawingContextError>;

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
    ///
    /// # Note
    ///
    /// `text` is borrowed only for the call. Implementors that *retain* what they are
    /// given — the recording context, which segments into a display list — must copy or
    /// intern it here rather than holding the slice. Element text is
    /// `Cow<'_, str>` and may be owned, so a context that outlives one call could not
    /// borrow it in any case; an earlier revision took `&'a mut self` and `&'a str`
    /// against the *trait's* lifetime to try, which made the method callable exactly
    /// once per context and is why nothing could paint text at all.
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
    ) -> Result<&mut Self, DrawingContextError>;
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
    fn intersect(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        let origin =self.state().origin;
        self.state_mut().clip = self.state().clip.intersect(&bounds.translate(&origin));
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
    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state_mut().origin += point.into();
        self
    }

    /// Save the current drawing state onto the state stack.
    ///
    /// The current state is cloned and pushed onto the stack. Future modifications to
    /// the context do not affect the saved state until `restore` is called.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn save(&mut self) -> &mut Self {
        let state = *self.state();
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

    /// Start drawing and initialise the context.
    ///
    /// This is a no‑op by default, but can be overridden to prepare buffers,
    /// open files, or perform other setup.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn begin(&mut self) -> Result<&mut Self, DrawingContextError> {
        Ok(self)
    }

    /// Finish drawing and finalise the context.
    ///
    /// This is a no‑op by default, but can be overridden to flush buffers,
    /// close files, or perform other cleanup.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn end(&mut self) -> Result<&mut Self, DrawingContextError> {
        Ok(self)
    }

    /// Apply an element [`Style`] to the context state: border, colors, and
    /// the inheritable text attributes (decoration, weight, slant).
    ///
    /// # Arguments
    ///
    /// * `style` – The element style to apply.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn style(&mut self, style: &Style) -> &mut Self {
        self.state_mut().border = style.border.into();
        self.state_mut().foreground = style.color;
        self.state_mut().background = style.background;

        if let Some(decoration) = style.text_decoration {
            self.state_mut()
                .attributes
                .get_or_insert_default()
                .insert(decoration.into());
        }
        if let Some(weight) = style.font_weight {
            self.state_mut()
                .attributes
                .get_or_insert_default()
                .insert(weight.into());
        }
        if let Some(slant) = style.font_style {
            self.state_mut()
                .attributes
                .get_or_insert_default()
                .insert(slant.into());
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
    fn border(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.state_mut().border = border.into();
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
        self.state_mut().foreground = color.into();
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
        self.state_mut().background = background.into();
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
    fn attributes(&mut self, attributes: Attribute) -> &mut Self {
        self.state_mut().attributes = Some(attributes);
        self
    }

    /// Convert a value from global to context-local coordinates.
    ///
    /// # Arguments
    ///
    /// * `value` – The value to convert.
    ///
    /// # Returns
    ///
    /// The converted value.
    fn to_local<T: Translate<Point>, I: Into<T>>(&self, value: I) -> T {
        value.into().translate(&self.state().origin)
    }

    /// Set the style for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `style` – A `ansi::Style` value.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn apply_sgr(&mut self, style: &ansi::Style) -> &mut Self {
        self.attributes(style.attributes)
            .foreground(style.foreground)
            .background(style.background)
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
    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        let attributes = self.state_mut().attributes.get_or_insert_default();

        match decoration.into() {
            Some(decoration) => match decoration {
                TextDecoration::None => {
                    attributes.remove(Attribute::Underline | Attribute::Strikethrough)
                }
                TextDecoration::Underline => attributes.insert(Attribute::Underline),
                TextDecoration::Strikethrough => attributes.insert(Attribute::Strikethrough),
            },
            None => attributes.remove(Attribute::Underline | Attribute::Strikethrough),
        };

        self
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
    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {
        let attributes = self.state_mut().attributes.get_or_insert_default();
        match style.into() {
            Some(style) => match style {
                FontStyle::Normal => attributes.remove(Attribute::Italic),
                FontStyle::Italic => attributes.insert(Attribute::Italic),
            },
            None => attributes.remove(Attribute::Italic),
        };
        self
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
    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        let attributes = self.state_mut().attributes.get_or_insert_default();
        match weight.into() {
            Some(weight) => match weight {
                FontWeight::Normal => attributes.remove(Attribute::Bold),
                FontWeight::Bold => attributes.insert(Attribute::Bold),
            },
            None => attributes.remove(Attribute::Bold),
        };

        self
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
    fn outline(
        &mut self,
        rect: impl Into<Option<Rect>>,
    ) -> Result<&mut Self, DrawingContextError> {
        let rect = rect.into().unwrap_or(self.state().clip);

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
    /// The border style is obtained from the current state via `self.state().border_style`.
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
    fn borders(
        &mut self,
        rect: impl Into<Option<Rect>>,
    ) -> Result<&mut Self, DrawingContextError> {
        let mut rect = rect.into().unwrap_or(self.state().clip);
        let border = self.state().border().unwrap_or(Border::None).into_symbols();

        rect.max.x = rect.max.x.saturating_sub(border.right_width() as u16);
        rect.max.y = rect.max.y.saturating_sub(border.bottom_width() as u16);

        if rect.is_empty() {
            return Ok(self);
        }

        // Mint each symbol's handle **once**, before the edge loops.
        //
        // `put` resolves its source through the arena, and for a box-drawing
        // character that means a full Unicode classification: five ICU trie
        // lookups, ~20ns, to re-derive that `'─'` is one cell of `Text`. The
        // edges repeat four characters across the whole perimeter, so passing
        // `char`s made a bordered element pay that per *cell* — the dominant
        // cost of `Document::paint`, since a border is O(perimeter) puts while a
        // background is one row-fill. A `Grapheme` is itself a `Source` whose
        // `classify` just reads its own tag bits, so hoisting is enough; nothing
        // downstream changes.
        let (top, bottom, left, right) = (
            Grapheme::from_char(border.top),
            Grapheme::from_char(border.bottom),
            Grapheme::from_char(border.left),
            Grapheme::from_char(border.right),
        );

        self.put(
            Point::new(rect.left(), rect.top()),
            Grapheme::from_char(border.top_left),
        )?;
        self.put(
            Point::new(rect.right(), rect.top()),
            Grapheme::from_char(border.top_right),
        )?;
        self.put(
            Point::new(rect.left(), rect.bottom()),
            Grapheme::from_char(border.bottom_left),
        )?;
        self.put(
            Point::new(rect.right(), rect.bottom()),
            Grapheme::from_char(border.bottom_right),
        )?;

        let left_offset = border.left_width() as u16;
        for x in (rect.left() + left_offset)..rect.right() {
            self.put(Point::new(x, rect.top()), top)?;
            self.put(Point::new(x, rect.bottom()), bottom)?;
        }

        let top_offset = border.top_width() as u16;
        for y in (rect.top() + top_offset)..rect.bottom() {
            self.put(Point::new(rect.left(), y), left)?;
            self.put(Point::new(rect.right(), y), right)?;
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
    ) -> Result<&mut Self, DrawingContextError> {
        let position = position.into();
        self.fill(Rect::bounds(position.x, position.y, n, 1))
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
    ) -> Result<&mut Self, DrawingContextError> {
        let position = position.into();
        self.fill(Rect::bounds(position.x, position.y, 1, n))
    }

    /// Clear the entire clipping region using the default background.
    ///
    /// This is a shorthand for `self.rect(self.state().clip)`.
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying rectangle draw fails.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn clear(&mut self) -> Result<&mut Self, DrawingContextError> {
        self.fill(self.state().clip)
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
    /// * `f` – A closure that receives `&mut Self` and returns a `Result<R, DrawingContextError>`.
    ///
    /// # Returns
    ///
    /// `Ok(R)` if the closure succeeded, or `Err(DrawingContextError)` if it failed.
    ///
    /// # Panics
    ///
    /// This method will panic if the internal state stack cannot hold another entry.
    fn try_with<R>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<R, DrawingContextError>,
    ) -> Result<R, DrawingContextError> {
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
    fn within(&mut self, rect: impl Into<Option<Rect>>, f: impl FnOnce(&mut Self)) -> &mut Self {
        let rect = rect.into().unwrap_or(self.state().clip);

        self.with(|ctx| {
            ctx.translate(rect.min);
            ctx.intersect(Rect::from(rect.size()));
            f(ctx);
        })
    }

    fn bounds(&self) -> Rect {
        self.state().clip
    }
}

impl<D: DrawingContext> DrawingContextExt for D {}
