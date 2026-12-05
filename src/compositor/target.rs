use crate::{
    Document, PaintContext, PaintError, PaintSurface, Painter, RenderError, Spacing, SurfaceRef,
};
use geometry::Size;
use number::Max;

/// Content that can be measured and painted.
///
/// The frame loop is exactly two calls: [`measure`](Self::measure) to learn the
/// size the content wants, then [`paint`](Self::paint) to draw it. There is no
/// begin/end lifecycle — a content that needs a clean slate clears its surface
/// at the head of `paint` (see [`Document`]).
pub trait RenderTarget {
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RenderError>;
}
impl<T: RenderTarget + ?Sized> RenderTarget for &mut T {
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError> {
        RenderTarget::measure(*self, spacing)
    }
    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RenderError> {
        RenderTarget::paint(*self, painter)
    }
}
pub struct Immediate<F: FnMut(&mut Painter<SurfaceRef>) -> Result<(), PaintError>>(pub F);

impl<F> RenderTarget for Immediate<F>
where
    F: FnMut(&mut Painter<SurfaceRef>) -> Result<(), PaintError>,
{
    fn measure(&mut self, _spacing: Spacing) -> Result<Size, RenderError> {
        Ok(Size::MAX)
    }

    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RenderError> {
        (self.0)(painter)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Buffer, PaintContext};
    use ansi::Color;
    use geometry::{Point, Rect};

    #[test]
    fn a_paint_closure_draws_into_the_surface() {
        let mut buffer = Buffer::new(4, 2);
        let mut arena = Arena::new();

        let mut content = Immediate(|ctx: &mut Painter<SurfaceRef>| {
            ctx.fill(Rect::MAX, Color::Red.background())?;
            Ok(())
        });

        content
            .paint(&mut Painter::new(SurfaceRef::new(&mut buffer, &mut arena)))
            .unwrap();

        assert_eq!(buffer[Point::ZERO].style.background, Color::Red);
    }
}
