use crate::{BorderStyle, InlinePaintContext, PaintContext, PainterError};
use crate::{GraphemeSource, GraphemeSources};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect};

/// A target to paint into: a region of cells (or a recorded command list)
/// that can be filled, stamped with a single grapheme, or written with a
/// run of text.
///
/// Callers must pass only positions and rectangles that fit inside
/// [`bounds`](Self::rect) — surfaces clip or trust accordingly, and the
/// cell-backed [`Surface`](crate::SurfaceRef) does not check.
pub trait PaintSurface {
    /// The bounded region of this surface.
    fn bounds(&self) -> Rect;

    fn fill(
        &mut self,
        rect: impl Bounded,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError>;

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError>;

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError>;

    fn border(
        &mut self,
        rect: impl Bounded,
        border: BorderStyle,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();
        if rect.is_degenerate() {
            return Ok(());
        }

        let border = border.into_symbols();

        let (left, top) = (rect.left(), rect.top());
        let (right, bottom) = (
            rect.right().saturating_sub(1),
            rect.bottom().saturating_sub(1),
        );

        match (rect.width(), rect.height()) {
            (1, 1) => {
                self.put(rect.origin(), border.top_left, style)?;
                Ok(())
            }
            (_, 1) => self.horizontal_line(rect.top_left(), rect.width(), border.top, style),
            (1, _) => self.vertical_line(rect.top_left(), rect.height(), border.left, style),
            (w, h) => {
                self.put((left, top), border.top_left, style)?;
                self.horizontal_line((left + 1, top), w - 2, border.top, style)?;
                self.vertical_line((left, top + 1), h - 2, border.left, style)?;
                self.put((left, bottom), border.bottom_left, style)?;
                self.horizontal_line((left + 1, bottom), w - 2, border.bottom, style)?;
                self.put((right, bottom), border.bottom_right, style)?;
                self.vertical_line((right, top + 1), h - 2, border.right, style)?;
                self.put((right, top), border.top_right, style)?;
                Ok(())
            }
        }?;
        Ok(())
    }

    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        width: u16,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let position = position.into();
        self.fill(Rect::new(position.x, position.y, width, 1), char, style)
    }

    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        height: u16,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let position = position.into();
        self.fill(Rect::new(position.x, position.y, 1, height), char, style)
    }
}

impl<T: PaintSurface + ?Sized> PaintSurface for &mut T {
    fn bounds(&self) -> Rect {
        (**self).bounds()
    }
    fn fill(
        &mut self,
        rect: impl Bounded,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        (**self).fill(rect, char, style)
    }
    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        (**self).put(position, char, style)
    }
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        (**self).text(position, text, style)
    }
}