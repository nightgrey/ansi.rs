use geometry::{Bounds, Point, Size};

use crate::Space;

use super::{Draw, Result};

/// How a layer's bounds are decided. **Sizing is a placement concern, not a
/// content concern** — which is what dissolves "immediate-mode content can't
/// measure before it paints": it stops being a special case and becomes an
/// ordinary config choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sizing {
    /// Covers the whole viewport. Never asks the content.
    #[default]
    Fill,
    /// Placed exactly, in viewport-local coordinates. Never asks the content.
    Fixed(Bounds),
    /// Asks the content: [`Draw::measure`] decides, clamped to the viewport.
    /// Only `Intrinsic` layers contribute to
    /// [`Geometry::fit`](super::Geometry::fit).
    Intrinsic,
}

/// A composited plane of content.
///
/// Bounds are viewport-local, so the compositor never subtracts origins, and
/// a layer that sits off the viewport simply resolves to empty and is
/// skipped.
pub struct Layer<D: Draw> {
    pub sizing: Sizing,
    /// Paint order, low to high.
    pub z: i16,
    pub visible: bool,
    pub content: D,
    /// Last measurement, filled by [`measure`](Self::measure). Only read for
    /// [`Sizing::Intrinsic`].
    measured: Size,
}

impl<D: Draw> Layer<D> {
    pub fn new(content: D) -> Self {
        Self {
            sizing: Sizing::Fill,
            z: 0,
            visible: true,
            content,
            measured: Size::default(),
        }
    }

    #[must_use]
    pub fn with_sizing(mut self, sizing: Sizing) -> Self {
        self.sizing = sizing;
        self
    }

    #[must_use]
    pub fn with_z(mut self, z: i16) -> Self {
        self.z = z;
        self
    }

    /// The intrinsic size, or `None` for a layer whose size is placement-
    /// decided and therefore never asks its content.
    pub fn measure(&mut self, space: Space) -> Result<Option<Size>> {
        if !self.visible || self.sizing != Sizing::Intrinsic {
            return Ok(None);
        }
        self.measured = self.content.measure(space)?;
        Ok(Some(self.measured))
    }

    /// Resolves this layer's bounds inside `viewport`, in viewport-local
    /// coordinates. Always clipped to the viewport, so the compositor can
    /// blit without bounds checks.
    #[must_use]
    pub fn bounds(&self, viewport: Size) -> Bounds {
        let bounds = match self.sizing {
            Sizing::Fill => Bounds::new(Point::ZERO, viewport),
            Sizing::Fixed(bounds) => bounds,
            Sizing::Intrinsic => Bounds::new(Point::ZERO, self.measured),
        };
        clamp(bounds, viewport)
    }
}

/// Clips `bounds` to a `viewport`-sized box at the origin, saturating to
/// empty rather than wrapping — a layer past the right edge must resolve to
/// zero width, not to ~65k.
fn clamp(bounds: Bounds, viewport: Size) -> Bounds {
    let origin = Point::new(
        bounds.origin.x.min(viewport.width),
        bounds.origin.y.min(viewport.height),
    );
    Bounds::new(
        origin,
        Size::new(
            bounds
                .size
                .width
                .min(viewport.width.saturating_sub(origin.x)),
            bounds
                .size
                .height
                .min(viewport.height.saturating_sub(origin.y)),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Size);

    impl Draw for Fixed {
        fn measure(&mut self, _space: Space) -> Result<Size> {
            Ok(self.0)
        }
        fn paint(&mut self, _ctx: &mut crate::BufferDrawingContext<'_>) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn fill_takes_the_viewport() {
        let layer = Layer::new(Fixed(Size::new(3, 3)));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::ZERO, Size::new(80, 24))
        );
    }

    #[test]
    fn intrinsic_uses_the_measurement_clamped_to_the_viewport() {
        let mut layer = Layer::new(Fixed(Size::new(200, 3))).with_sizing(Sizing::Intrinsic);
        assert_eq!(layer.measure(Space::FULL).unwrap(), Some(Size::new(200, 3)));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::ZERO, Size::new(80, 3))
        );
    }

    #[test]
    fn placement_sized_layers_never_ask_the_content() {
        let mut layer = Layer::new(Fixed(Size::new(9, 9))).with_sizing(Sizing::Fill);
        assert_eq!(layer.measure(Space::FULL).unwrap(), None);
    }

    #[test]
    fn an_offscreen_layer_resolves_to_empty() {
        let layer = Layer::new(Fixed(Size::new(0, 0))).with_sizing(Sizing::Fixed(Bounds::new(
            Point::new(200, 200),
            Size::new(10, 10),
        )));
        // Saturating, not wrapping: the bug this prevents is a ~65k-wide clip
        // rect and a buffer index panic three layers from the cause.
        assert_eq!(layer.bounds(Size::new(80, 24)).size, Size::new(0, 0));
    }

    #[test]
    fn a_partially_offscreen_layer_is_cropped() {
        let layer = Layer::new(Fixed(Size::new(0, 0))).with_sizing(Sizing::Fixed(Bounds::new(
            Point::new(70, 20),
            Size::new(30, 10),
        )));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::new(70, 20), Size::new(10, 4))
        );
    }
}
