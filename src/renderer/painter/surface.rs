use crate::{BorderStyle, Chain, IntoStyleBrush, PaintError};
use crate::{IntoBrush, IntoGrapheme};
use geometry::{Bounded, Outer, Point, Rect};

/// A surface to paint into.
pub trait PaintSurface {
    /// The bounded region of this surface.
    fn rect(&self) -> Rect;

    /// Draw a string starting at `position` until the end of the row.
    ///
    /// The implementation owns grapheme width and cursor advance. `style` is
    /// applied to every cell the text covers. Clipped to the current clip.
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError>;

    /// Fill `rect` with a brush: a glyph, a style, a [`Cell`](crate::Cell), a
    /// [`Chain`] of those, or a [`Map`](crate::Map).
    ///
    /// Glyph brushes must be single-width (checked in `into_brush`).
    /// Clipped to the current clip.
    fn fill(&mut self, rect: impl Bounded, brush: impl IntoBrush) -> Result<&mut Self, PaintError>;

    /// Draw a character (or grapheme) at `position`, styled with `style`.
    ///
    /// The implementation owns grapheme width, including writing the
    /// continuation cell of wide graphemes.
    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError>;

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
            (1, 1) => self.put(rect.origin(), border.top_left, style),
            (_, 1) => self.horizontal_line(rect.top_left(), rect.width(), border.top, style),
            (1, _) => self.vertical_line(rect.top_left(), rect.height(), border.left, style),
            (w, h) => self
                .put((left, top), border.top_left, style)?
                .horizontal_line((left + 1, top), w - 2, border.top, style)?
                .vertical_line((left, top + 1), h - 2, border.left, style)?
                .put((left, bottom), border.bottom_left, style)?
                .horizontal_line((left + 1, bottom), w - 2, border.bottom, style)?
                .put((right, bottom), border.bottom_right, style)?
                .vertical_line((right, top + 1), h - 2, border.right, style)?
                .put((right, top), border.top_right, style),
        }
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
        let position = position.into();
        self.fill(
            Rect::new(position.x, position.y, width, 1),
            Chain(grapheme, style),
        )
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
        let position = position.into();
        self.fill(
            Rect::new(position.x, position.y, 1, height),
            Chain(grapheme, style),
        )
    }
}

impl<T: PaintSurface + ?Sized> PaintSurface for &mut T {
    fn rect(&self) -> Rect {
        (**self).rect()
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        (**self).text(position, text, style)?;
        Ok(self)
    }

    fn fill(&mut self, rect: impl Bounded, brush: impl IntoBrush) -> Result<&mut Self, PaintError> {
        (**self).fill(rect, brush)?;
        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        (**self).put(position, char, style)?;
        Ok(self)
    }
}
