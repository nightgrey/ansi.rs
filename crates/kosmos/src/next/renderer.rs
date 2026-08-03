use geometry::{OrdBy, Rect, Size};
use number::{SaturatingAdd, Zero};

use crate::{Buffer, BufferDrawingContext, DoubleBuffer, DrawingContext, Graphemes, Sizing, Space};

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

    /// Measures every visible layer under the geometry's constraint and
    /// returns the extent that covers them all, in cells — the input to
    /// [`Geometry::fit`].
    ///
    /// This is the probe pass, run under [`Geometry::space`], which is
    /// indefinite on the axis the content is allowed to shape. Content is
    /// asked only where a layer's sizing needs an answer.
    /// [`compose`](Self::compose) resolves every layer again at its final box;
    /// for retained content that second pass is a cache hit.
    ///
    /// The result is a **placed** extent (`position + size`), not a maximum of
    /// sizes: a 3-row bar pinned at row 10 needs 13 rows of band, not 3.
    pub fn measure(&mut self, geometry: &Geometry) -> Result<Size> {
        let space = geometry.space();
        let mut size = Size::ZERO;
        for layer in &mut self.layers {
            if !layer.visible {
                continue;
            }
            size = size.max_by(layer.measure(space)?.saturating_add(layer.position));
        }

        Ok(size)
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

            // "Lay out in the box you were given, then draw." Deliberately
            // the content's `measure`, not the layer's: this box-constrained
            // result must not become the layer's recorded intrinsic, or a
            // shrink-wrapping layer would ratchet down to whatever the band
            // was last frame.
            layer.content.measure(Sizing::new(Space::Value(bounds.size.width), Space::Value(bounds.size.height)))?;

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
