use crate::{Document, Painter, RenderError, Spacing, Surface};
use geometry::Size;
use number::Max;

/// Content that can be measured and painted.
///
/// The frame loop is exactly two calls: [`measure`](Self::measure) to learn the
/// size the content wants, then [`paint`](Self::paint) to draw it. There is no
/// begin/end lifecycle — a content that needs a clean slate clears its surface
/// at the head of `paint` (see [`Document`]).
pub trait Content {
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paints this content onto `surface`.
    fn paint(&mut self, surface: &mut Surface) -> Result<(), RenderError>;
}

impl Content for () {
    fn measure(&mut self, _spacing: Spacing) -> Result<Size, RenderError> {
        Ok(Size::MAX)
    }

    fn paint(&mut self, _surface: &mut Surface<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

impl Content for Document<'_> {
    fn measure(&mut self, ctx: Spacing) -> Result<Size, RenderError> {
        Document::measure(self, ctx)
    }

    fn paint(&mut self, surface: &mut Surface<'_>) -> Result<(), RenderError> {
        Document::paint_into(self, &mut Painter::new(surface))?;

        Ok(())
    }
}