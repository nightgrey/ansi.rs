use std::io;
use flume::{Receiver, Sender};
use super::*;
use ::geometry::*;
use std::io::Write;
use crate::{Buffer, BufferDrawingContext, DirtySpans, Document, DrawingContext, DrawingContextExt, FontStyle, FontWeight, Graphemes, LayoutContext, Length, Position, Size, SourceWidth, Space, Style, TextDecoration};
use crate::next::tracked::Tracked;


pub trait Canvas {
    fn measure(&mut self, space: Space) -> Size;
    fn paint<'a, const N: usize>(&mut self, ctx: &mut impl DrawingContext<N>) -> io::Result<()>;
    fn damage(&self) -> DamageSet { DamageSet::All }
}
impl Canvas for Document<'_> {
    fn measure(&mut self, space: Space) -> Size {
        Document::compute_layout(self, space)
    }

    fn paint<'a>(&mut self, surface: &mut Surface<'a>) -> io::Result<()> {
        self.prepare_paint();
        // TODO: Surface
        Document::paint(self, &mut BufferDrawingContext::new(surface.cells, surface.arena)).map_err(Into::into)
    }
}
pub struct Program<T: Canvas, W: Write> {
    geometry: Tracked<Geometry>,
    renderer: Renderer<T>,
    presenter: Presenter,
    encoder: Encoder<W>,
    rx: Receiver<Command>,
}

impl<T: Canvas, W: Write> Program<T, W> {
    fn frame(&mut self) -> io::Result<()> {
        let g = self.geometry.get();
        let measured = self.renderer.compose(g);   // -> Extent, layer damage unioned
        self.geometry.edit().fit(measured);        // may re-solve viewport

        let g = self.geometry.get();
        let change = self.geometry.change();

        let list = self.presenter.present(g, change, &self.renderer.back);
        self.encoder.encode(g, change, &list)?;
        self.encoder.flush()?;

        self.geometry.commit();                    // exactly one commit site
        Ok(())
    }
}