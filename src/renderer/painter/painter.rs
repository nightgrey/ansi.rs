use super::*;
use crate::{PaintContext, PainterState};
use derive_more::{Deref, DerefMut};
use geometry::{Bounded, Bounds, Point, Rect, Size};
use smallvec::SmallVec;
use std::borrow::{Borrow, BorrowMut};

/// A drawing context over a [`PaintSurface`], carrying the state that
/// drawing methods need: the clip region, the coordinate origin, and the
/// current style.
///
/// Every drawing call is translated through the origin and clipped
/// against the clip region before reaching the surface.
#[derive(Debug, Clone, Deref, DerefMut)]
pub struct Painter<S> {
    state: PainterState,
    stack: SmallVec<PainterState, 4>,
    #[deref]
    #[deref_mut]
    surface: S,
}

impl<S: PaintSurface> Painter<S> {
    pub fn new(surface: S) -> Self {
        Self {
            state: PainterState::new(surface.rect()),
            stack: SmallVec::new(),
            surface,
        }
    }

    pub fn with_capacity(surface: S, capacity: usize) -> Painter<S> {
        Self {
            state: PainterState::new(surface.rect()),
            stack: SmallVec::with_capacity(capacity),
            surface,
        }
    }

    pub fn with_bounds(surface: S, bounds: impl Bounded) -> Painter<S> {
        Self {
            state: PainterState::new(bounds),
            stack: SmallVec::new(),
            surface,
        }
    }
}

impl<S: PaintSurface> AsRef<S> for Painter<S> {
    fn as_ref(&self) -> &S {
        &self.surface
    }
}

impl<S: PaintSurface> AsMut<S> for Painter<S> {
    fn as_mut(&mut self) -> &mut S {
        &mut self.surface
    }
}
impl<S: PaintSurface> Borrow<S> for Painter<S> {
    fn borrow(&self) -> &S {
        &self.surface
    }
}
impl<S: PaintSurface> BorrowMut<S> for Painter<S> {
    fn borrow_mut(&mut self) -> &mut S {
        &mut self.surface
    }
}
impl<S: PaintSurface> PaintContext for Painter<S> {
    type Surface = S;

    fn surface(&self) -> &Self::Surface {
        &self.surface
    }
    fn surface_mut(&mut self) -> &mut Self::Surface {
        &mut self.surface
    }

    fn state(&self) -> &PainterState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut PainterState {
        &mut self.state
    }

    fn stack(&self) -> &SmallVec<PainterState, 4> {
        &self.stack
    }

    fn stack_mut(&mut self) -> &mut SmallVec<PainterState, 4> {
        &mut self.stack
    }
}
impl<S: PaintSurface> Bounded for Painter<S> {
    fn min_x(&self) -> u16 {
        Bounded::min_x(&self.state.clip)
    }

    fn min_y(&self) -> u16 {
        Bounded::min_y(&self.state.clip)
    }

    fn max_x(&self) -> u16 {
        Bounded::max_x(&self.state.clip)
    }

    fn max_y(&self) -> u16 {
        Bounded::max_y(&self.state.clip)
    }

    fn min(&self) -> Point {
        Bounded::min(&self.state.clip)
    }

    fn max(&self) -> Point {
        Bounded::max(&self.state.clip)
    }

    fn width(&self) -> u16 {
        Bounded::width(&self.state.clip)
    }

    fn height(&self) -> u16 {
        Bounded::height(&self.state.clip)
    }

    fn area(&self) -> usize {
        Bounded::area(&self.state.clip)
    }

    fn is_degenerate(&self) -> bool {
        Bounded::is_degenerate(&self.state.clip)
    }

    fn rect(&self) -> Rect {
        Bounded::rect(&self.state.clip)
    }

    fn bounds(&self) -> Bounds {
        Bounded::bounds(&self.state.clip)
    }

    fn origin(&self) -> Point {
        Bounded::origin(&self.state.clip)
    }

    fn size(&self) -> Size {
        Bounded::size(&self.state.clip)
    }
}
