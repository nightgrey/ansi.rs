use crate::{Buffer, Damage, DoubleBuffer, Extent, Length, Space};
use crate::next::{Draw, CursorState, Geometry, Layer, Tracked};
use super::{Error, Result};
pub struct Renderer<D: Draw> {
    pub layers: Vec<Layer<D>>,
    pub buffer: DoubleBuffer,
}

impl<D: Draw> Renderer<D> {
    pub fn new(draw: D) -> Self {
        let layers = vec![Layer::new(draw)];
        Self {
            layers,
            buffer: DoubleBuffer::new(0, 0),
        }
    }


    pub fn measure(&mut self, geometry: &mut Geometry) -> Result<Extent> {
        let solved = geometry.solve();
        
        let space = Space::from(geometry.external);

        let extent = self.layers[0].content.measure(space)?;

        for layer in &mut self.layers[1..] {
            layer.content.measure(space)?;
        }
        
        Ok(Extent::new(width, height))
    }

    pub fn should_measure(&self) -> bool {
        true
    }
}