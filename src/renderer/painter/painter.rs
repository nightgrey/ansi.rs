use super::*;
use crate::{Source, Sources};
use geometry::{Bounded, Bounds, Contains, Intersect, Outer, Point, Rect, Size, Translate};
use smallvec::SmallVec;
use crate::{PaintContext, PainterError, PainterState};

/// A drawing context over a [`PaintSurface`], carrying the state that
/// drawing methods need: the clip region, the coordinate origin, and the
/// current style.
///
/// Every drawing call is translated through the origin and clipped
/// against the clip region before reaching the surface.
#[derive(Debug, Clone)]
pub struct Painter<S: PaintSurface> {
    state: PainterState,
    stack: SmallVec<PainterState, 4>,
    surface: S,
}

impl<S: PaintSurface> Painter<S> {
    pub fn new(surface: S) -> Self {
        Self {
            state: PainterState::new(surface.bounds()),
            stack: SmallVec::new(),
            surface,
        }
    }

    pub fn with_capacity(surface: S, capacity: usize) -> Painter<S> {
        Self {
            state: PainterState::new(surface.bounds()),
            stack: SmallVec::with_capacity(capacity),
            surface,
        }
    }
}
impl<S: PaintSurface> PaintContext for Painter<S> {
    fn bounds(&self) -> Rect {
        self.surface.bounds()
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

    fn fill_with(&mut self, rect: impl Bounded, char: impl Source) -> Result<&mut Self, PainterError> {
        let rect: Rect = rect.rect().translate(self.state.translate);
        if let Some(rect) = self.state.clip.try_intersect(&rect) {
            self.surface.fill(rect, char, self.state.style.into())?;
        }

        Ok(self)
    }

    fn text(&mut self, position: impl Into<Point>, text: impl Sources) -> Result<&mut Self, PainterError> {
        let position: Point =  position.into().translate(self.state.translate);
        let (clip, style) = (self.state.clip, self.state.style.into());

        if clip.contains(&position) {
            self.surface
                .text(position..Point::new(clip.right(), position.y), text, style)?;
        }
        Ok(self)
    }

    fn put(&mut self, position: impl Into<Point>, char: impl Source) -> Result<&mut Self, PainterError> {
        let value = position.into();
        let position: Point = value.translate(self.state.translate);
        let width = char.display_width();
        if width == 0 {
            return Ok(self);
        }
        let (clip, style) = (self.state.clip, self.state.style.into());
        if !clip.contains(&position) || position.x.saturating_add(width as u16) > clip.right() {
            return Ok(self);
        }
        self.surface.put(position, char, style)?;
        Ok(self)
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
