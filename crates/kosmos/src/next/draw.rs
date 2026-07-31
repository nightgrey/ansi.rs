use super::{Error};
use crate::{Damage, Document, DrawingContext, Extent, Space};
pub trait Draw {
    fn measure(&mut self, space: Space) -> Result<Extent, Error>;
    fn paint(&mut self, ctx: &mut impl DrawingContext) -> Result<(), Error>;
    fn damage(&self) -> Damage;
}

impl Draw for Document<'_> {
    fn measure(&mut self, space: Space) -> Result<Extent, Error> {
        Ok(self.measure(space))
    }

    fn paint(&mut self, ctx: &mut impl DrawingContext) -> Result<(), Error> {
        self.prepare_paint();
        Document::paint(self, ctx).map_err(|e| Error::Paint)
    }

    fn damage(&self) -> Damage {
        todo!()
    }
}