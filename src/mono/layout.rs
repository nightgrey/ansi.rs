use super::{AnyMono, Mono};
use crate::{Align, BasePaintContext, SurfaceRef, PaintContext, Painter, PainterError};
use geometry::Axis;
use geometry::{Bounded, Rect, Size, Split};
use smallvec::SmallVec;

/// Inline capacity for the per-stack scratch buffers. Stacks of at most this
/// many children lay out with no heap traffic.
pub const STACK_INLINE: usize = 8;

/// Measure a linear run of children along `axis`, summing the main axis and
/// taking the largest cross extent, then clamping to `space`.
pub fn measure(children: &[AnyMono], spacing: u16, axis: Axis, space: Size) -> Size {
    let (mut main, mut cross) = (0u16, 0u16);
    for child in children {
        let sides = child.measure(space).split(axis);
        main = main.saturating_add(sides.horizontal);
        if sides.vertical > cross {
            cross = sides.vertical;
        }
    }
    if children.len() > 1 {
        main = main.saturating_add(spacing.saturating_mul(children.len() as u16 - 1));
    }

    let (width, height) = match axis {
        Axis::Horizontal => (main, cross),
        Axis::Vertical => (cross, main),
    };
    Size {
        width: width.min(space.width),
        height: height.min(space.height),
    }
}

/// Paint a linear run of children, resolving each child's box along `axis`.
pub fn render(
    mut ctx: &mut Painter<SurfaceRef>,
    children: &[AnyMono],
    spacing: u16,
    align: Align,
    axis: Axis,
) -> Result<(), PainterError> {
    let bounds = ctx.bounds();
    layout_for_each(bounds, children, spacing, align, axis, |i, rect| {
        let child = &children[i];
        ctx.with(|ctx| {
            ctx.clip(rect);
            child.paint(ctx)
        })
    })
}

/// Resolve the rectangle each child of a linear stack occupies within `rect`.
///
/// Children are measured naturally, then the main axis hands any slack to the
/// flex children; the cross axis follows `align`. Returns one rect per child,
/// in order.
pub fn layout(
    bounds: Rect,
    children: &[AnyMono],
    spacing: u16,
    align: Align,
    axis: Axis,
) -> SmallVec<Rect, STACK_INLINE> {
    let mut rects: SmallVec<Rect, STACK_INLINE> = SmallVec::with_capacity(children.len());
    let _ = layout_for_each(bounds, children, spacing, align, axis, |_, rect| {
        rects.push(rect);
        Ok(())
    });
    rects
}

/// Resolve each child's rectangle in turn and hand it to `f` alongside the
/// child's index, without materializing the whole list.
fn layout_for_each(
    bounds: Rect,
    children: &[AnyMono],
    spacing: u16,
    align: Align,
    axis: Axis,
    mut f: impl FnMut(usize, Rect) -> Result<(), PainterError>,
) -> Result<(), PainterError> {
    let max = bounds.size();
    let main_axis = bounds.split(axis);

    let len = children.len();
    let mut main: SmallVec<u16, STACK_INLINE> = SmallVec::with_capacity(len);
    let mut cross: SmallVec<u16, STACK_INLINE> = SmallVec::with_capacity(len);
    let mut weights: SmallVec<u16, STACK_INLINE> = SmallVec::with_capacity(len);
    for child in children {
        let sides = child.measure(max).split(axis);
        main.push(sides.horizontal);
        cross.push(sides.vertical);
        weights.push(child.weight());
    }

    distribute(&mut main, &weights, main_axis.horizontal, spacing);

    let mut pos = match axis {
        Axis::Horizontal => bounds.min.x,
        Axis::Vertical => bounds.min.y,
    };

    for i in 0..len {
        let (cross_length, cross_offset) = cross_axis(main_axis.vertical, cross[i], align);

        // Paint the child before advancing to the next slot.
        f(
            i,
            match axis {
                Axis::Horizontal => Rect::new(
                    pos,
                    bounds.min.y.saturating_add(cross_offset),
                    main[i],
                    cross_length,
                ),
                Axis::Vertical => Rect::new(
                    bounds.min.x.saturating_add(cross_offset),
                    pos,
                    cross_length,
                    main[i],
                ),
            },
        )?;

        pos = pos.saturating_add(main[i]);
        if i + 1 < len {
            pos = pos.saturating_add(spacing);
        }
    }
    Ok(())
}

/// Distribute `total` main-axis cells among `sizes`, which begin as the
/// children's natural sizes.
///
/// Inter-child `spacing` is subtracted from the pool first, and any slack is
/// handed to the flex children in proportion to `weights` (`0` = no flex). The
/// rounding remainder goes to the first flex child, so the result sums to
/// exactly `total` whenever a flex child exists and there is room for it.
pub fn distribute(sizes: &mut [u16], weights: &[u16], total: u16, spacing: u16) {
    let n = sizes.len();
    let total_spacing = if n > 1 {
        spacing.saturating_mul(n as u16 - 1)
    } else {
        0
    };
    let base = sizes
        .iter()
        .copied()
        .fold(total_spacing, u16::saturating_add);
    let extra = total.saturating_sub(base);
    if extra == 0 {
        return;
    }

    let total_weight: u64 = weights.iter().map(|&w| w as u64).sum();
    if total_weight == 0 {
        return;
    }

    let mut remaining = extra;
    for (size, &weight) in sizes.iter_mut().zip(weights) {
        if weight == 0 {
            continue;
        }
        let add = (extra as u64 * weight as u64 / total_weight) as u16;
        *size = size.saturating_add(add);
        remaining = remaining.saturating_sub(add);
    }
    // Hand any rounding remainder to the first flex child.
    if remaining > 0 {
        if let Some(i) = weights.iter().position(|&weight| weight > 0) {
            sizes[i] = sizes[i].saturating_add(remaining);
        }
    }
}

/// Size and offset a child on the cross axis: the painted extent and its
/// offset inside a container of `container_size`, given the child's natural
/// size and the stack's `align`. A child larger than the container is clamped
/// to fit, never negative.
pub fn cross_axis(container_size: u16, natural_size: u16, align: Align) -> (u16, u16) {
    let n = natural_size.min(container_size);
    match align {
        Align::Stretch => (container_size, 0),
        Align::Start => (n, 0),
        Align::Center => (n, (container_size - n) / 2),
        Align::End => (n, container_size - n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_axis_alignments() {
        assert_eq!(cross_axis(10, 4, Align::Start), (4, 0));
        assert_eq!(cross_axis(10, 4, Align::Center), (4, 3));
        assert_eq!(cross_axis(10, 4, Align::End), (4, 6));
        assert_eq!(cross_axis(10, 4, Align::Stretch), (10, 0));
        // A child larger than the container is clamped, never negative.
        assert_eq!(cross_axis(3, 10, Align::End), (3, 0));
    }
}
