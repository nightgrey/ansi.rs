use geometry::{Bounded, Bounds, Compare, Point, Size};

use crate::{Length, Dimensions, Space};

use super::{Draw, Result};

/// A composited plane of content.
///
/// Bounds are viewport-local, so the compositor never subtracts origins, and
/// a layer that sits off the viewport simply resolves to empty and is
/// skipped.
pub struct Layer<D: Draw> {
    pub size: Dimensions,
    pub position: Point,
    /// Paint order, low to high.
    pub z: i16,
    pub visible: bool,
    pub content: D,
}

impl<D: Draw> Layer<D> {
    pub fn new(content: D) -> Self {
        Self {
            size: Dimensions::AUTO,
            position: Point::ZERO,
            z: 0,
            visible: true,
            content,
        }
    }

    #[must_use]
    pub fn with_dimensions(mut self, size: Dimensions) -> Self {
        self.size = size;
        self
    }
    
    pub fn with_position(mut self, position: Point) -> Self {
        self.position = position;
        self
    }
    
    pub fn with_bounds(mut self, bounds: Bounds) -> Self {
        self.position = bounds.origin;
        self.size = Dimensions::from(bounds.size);
        self
    }
    
    #[must_use]
    pub fn with_z(mut self, z: i16) -> Self {
        self.z = z;
        self
    }

    /// The intrinsic size, or `None` for a layer whose size is placement-
    /// decided and therefore never asks its content.
    pub fn measure(&mut self, space: Space) -> Result<Dimensions> {
        if !self.visible || !self.size.is_auto() {
            return Ok(self.size);
        }
        self.size = self.content.measure(space)?;
        dbg!(self.size);
        Ok(self.size)
    }

    /// Resolves this layer's bounds inside `viewport`, in viewport-local
    /// coordinates. Always clipped to the viewport, so the compositor can
    /// blit without bounds checks.
    #[must_use]
    pub fn bounds(&self, viewport: Size) -> Bounds {
        /// Clips `bounds` to a `viewport`-sized box at the origin, saturating to
        /// empty rather than wrapping — a layer past the right edge must resolve to
        /// zero width, not to ~65k.
        Bounds::new(self.position.min_component(Point::new(viewport.width, viewport.height)), self.size.map(viewport).min_component(Size::new(viewport.width.saturating_sub(self.position.x), viewport.height.saturating_sub(self.position.y))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Dimensions);

    impl Draw for Fixed {
        fn measure(&mut self, _space: Space) -> Result<Dimensions> {
            Ok(self.0)
        }
        fn paint(&mut self, _ctx: &mut crate::BufferDrawingContext<'_>) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn fill_takes_the_viewport() {
        let layer = Layer::new(Fixed(Dimensions::new(3, 3)));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::ZERO, Size::new(80, 24))
        );
    }

    #[test]
    fn intrinsic_uses_the_measurement_clamped_to_the_viewport() {
        let mut layer = Layer::new(Fixed(Dimensions::new(200, 3))).with_dimensions(Dimensions::AUTO);
        assert_eq!(layer.measure(Space::MAX).unwrap(), Dimensions::new(200, 3));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::ZERO, Size::new(80, 3))
        );
    }

    #[test]
    fn placement_sized_layers_never_ask_the_content() {
        let mut layer = Layer::new(Fixed(Dimensions::new(9, 9))).with_dimensions(Dimensions::MAX);
        assert_eq!(layer.measure(Space::MAX).unwrap(), Dimensions::AUTO);
    }

    #[test]
    fn an_offscreen_layer_resolves_to_empty() {
        let layer = Layer::new(Fixed(Dimensions::new(0, 0))).with_dimensions(Dimensions::new(10, 10)).with_position(Point::new(70, 20));
        // Saturating, not wrapping: the bug this prevents is a ~65k-wide clip
        // rect and a buffer index panic three layers from the cause.
        assert_eq!(layer.bounds(Size::new(80, 24)).size, Size::new(0, 0));
    }

    #[test]
    fn a_partially_offscreen_layer_is_cropped() {
        let layer = Layer::new(Fixed(Dimensions::new(0, 0))).with_dimensions(Dimensions::new(30, 30)).with_position(Point::new(70, 20));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::new(70, 20), Size::new(10, 4))
        );
    }
}
