use crate::{BufferSurface, Document, PaintContext, PaintSurface, Painter, PainterError, RenderError, Spacing};
use geometry::Size;
use number::Max;

/// Content that can be measured and painted.
///
/// The frame loop is exactly two calls: [`measure`](Self::measure) to learn the
/// size the content wants, then [`paint`](Self::paint) to draw it. There is no
/// begin/end lifecycle — a content that needs a clean slate clears its surface
/// at the head of `paint` (see [`Document`]).
pub trait Target {
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn paint(&mut self, painter: &mut Painter<BufferSurface>) -> Result<(), RenderError>;
}
impl<T: Target + ?Sized> Target for &mut T {
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError> {
        Target::measure(*self, spacing)
    }
    fn paint(&mut self, painter: &mut Painter<BufferSurface>) -> Result<(), RenderError> {
        Target::paint(*self, painter)
    }
}
pub struct Immediate<F: FnMut(&mut Painter<BufferSurface>) -> Result<(), PainterError>>(pub F);

impl<F> Target for Immediate<F>
    where F: FnMut(&mut Painter<BufferSurface>) -> Result<(), PainterError>
{
    fn measure(&mut self, _spacing: Spacing) -> Result<Size, RenderError> {
        Ok(Size::MAX)
    }

    fn paint(&mut self, painter: &mut Painter<BufferSurface>) -> Result<(), RenderError> {
        (self.0)(painter)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Buffer};
    use ansi::Color;
    use geometry::{Bounded, Point, Rect};

    #[test]
    fn a_paint_closure_draws_into_the_surface() {
        let mut buffer = Buffer::new(4, 2);
        let mut arena = Arena::new();

        let mut content = Immediate(|ctx: &mut Painter<BufferSurface>| {
            ctx.background(Color::Red).fill(Rect::MAX)?;
            Ok(())
        });

        content.paint(&mut Painter::new(BufferSurface::new(&mut buffer, &mut arena))).unwrap();

        assert_eq!(buffer[Point::ZERO].style.background, Color::Red);
    }
}
