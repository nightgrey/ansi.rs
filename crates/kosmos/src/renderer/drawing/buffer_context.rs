use crate::{
    Arena, Border, Buffer, Cell, DrawingContext, DrawingContextError, DrawingContextExt,
    DrawingContextStacks, DrawingContextState, FontStyle, FontWeight, Grapheme, Encoded,
    IntoSource,
};
use ansi::{Attribute, Color};
use geometry::Contains;
use geometry::Translate;
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size};

/// 2D drawing context for terminal buffers.
///
/// Modeled after HTML Canvas — mutable "current state" with a save/restore
/// stack. All coordinates are relative to `origin`; all draws are clipped
/// to the current clip rect.
#[derive(Debug)]
pub struct BufferDrawingContext<'a> {
    buffer: &'a mut Buffer,
    arena: &'a mut Arena,
    state: DrawingContextState,
    stacks: DrawingContextStacks,
}

impl<'a> BufferDrawingContext<'a> {
    /// Create a new context spanning the full buffer.
    pub fn new(buffer: &'a mut Buffer, arena: &'a mut Arena) -> Self {
        // The clip has to go into the state. It used to be computed here and
        // then dropped on the floor while the state was built with `default()`,
        // whose clip is `Rect::ZERO` — so a context made this way clipped every
        // draw away and painted nothing at all.
        let clip = buffer.rect();
        Self {
            buffer,
            arena,
            state: DrawingContextState::new(Point::ZERO, clip),
            stacks: DrawingContextStacks::default(),
        }
    }
}

impl DrawingContext for BufferDrawingContext<'_> {
    fn state(&self) -> &DrawingContextState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut DrawingContextState {
        &mut self.state
    }

    fn stacks(&self) -> &DrawingContextStacks {
        &self.stacks
    }

    fn stacks_mut(&mut self) -> &mut DrawingContextStacks {
        &mut self.stacks
    }

    fn intersect(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        let origin = self.state.origin;
        self.state.clip = self.state.clip.intersect(&bounds.translate(&origin));
        self
    }

    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state.origin += point.into();
        self
    }

    /// Fills the rect with spaces in the current style, one **row slice** at a
    /// time.
    ///
    /// Per-cell `set_grapheme` — what this used to do — repeats the whole index
    /// pipeline (bounds check, flat-offset math, `split_first_mut`, the
    /// continuation loop) for every cell in the rect. Filling a 120×40 screen
    /// that way cost 3.8µs against 0.9µs for the memset [`Buffer::clear`] does
    /// over the identical 4800 cells; a row is contiguous, so the loop belongs
    /// inside it.
    ///
    /// A `None` style keeps each cell's existing style and replaces only the
    /// grapheme, so that case cannot be a `fill` — but it is still one pass over
    /// a slice instead of 4800 index resolutions.
    fn rect(&mut self, rect: impl Into<Option<Rect>>) -> Result<&mut Self, DrawingContextError> {
        let rect: Rect = self.to_local(rect.into().unwrap_or(self.state.clip));

        let Some(clipped) = self.state.clip.try_intersect(&rect) else {
            return Ok(self);
        };

        // The clip is only as trustworthy as the origin it was translated by,
        // and these indices go straight into a slice — so clamp to the buffer.
        let stride = self.buffer.width as usize;
        let left = usize::from(clipped.left()).min(stride);
        let right = usize::from(clipped.right()).min(stride);
        let bottom = clipped.bottom().min(self.buffer.height);

        if left >= right {
            return Ok(self);
        }

        let style = self.state.style();
        for y in clipped.top()..bottom {
            let start = y as usize * stride + left;
            let row = &mut self.buffer[start..start + (right - left)];

            match style {
                Some(style) => row.fill(Cell {
                    grapheme: Grapheme::SPACE,
                    style,
                }),
                None => {
                    for cell in row {
                        cell.grapheme = Grapheme::SPACE;
                    }
                }
            }
        }

        Ok(self)
    }

    /// Draws `text` from `position` to the **clip's** right edge.
    ///
    /// Not the buffer's: running to `buffer.width` (as this used to) let text
    /// escape every clip rect narrower than the buffer, which is every nested
    /// element. The end bound is a half-open flat span, so `clip.right()` is the
    /// exclusive column — see the [index bounds
    /// rules](crate::buffer::index).
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
    ) -> Result<&mut Self, DrawingContextError> {
        let position = self.to_local(position);
        let clip = self.state.clip;

        if !clip.contains(&position) {
            return Ok(self);
        }

        let style = self.state.style();

        // `Graphemes` carries the arena, so a cluster that needs interning gets
        // it here rather than silently landing as REPLACEMENT — which is what a
        // bare `&str` (no context) would mean.
        self.buffer.set_string_unchecked(
            position..Point::new(clip.right().min(self.buffer.width), position.y),
            Encoded::extended(text, &mut *self.arena),
            style,
        );

        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        source: impl IntoSource,
    ) -> Result<&mut Self, DrawingContextError> {
        let position = self.to_local(position);
        let grapheme = self.arena.insert(source);
        let width = u16::from(grapheme.column_width());

        // The width check is not cosmetic: `set_grapheme_unchecked` slices
        // `index..index + width` through `get_many_unchecked_mut`, so a wide
        // grapheme in the last column spills into the next row — and in the
        // buffer's very last cell, out of the allocation entirely.
        if !self.state.clip.contains(&position)
            || position.x.saturating_add(width) > self.state.clip.right().min(self.buffer.width)
        {
            return Ok(self);
        }

        self.buffer
            .set_grapheme_unchecked(position, grapheme, self.state.style());

        Ok(self)
    }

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

    fn end(&mut self) -> Result<&mut Self, DrawingContextError> {
        Ok(self)
    }

    fn apply_style(&mut self, style: &crate::Style) -> &mut Self {
        self.state.border = style.border.into();
        self.state.foreground = style.color;
        self.state.background = style.background;

        if let Some(decoration) = style.text_decoration {
            self.state
                .attributes
                .get_or_insert_default()
                .insert(decoration.into());
        }
        if let Some(weight) = style.font_weight {
            self.state
                .attributes
                .get_or_insert_default()
                .insert(weight.into());
        }
        if let Some(slant) = style.font_style {
            self.state
                .attributes
                .get_or_insert_default()
                .insert(slant.into());
        }
        self
    }

    fn border(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.state.border = border.into();
        self
    }

    fn fg(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state.foreground = color.into();
        self
    }

    fn bg(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state.background = background.into();
        self
    }

    fn attributes(&mut self, attributes: Attribute) -> &mut Self {
        self.state.attributes = Some(attributes);
        self
    }
}
