use geometry::{Bounds, OrdBy, Point, Size};
use number::{Max, Zero};

use crate::{Dimension, Space, Sizing};

use super::{Draw, Result};

/// A composited plane of content.
///
/// The layer is where **authored intent meets measured fact**:
///
/// - `size: Dimensions` is intent — `Auto` | `Value(n)` | `Percent(p)`, per
///   axis. This is deliberately the same vocabulary the style layer uses on
///   an element, not a private `enum Sizing { Intrinsic, Fixed, Fill }`:
///   that enum was three new names for `Auto`, `Value` and `Percent(1.0)`.
/// - `intrinsic` is fact — the last measurement, in cells. It is the answer
///   `Auto` resolves to, which is why it is stored *beside* the intent and
///   never written over it. A layer that overwrote `size` with its
///   measurement would stop being `Auto` after one frame and never
///   shrink-wrap to growing content again.
///
/// Bounds are viewport-local, so the compositor never subtracts origins, and
/// a layer that sits off the viewport simply resolves to empty and is skipped.
pub struct Layer<D: Draw> {
    /// Authored sizing. Resolved per axis against whatever space the layer is
    /// asked about — see [`resolve`](Self::resolve).
    pub size: Sizing,
    pub position: Point,
    /// Paint order, low to high.
    pub z: i16,
    pub visible: bool,
    pub content: D,
    /// The last measurement, in cells: what `Auto` resolves to.
    intrinsic: Size,
}

impl<D: Draw> Layer<D> {
    /// A layer filling whatever viewport it is composed into.
    ///
    /// `Size::FULL` is `Percent(1.0)` on both axes, and *that single
    /// default is correct in both modes* — because a percentage of an
    /// indefinite axis falls back to auto. Fullscreen offers a definite
    /// height, so the layer fills it; inline offers an indefinite one, so the
    /// layer shrink-wraps and its measurement is what sizes the band. The
    /// mode branch stays in [`Geometry::space`](super::Geometry::space); the
    /// layer never learns which mode it is in.
    pub fn new(content: D) -> Self {
        Self {
            size: Sizing::MAX,
            position: Point::ZERO,
            z: 0,
            visible: true,
            content,
            intrinsic: Size::ZERO,
        }
    }

    #[must_use]
    pub fn with_size(mut self, width: impl Into<Dimension>, height: impl Into<Dimension>) -> Self {
        self.size.width = width.into();
        self.size.height = height.into();
        self
    }

    #[must_use]
    pub fn with_position(mut self, x: u16, y: u16) -> Self {
        self.position.x = x;
        self.position.y = y;
        self
    }

    /// Pins the layer to a definite box. Both axes become `Value`, so the
    /// content is never asked to measure.
    #[must_use]
    pub fn with_bounds(mut self, bounds: Bounds) -> Self {
        self.position = bounds.origin;
        self.size = Sizing::new(Dimension::Value(bounds.size.width), Dimension::Value(bounds.size.height));
        self
    }

    #[must_use]
    pub fn with_z(mut self, z: i16) -> Self {
        self.z = z;
        self
    }

    /// The last measurement, in cells.
    #[must_use]
    pub fn intrinsic(&self) -> Size {
        self.intrinsic
    }

    /// Resolves the authored sizing against `space`, in cells.
    ///
    /// Pure: uses the *recorded* measurement, so it can be called as often as
    /// the compositor likes. [`measure`](Self::measure) is what refreshes it.
    #[must_use]
    pub fn resolve(&self, space: Sizing<Space>) -> Size {
        Size::new(
            self.size.width.resolve_or(space.width, self.intrinsic.width),
            self.size.height.resolve_or(space.height, self.intrinsic.height),
        )
    }

    /// Asks the content to measure itself where the sizing needs an answer,
    /// records it, and returns this layer's resolved size under `space`.
    ///
    /// The content is asked only where resolution is content-shaped — an
    /// `Auto` axis, or a percentage of an indefinite one. A layer sized
    /// entirely by placement never touches its content.
    pub fn measure(&mut self, space: Sizing<Space>) -> Result<Size> {
        if self.visible && (self.size.width.needs_intrinsic(space.width) || self.size.height.needs_intrinsic(space.height)) {
            self.intrinsic = self.content.measure(space)?;
        }

        Ok(self.resolve(space))
    }

