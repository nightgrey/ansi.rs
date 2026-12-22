use crate::{Cell, Grapheme, LayoutStyle};
use ansi::{Attribute, Background, Color, Foreground, PartialStyle, Style};
pub use geometry::Point as BrushCtx;
use geometry::Point;
use std::ops::BitOr;

macro_rules! impl_trait {
    ($trait_ident:ident => $($ty:ty),*) => {
        $(
            impl $trait_ident for $ty {}
        )*
    };
}

/// Something that can modify a single cell.
///
/// A brush sees exactly one `&mut Cell`. Anything that needs to touch more
/// than one cell (wide graphemes, text layout) is the painter's job, not a
/// brush's.
pub trait Brush: Copy {
    fn paint(&self, cell: &mut Cell, point: Point);
    fn paint_many(&self, cells: &mut [Cell], point: Point) {
        for (idx, cell) in cells.iter_mut().enumerate() {
            self.paint(cell, Point::new(point.x + idx as u16, point.y));
        }
    }
    fn and<B: Brush>(self, other: B) -> Chain<Self, B> {
        Chain(self, other)
    }
}

pub trait StyleBrush: Brush {}
impl_trait!(StyleBrush => LayoutStyle, Style, PartialStyle, Option<Style>, Attribute, Background, Foreground );

impl Brush for Cell {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        *cell = *self;
    }
    fn paint_many(&self, cells: &mut [Cell], point: Point) {
        cells.fill(*self)
    }
}
impl Brush for LayoutStyle {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style = Style::from(*self);
    }
}
impl Brush for Style {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style = *self;
    }
}
impl Brush for Option<Style> {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style = cell.style.bitor(*self);
    }
}
impl Brush for PartialStyle {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style = cell.style.bitor(*self);
    }
}
impl Brush for Attribute {
    /// Merges, like `PartialStyle`, instead of replacing.
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style.attributes |= *self;
    }
}
impl Brush for Background {
    /// Merges, like `PartialStyle`, instead of replacing.
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style.background = Color::from(*self)
    }
}
impl Brush for Foreground {
    /// Merges, like `PartialStyle`, instead of replacing.
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.style.foreground = Color::from(*self);
    }
}
impl Brush for Grapheme {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.grapheme = (*self);
    }
}
impl Brush for char {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.grapheme = Grapheme::from(*self);
    }
}
impl Brush for u8 {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.grapheme = Grapheme::from(*self);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Chain<A, B>(pub A, pub B);

impl<A: Brush, B: Brush> Brush for Chain<A, B> {
    fn paint(&self, cell: &mut Cell, ctx: BrushCtx) {
        self.0.paint(cell, ctx);
        self.1.paint(cell, ctx);
    }
}

/// A brush from a closure.
#[derive(Debug, Clone, Copy)]
pub struct Map<F: Fn(BrushCtx, &mut Cell) + Copy>(pub F);

impl<F: Fn(BrushCtx, &mut Cell) + Copy> Brush for Map<F> {
    fn paint(&self, cell: &mut Cell, ctx: BrushCtx) {
        (self.0)(ctx, cell)
    }
}
