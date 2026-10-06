use crate::{Document, Painter, RenderContext, RenderError, Spacing};
use geometry::Size;
use number::Max;

/// Content that can be measured and painted.
pub trait Content {
    /// Called at the beginning of a frame. Default is a no-op.
    fn begin(&mut self, ctx: &mut RenderContext) -> Result<(), RenderError> {
        Ok(())
    }
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn render(&mut self, ctx: &mut RenderContext) -> Result<(), RenderError>;
    /// Called at the end of  a frame. Default is a no-op.
    fn end(&mut self, ctx: &mut RenderContext) -> Result<(), RenderError> {
        Ok(())
    }
}

impl Content for () {
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError> {
        Ok(Size::MAX)
    }

    fn render(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

impl Content for Document<'_> {
    fn begin(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        ctx.buffer.back.clear();
        Ok(())
    }
    fn measure(&mut self, ctx: Spacing) -> Result<Size, RenderError> {
        Document::measure(self, ctx)
    }

    fn render(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Document::paint(self, &mut Painter::new(ctx))?;


        Ok(())
    }
}