    /// Resolves this layer's bounds inside `viewport`, in viewport-local
    /// coordinates, clipped — so the compositor can blit without bounds
    /// checks and an offscreen layer resolves to empty rather than to ~65k.
    ///
    /// A viewport is definite on both axes, so percentages resolve against it
    /// here even when the fit probe left them content-shaped.
    #[must_use]
    pub fn bounds(&self, viewport: Size) -> Bounds {
        let origin = self
            .position
            .min_by(Point::new(viewport.width, viewport.height));
        // `origin` is clamped into the viewport, so the remaining room cannot
        // underflow; saturating anyway keeps that local rather than a fact you
        // have to re-derive from two lines up.
        let room = Size::new(
            viewport.width.saturating_sub(origin.x),
            viewport.height.saturating_sub(origin.y),
        );
        Bounds::new(origin, self.resolve(Sizing::new(Space::Value(room.width), Space::Value(room.height))).min_by(room))
    }
}

#[cfg(test)]
mod tests {
    use number::Max;
    use super::*;
    use crate::Space;

    /// Counts measurements, so "never asks the content" is a real assertion
    /// rather than an inference from the returned size.
    struct Fixed {
        size: Size,
        asked: usize,
    }

    impl Fixed {
        fn new(width: u16, height: u16) -> Self {
            Self {
                size: Size::new(width, height),
                asked: 0,
            }
        }
    }

    impl Draw for Fixed {
        fn measure(&mut self, _space: Sizing<Space>) -> Result<Size> {
            self.asked += 1;
            Ok(self.size)
        }
        fn paint(&mut self, _ctx: &mut crate::BufferDrawingContext<'_>) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_default_layer_fills_a_definite_viewport() {
        let layer = Layer::new(Fixed::new(3, 3));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::ZERO, Size::new(80, 24))
        );
    }

    #[test]
    fn a_percentage_of_an_indefinite_axis_falls_back_to_the_measurement() {
        // The property the whole inline mode rests on: one default sizing
        // (`Percent(1.0)`) fills a definite axis and shrink-wraps an
        // indefinite one, so no layer ever branches on the mode.
        let mut layer = Layer::new(Fixed::new(200, 3));
        let inline = Sizing::new(Space::Value(80), Space::Max);

        assert_eq!(
            layer.measure(inline).unwrap(),
            Size::new(80, 3),
            "definite width fills, indefinite height shrink-wraps"
        );
        assert_eq!(layer.content.asked, 1);
    }

    #[test]
    fn an_auto_axis_uses_the_measurement_clamped_to_the_viewport() {
        let mut layer = Layer::new(Fixed::new(200, 3)).with_size(Dimension::Auto, Dimension::Auto);
        assert_eq!(layer.measure(Sizing::MAX).unwrap(), Size::new(200, 3));
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::ZERO, Size::new(80, 3))
        );
    }

    #[test]
    fn a_measurement_never_overwrites_the_sizing() {
        // The bug this pins: writing the measurement into `size` makes the
        // layer definite, so it never shrink-wraps to grown content again.
        let mut layer = Layer::new(Fixed::new(10, 2)).with_size(Dimension::Auto, Dimension::Auto);
        assert_eq!(layer.measure(Sizing::MAX).unwrap(), Size::new(10, 2));

        layer.content.size = Size::new(10, 7);
        assert_eq!(
            layer.measure(Sizing::MAX).unwrap(),
            Size::new(10, 7),
            "still Auto, so it measures again and follows the content"
        );
        assert_eq!(layer.size, Sizing::both(Dimension::Auto));
    }

    #[test]
    fn placement_sized_layers_never_ask_the_content() {
        let mut layer = Layer::new(Fixed::new(9, 9)).with_size(4, 2);
        assert_eq!(layer.measure(Sizing::MAX).unwrap(), Size::new(4, 2));
        assert_eq!(layer.content.asked, 0, "definite on both axes");
    }

    #[test]
    fn an_invisible_layer_is_never_asked_either() {
        let mut layer = Layer::new(Fixed::new(9, 9)).with_size(Dimension::Auto, Dimension::Auto);
        layer.visible = false;
        layer.measure(Sizing::MAX).unwrap();
        assert_eq!(layer.content.asked, 0);
    }

    #[test]
    fn an_offscreen_layer_resolves_to_empty() {
        let layer = Layer::new(Fixed::new(0, 0))
            .with_size((10), (10))
            .with_position(90, 30);
        // Saturating, not wrapping: the bug this prevents is a ~65k-wide clip
        // rect and a buffer index panic three layers from the cause.
        assert_eq!(layer.bounds(Size::new(80, 24)).size, Size::ZERO);
    }

    #[test]
    fn a_partially_offscreen_layer_is_cropped() {
        let layer = Layer::new(Fixed::new(0, 0))
            .with_size(30, 30)
            .with_position(70, 20);
        assert_eq!(
            layer.bounds(Size::new(80, 24)),
            Bounds::new(Point::new(70, 20), Size::new(10, 4))
        );
    }
}
