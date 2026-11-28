use crate::{
    Document, PaintContext, PaintSurface, Painter, PainterError, RendererError, Spacing, SurfaceRef,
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
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RendererError>;
    /// Paints this content.
    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RendererError>;
}
impl<T: RenderTarget + ?Sized> RenderTarget for &mut T {
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RendererError> {
        RenderTarget::measure(*self, spacing)
    }
    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RendererError> {
        RenderTarget::paint(*self, painter)
    }
}
pub struct Immediate<F: FnMut(&mut Painter<SurfaceRef>) -> Result<(), PainterError>>(pub F);

impl<F> RenderTarget for Immediate<F>
where
    F: FnMut(&mut Painter<SurfaceRef>) -> Result<(), PainterError>,
{
    fn measure(&mut self, _spacing: Spacing) -> Result<Size, RendererError> {
        Ok(Size::MAX)
    }

    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RendererError> {
        (self.0)(painter)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, BasePaintContext, Buffer};
    use ansi::Color;
    use geometry::{Point, Rect};

    #[test]
    fn a_paint_closure_draws_into_the_surface() {
        let mut buffer = Buffer::new(4, 2);
        let mut arena = Arena::new();

        let mut content = Immediate(|ctx: &mut Painter<SurfaceRef>| {
            ctx.background(Color::Red).fill(Rect::MAX)?;
            Ok(())
        });

        content
            .paint(&mut Painter::new(SurfaceRef::new(&mut buffer, &mut arena)))
            .unwrap();

        assert_eq!(buffer[Point::ZERO].style.background, Color::Red);
    }
}
