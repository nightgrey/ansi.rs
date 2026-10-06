use crate::{Document, PaintError, Painter, RenderError, Spacing, Surface};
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

/// Immediate-mode content: a closure that paints one frame through a
/// [`Painter`], which carries the clip, origin and style.
///
/// `measure` reports [`Size::MAX`] because an immediate paint has no intrinsic
/// size to declare — the caller's viewport is the space, and the closure draws
/// within it.
pub struct Immediate<F>(pub F) where
    F: FnMut(&mut Painter<&mut Surface<'_>>) -> Result<(), PaintError>;


impl<F> Content for Immediate<F>
where
    F: FnMut(&mut Painter<&mut Surface<'_>>) -> Result<(), PaintError>,
{
    fn measure(&mut self, _spacing: Spacing) -> Result<Size, RenderError> {
        Ok(Size::MAX)
    }

    fn paint(&mut self, surface: &mut Surface<'_>) -> Result<(), RenderError> {
        (self.0)(&mut Painter::new(surface))?;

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

        let mut content = Immediate(|ctx: &mut Painter<&mut Surface<'_>>| {
            ctx.background(Color::Red).fill(Rect::MAX)?;
            Ok(())
        });

        let mut surface = Surface::new(&mut buffer, &mut arena);
        content.paint(&mut surface).unwrap();

        assert_eq!(buffer[Point::ZERO].style.background, Color::Red);
    }
}