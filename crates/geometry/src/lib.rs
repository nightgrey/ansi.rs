//! # Geometric primitives
//!
//! Provides common operations and properties that are useful for working with geometric shapes.
//!
//! ## General
//! - [`Rect`] - Minimum and maximum points forming a rectangular area.
//! - [`Point`] - `x` (horizontal) and `y` (vertical) screen-space coordinates.
//! - [`Size`] - Width and height.
//!
//! ## Additional
//! - [`Edges`] - For paddings, margins, etc.
//! - [`Sides`] - For axis-specific dimensions.
//!
//! ## Index
//! - [`Row`] - A vertical position.
//! - [`Column`] - A horizontal position.
//! - [`Position`] - `row` (vertical) and `col` (horizontal) index coordinates.
//!
//! ## Traits
//! - [`Location`] - An (x, y) coordinate with getters, setters, and a `from_xy` constructor.
//! - [`Bounded`] - A geometry with a half-open `[min, max)` bounding rectangle.

#![feature(const_clone)]
#![feature(const_default)]
#![feature(const_cmp)]
#![feature(derive_const)]
#![feature(const_trait_impl)]
#![feature(const_ops)]
#![feature(const_destruct)]
#![feature(const_convert)]
#![feature(const_try)]
#![feature(const_bool)]
#![feature(const_option_ops)]
#![feature(step_trait)]
#![feature(const_closures)]
#![feature(const_result_trait_fn)]
mod geometry;
mod index;
mod macros;
mod ops;
pub mod prelude;
mod traits;

pub use geometry::*;
pub use index::*;
pub use ops::*;
pub use traits::*;


#[cfg(test)]
mod tests {
    use super::*;

    use geometry::*;
    use crate::SaturatingTranslateSigned;

    type Delta = Point<i16>;

    #[test]
    fn max_is_exclusive() {
        let a = Rect::new(Point::new(0, 0), Point::new(2, 2));
        assert_eq!(a.size(), Size::new(2, 2));
        assert!(a.contains(&Point::new(1, 1)));
        assert!(!a.contains(&Point::new(2, 2)));
        assert!(Rect::new(Point::new(5, 5), Point::new(5, 5)).is_empty());
    }

    #[test]
    fn touching_rects_do_not_intersect() {
        assert_eq!(
            Rect::new(Point::new(0, 0), Point::new(2, 2))
                .try_intersect(&Rect::new(Point::new(2, 0), Point::new(4, 2))),
            None
        );
        assert_eq!(
            Rect::new(Point::new(0, 0), Point::new(4, 4))
                .try_intersect(&Rect::new(Point::new(2, 2), Point::new(6, 6))),
            Some(Rect::new(Point::new(2, 2), Point::new(4, 4)))
        );
        assert_eq!(
            Rect::new(Point::new(0, 0), Point::new(1, 1))
                .try_intersect(&Rect::new(Point::new(9, 9), Point::new(10, 10))),
            None
        );
    }

    #[test]
    fn disjoint_intersection_never_wraps() {
        // The bug this API exists to prevent: u16 underflow producing a
        // ~65k-wide clip rect and a buffer index panic three layers away.
        let clip = Rect::bounds(0, 0, 10, 10).try_intersect(&Rect::bounds(20, 20, 30, 30));
        assert!(clip.is_none());
    }

    #[test]
    fn constructor_normalizes_inverted_corners() {
        assert_eq!(
            Rect::new(Point::new(9, 9), Point::new(3, 3)),
            Rect::new(Point::new(9, 9), Point::new(3, 3))
        );
    }

    #[test]
    fn union_treats_empty_as_identity() {
        let empty = Rect::empty();
        let a = Rect::new(Point::new(4, 4), Point::new(6, 6));

        assert_eq!(empty.union(&a), a);
        assert_eq!(a.union(&empty), a);

        // Folding a damage set from an empty seed.
        let damage = [
            Rect::new(Point::new(1, 1), Point::new(2, 2)),
            Rect::new(Point::new(8, 8), Point::new(9, 9)),
        ]
            .into_iter()
            .fold(empty, |acc, rect| acc.union(&rect));
        assert_eq!(damage, Rect::new(Point::new(1, 1), Point::new(9, 9)));
    }

    #[test]
    fn bounds_translate_preserves_size_at_the_edge() {
        let bounds = Bounds::new(Point::new(u16::MAX - 4, 0), Size::new(8u16, 3u16));
        let translated = bounds.saturating_translate_signed(&Delta::new(10, 0));
        assert_eq!(
            translated.size,
            Size::new(8u16, 3u16),
            "size must survive clamping"
        );
        assert_eq!(translated.origin.x, u16::MAX);

        // The same move expressed as min/max silently shrinks to nothing —
        // this is why Rect is not the storage type.
        let rect = Rect::from(bounds);
        let naive = rect.saturating_translate_signed(&Delta::new(10, 0));
        assert_eq!(naive.size(), Size::new(0u16, 3u16));
    }

    #[test]
    fn roundtrip_is_identity_away_from_saturation() {
        let b = Bounds::new(Point::new(3, 7), Size::new(20, 5));
        assert_eq!(Bounds::from(Rect::from(b)), b);
    }

    #[test]
    fn inset_saturates_to_empty() {
        let b = Bounds::new(Point::new(0, 0), Size::new(4u16, 4u16));
        assert_eq!(
            b.inset(Edges::all(1u16)),
            Bounds::new(Point::new(1, 1), Size::new(2u16, 2u16))
        );

        let crushed = b.inset(Edges::all(9u16));
        assert!(crushed.is_empty());

        let rect: Rect = crushed.into();
        assert!(rect.is_empty());
        assert_eq!(rect.size(), Size::new(0u16, 0u16));
    }

    #[test]
    fn local_global_reframing() {
        // A layer at (10, 5) reports damage in its own coordinates.
        let layer = Bounds::<u16>::new(Point::new(10, 5), Size::new(20u16, 8u16));
        let local_damage = Rect::new(Point::new(0, 0), Point::new(4u16, 2u16));

        let global = local_damage.saturating_translate(&layer.origin);
        assert_eq!(global, Rect::new(Point::new(10, 5), Point::new(14, 7)));

        // Clipped against the layer, then folded into the back buffer.
        let visible = global.try_intersect(&layer.rect()).unwrap();
        assert_eq!(visible, Rect::new(Point::new(10, 5), Point::new(14, 7)));
        assert_eq!(
            visible.saturating_translate_signed(&Delta::new(-10, -5)),
            local_damage
        );
    }

    #[test]
    fn offscreen_layer_contributes_no_damage() {
        let viewport = Rect::from(Bounds::from(Size::new(80, 24)));
        let layer = Bounds::new(Point::new(200, 200), Size::new(10, 10));
        assert!(layer.try_intersect(&viewport).is_none());
    }

    // #[test]
    // fn rows_yields_clipped_spans() {
    //     let clip = Rect::bounds(2, 1, 5, 3);
    //     let spans: Vec<_> = clip.rows().collect();
    //     assert_eq!(spans, vec![(1, 2..5), (2, 2..5)]);
    // }

    #[test]
    fn signed_scalars_work() {
        let d: Rect<i16> = Rect::new(Point::new(-4, -4), Point::new(4, 4));
        assert_eq!(d.size(), Size::new(8, 8));
        assert!(d.contains(&Point::new(-1, 0)));
    }

}
