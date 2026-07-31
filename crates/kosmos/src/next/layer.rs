use geometry::{Bounds, Size};
use tree::id;
use crate::{Buffer, Damage, DrawingContext, Extent, Space};
use super::{Draw, Error};

id!(pub struct LayerId);

pub struct Layer<D: Draw> {
    pub bounds: Bounds,
    pub z: i16,
    pub visible: bool,
    pub blend: Blend,
    pub content: D,
}

impl<D: Draw> Layer<D> {
    pub fn new(draw: D) -> Self {
        Self {
            bounds: Bounds::default(),
            z: 0,
            visible: true,
            blend: Blend::Normal,
            content: draw,
        }
    }
}
impl<D: Draw> Draw for Layer<D> {

    fn measure(&mut self, space: Space) -> Result<Extent, Error> {
        self.content.measure(space)
    }

    fn paint(&mut self, ctx: &mut impl DrawingContext) -> Result<(), Error> {
        self.content.paint(ctx)
    }

    fn damage(&self) -> Damage {
        self.content.damage()
    }
}



enum Blend {
    Normal,
}
