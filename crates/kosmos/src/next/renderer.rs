use geometry::{Rect, Size};

use crate::{Buffer, BufferDrawingContext, DoubleBuffer, DrawingContext, Graphemes, Space};

use super::{Change, Draw, Geometry, Layer, Result};

/// Composes layers into the back buffer.
///
/// The renderer holds no geometry of its own: it is handed the solved
/// `&Geometry` every frame. What it *does* own is the double buffer — the
/// front is the screen model, the back is the frame under construction.
pub struct Renderer<D: Draw> {
    pub layers: Vec<Layer<D>>,
    pub buffer: DoubleBuffer,
    /// Paint order, recomputed per frame. A field only so it doesn't
    /// allocate every frame.
    order: Vec<usize>,
}

impl<D: Draw> Renderer<D> {
    /// A renderer with one full-viewport layer.
    pub fn new(content: D) -> Self {
        Self {
            layers: vec![Layer::new(content)],
            buffer: DoubleBuffer::new(0, 0),
            order: Vec::new(),
        }
    }

    pub fn with_layers(layers: Vec<Layer<D>>) -> Self {
        Self {
            layers,
            buffer: DoubleBuffer::new(0, 0),
            order: Vec::new(),
        }
    }

    pub fn push(&mut self, layer: Layer<D>) -> usize {
        self.layers.push(layer);
        self.layers.len() - 1
    }

    #[must_use]
    pub fn front(&self) -> &Buffer {
        &self.buffer.front
    }

    #[must_use]
    pub fn back(&self) -> &Buffer {
        &self.buffer.back
    }

    /// Whether any layer's size comes from its content. When nothing is
    /// intrinsic, [`measure`](Self::measure) has no work and the frame loop's
    /// `measure → fit` step can be skipped entirely.
    #[must_use]
    pub fn is_intrinsic(&self) -> bool {
        self.layers
            .iter()
            .any(|layer| layer.visible && layer.size.is_auto())
    }

    /// Measures every *intrinsic* layer under the geometry's constraint and
    /// returns the size that covers them all — the input to
    /// [`Geometry::fit`].
    ///
    /// This is the probe pass, run under an indefinite constraint so content
    /// can shrink-wrap. [`compose`](Self::compose) lays every layer out again
    /// at its final box; for retained content that second pass is a cache hit.
    pub fn measure(&mut self, geometry: &Geometry) -> Result<Size> {
        let space = geometry.space();
        let mut measured = Size::new(0u16, 0u16);
        for layer in &mut self.layers {
            let size = layer.measure(space)?;

            measured.width = measured.width.max(size.width.map_or(measured.width, measured.width));
            measured.height = measured.height.max(size.height.map_or(measured.height, measured.height));
            dbg!(size, measured);

        }

        Ok(measured)
    }

    /// Lays out and paints every visible layer into the back buffer, in
    /// z-order.
    ///
    /// Each layer is measured against its *resolved* box before painting —
    /// "lay out in the box you were given, then draw" — so a layer's geometry
    /// is decided by placement, never by whatever constraint the fit probe
    /// happened to use.
    ///
    /// The back buffer is cleared first: after the swap it holds the frame
    /// from *two* frames ago, and painting over it leaves residue wherever
    /// this frame covers fewer cells than that one did.
    pub fn compose(
        &mut self,
        geometry: &Geometry,
        change: Change,
        arena: &mut Graphemes,
    ) -> Result<()> {
        let viewport = geometry.size();
        self.buffer.resize(viewport.width, viewport.height);

        // A resize or a mode switch means we no longer know what the terminal
        // shows; the screen model has to be re-stated from blank.
        if change.invalidates() {
            self.buffer.front.clear();
        }
        self.buffer.back.clear();

        self.order.clear();
        self.order.extend(0..self.layers.len());
        self.order.sort_by_key(|&index| self.layers[index].z);

        for position in 0..self.order.len() {
            let layer = &mut self.layers[self.order[position]];
            if !layer.visible {
                continue;
            }
            let bounds = layer.bounds(viewport);
            if bounds.size.width == 0 || bounds.size.height == 0 {
                continue;
            }

            layer.content.measure(Space::from(bounds.size))?;

            // A fresh context per layer: translated to the layer's origin and
            // clipped to its size, so content draws in its own coordinates and
            // physically cannot write outside its bounds.
            let mut ctx = BufferDrawingContext::new(&mut self.buffer.back, arena);
            ctx.translate(bounds.origin)
                .intersect(Rect::from(bounds.size));
            layer.content.paint(&mut ctx)?;
        }

        Ok(())
    }
}
