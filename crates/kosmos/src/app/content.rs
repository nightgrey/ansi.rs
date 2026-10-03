use crate::{App, DoubleBuffer};
use crate::{AppError, AppOptions, Buffer, Mode, PaintSurface, Renderer, Screen, ScreenContext};
use crate::{Document, PaintContext, RenderContext, RenderError, Spacing};
use ansi::Write;
use geometry::{Bounded, Size};
use std::io;
use terminal::Session;
use utils::Delta;

/// Content that can be measured and painted.
pub trait Content {
    /// Called at the beginning of a frame. Default is a no-op.
    fn begin(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        ctx.back().clear();
        Ok(())
    }
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn render(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError>;
    /// Called at the end of  a frame. Default is a no-op.
    fn end(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

impl Content for Document<'_> {
    fn measure(&mut self, ctx: Spacing) -> Result<Size, RenderError> {
        Document::measure(self, ctx)
    }

    fn render(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(Document::paint(self, &mut PaintContext::new(ctx))?)
    }
}
