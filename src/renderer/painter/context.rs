use crate::{
    BorderStyle, Chain, GraphemeError, IntoBrush, IntoGrapheme, IntoStyleBrush, PaintSurface,
};
use geometry::{Bounded, Intersect, Point, Rect, Translate};
use smallvec::SmallVec;
use thiserror::Error;

/// An error from a drawing operation.
///
/// No operation in the current pipeline can actually fail yet — the type
/// exists so surfaces that can (a locked region, a failed measure) can be
/// added without changing every signature.
#[derive(Debug, Error)]
pub enum PaintError {
    /// A function was passed an invalid input.
    #[error("A function was passed an invalid input.")]
    Input,
    /// Something else went wrong.
    #[error("An error occured.")]
    Other,

    #[error("Grapheme")]
    Grapheme(#[from] GraphemeError),
}

/// The paint state: geometry only.
///
/// Style is deliberately not part of it. It travels with each call as a
/// brush, and is composed at the call site (`base.and(accent)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PainterState {
    /// The current clip, in absolute surface coordinates.
    pub clip: Rect,
    /// The current coordinate origin, applied to every drawing call.
    pub translate: Point,
}

impl PainterState {
    pub fn new(clip: impl Bounded) -> Self {
        Self {
            clip: clip.rect(),
            ..Default::default()
        }
    }
}

pub trait PaintContext {
    type Surface: PaintSurface;
    fn surface(&self) -> &Self::Surface;
    fn surface_mut(&mut self) -> &mut Self::Surface;

    /// Returns the current state.
    fn state(&self) -> &PainterState;
    /// Returns the current mutable state.
    fn state_mut(&mut self) -> &mut PainterState;

    /// State stack.
    fn stack(&self) -> &SmallVec<PainterState, 4>;
    fn stack_mut(&mut self) -> &mut SmallVec<PainterState, 4>;

    /// Draw a string starting at `position` until the end of the row.
    ///
    /// The implementation owns grapheme width and cursor advance. `style` is
    /// applied to every cell the text covers. Clipped to the current clip.
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.surface_mut().text(position, text, style)?;
        Ok(self)
    }

    /// Fill `rect` with a brush: a glyph, a style, a [`Cell`](crate::Cell), a
    /// [`Chain`] of those, or a [`Map`](crate::Map).
    ///
    /// Glyph brushes must be single-width (checked in `into_brush`).
    /// Clipped to the current clip.
    fn fill(&mut self, rect: impl Bounded, brush: impl IntoBrush) -> Result<&mut Self, PaintError> {
        self.surface_mut().fill(rect, brush)?;
        Ok(self)
    }

    /// Draw a character (or grapheme) at `position`, styled with `style`.
    ///
    /// The implementation owns grapheme width, including writing the
    /// continuation cell of wide graphemes.
    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.surface_mut().put(position, char, style)?;
        Ok(self)
    }

    /// Draw the outline of a rectangle. The interior is not touched.
    ///
    /// Small rectangles are special-cased:
    /// - `1 × 1`: a single corner.
    /// - height 1: only a horizontal line.
    /// - width 1: only a vertical line.
    fn border(
        &mut self,
        rect: impl Bounded,
        border: BorderStyle,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.surface_mut().border(rect, border, style)?;
        Ok(self)
    }

    /// Draw a horizontal line from `position` to the right, `width` cells long.
    ///
    /// A [`fill`](Self::fill) of a `width × 1` rectangle.
    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        width: u16,
        grapheme: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.surface_mut()
            .horizontal_line(position, width, grapheme, style)?;
        Ok(self)
    }

    /// Draw a vertical line from `position` downwards, `height` cells long.
    ///
    /// A [`fill`](Self::fill) of a `1 × height` rectangle.
    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        height: u16,
        grapheme: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.surface_mut()
            .vertical_line(position, height, grapheme, style)?;
        Ok(self)
    }

    /// Translate the coordinate system by `point`. Additive.
    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state_mut().translate += point.into();
        self
    }

    /// Intersect the current clip with `bounds`.
    fn clip(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        self.state_mut().clip = self.state().clip.intersect(&bounds);
        self
    }

    /// Fill the entire clipping region with a space, painted with `brush`.
    ///
    /// NOTE: `clip` is in absolute coordinates while `fill` applies
    /// `translate`. If the translate is non-zero this probably double-offsets.
    fn clear(&mut self) -> Result<&mut Self, PaintError> {
        self.fill(self.state().clip, ' ')
    }

    /// Save the current state onto the stack.
    fn save(&mut self) {
        let state = *self.state();
        self.stack_mut().push(state);
    }

    /// Restore a state previously saved onto the stack.
    fn restore(&mut self) {
        *self.state_mut() = self.stack_mut().pop().expect("unbalanced pop");
    }

    /// Run `f` with the state saved and then restored.
    ///
    /// Equivalent to [`save`](Self::save), calling `f`, then
    /// [`restore`](Self::restore).
    fn with(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<(), PaintError>,
    ) -> Result<(), PaintError> {
        self.save();
        let result = f(&mut *self);
        self.restore();
        result
    }
}

impl<T: PaintContext> PaintContext for &mut T {
    type Surface = T::Surface;

    fn surface(&self) -> &Self::Surface {
        (**self).surface()
    }

    fn surface_mut(&mut self) -> &mut Self::Surface {
        (**self).surface_mut()
    }

    fn state(&self) -> &PainterState {
        (**self).state()
    }

    fn state_mut(&mut self) -> &mut PainterState {
        (**self).state_mut()
    }

    fn stack(&self) -> &SmallVec<PainterState, 4> {
        (**self).stack()
    }

    fn stack_mut(&mut self) -> &mut SmallVec<PainterState, 4> {
        (**self).stack_mut()
    }
}
