use crate::{Document, Painter, RenderContext, RenderError, Spacing};
use geometry::Size;

/// Content that can be measured and painted.
pub trait Content {
    /// Called at the beginning of a frame. Default is a no-op.
    fn begin(&mut self, ctx: RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn render(&mut self, ctx: RenderContext<'_>) -> Result<(), RenderError>;
    /// Called at the end of  a frame. Default is a no-op.
    fn end(&mut self, ctx: RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

impl Content for Document<'_> {
    fn measure(&mut self, ctx: Spacing) -> Result<Size, RenderError> {
        Document::measure(self, ctx)
    }

    fn render(&mut self, ctx: RenderContext<'_>) -> Result<(), RenderError> {
        Ok(Document::paint(self, &mut Painter::new(ctx))?)
    }
}