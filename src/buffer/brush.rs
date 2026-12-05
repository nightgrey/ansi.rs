use crate::{Arena, Cell, Context, Grapheme, GraphemeError, IntoGrapheme, LayoutStyle};
use ansi::{Attribute, Background, Color, Foreground, PartialStyle, Style};
pub use geometry::Point as BrushCtx;
use std::ops::BitOr;

/// Something that can modify a single cell.
///
/// A brush sees exactly one `&mut Cell`. Anything that needs to touch more
/// than one cell (wide graphemes, text layout) is the painter's job, not a
/// brush's.
pub trait Brush: Copy {
    fn paint(&self, cell: &mut Cell, ctx: BrushCtx);
}

impl Brush for Cell {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        *cell = *self;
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
impl<G: IntoGrapheme> Brush for G {
    fn paint(&self, cell: &mut Cell, _ctx: BrushCtx) {
        cell.grapheme = (*self).grapheme().unwrap_or(Grapheme::REPLACEMENT);
    }
}

/// Fallible conversion into a [`Brush`].
///
/// Glyph brushes are validated here: a brush paints one cell, so only
/// single-width graphemes are accepted.
pub trait IntoBrush: Copy {
    type Brush: Brush;
    fn into(self) -> Result<Self::Brush, GraphemeError>;
    fn into_with(self, _arena: &mut Arena) -> Result<Self::Brush, GraphemeError> {
        self.into()
    }

    fn and<B: IntoBrush>(self, other: B) -> Chain<Self, B> {
        Chain(self, other)
    }
}

impl IntoBrush for Cell {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}
impl IntoBrush for LayoutStyle {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}
impl IntoBrush for Style {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}
impl IntoBrush for Option<Style> {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}
impl IntoBrush for PartialStyle {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}
impl IntoBrush for Attribute {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}

impl IntoBrush for Background {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}

impl IntoBrush for Foreground {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}

impl<G: IntoGrapheme> IntoBrush for G {
    type Brush = Grapheme;
    fn into(self) -> Result<Self::Brush, GraphemeError> {
        self.grapheme()
    }
    fn into_with(self, arena: &mut Arena) -> Result<Self::Brush, GraphemeError> {
        arena.try_insert(self)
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

impl<A: IntoBrush, B: IntoBrush> IntoBrush for Chain<A, B> {
    type Brush = Chain<A::Brush, B::Brush>;
    fn into(self) -> Result<Self::Brush, GraphemeError> {
        Ok(Chain(self.0.into()?, self.1.into()?))
    }
    fn into_with(self, arena: &mut Arena) -> Result<Self::Brush, GraphemeError> {
        Ok(Chain(self.0.into_with(arena)?, self.1.into_with(arena)?))
    }
}

/// A brush from a closure. The only brush that currently uses [`BrushCtx`].
#[derive(Debug, Clone, Copy)]
pub struct Map<F: Fn(BrushCtx, &mut Cell) + Copy>(pub F);

impl<F: Fn(BrushCtx, &mut Cell) + Copy> Brush for Map<F> {
    fn paint(&self, cell: &mut Cell, ctx: BrushCtx) {
        (self.0)(ctx, cell)
    }
}

impl<F: Fn(BrushCtx, &mut Cell) + Copy> IntoBrush for Map<F> {
    type Brush = Self;
    fn into(self) -> Result<Self, GraphemeError> {
        Ok(self)
    }
}

// Marker for brushes that only touch style, never the glyph.
//
// Used by `text` and `put`, which own the glyph themselves.
pub trait StyleBrush: Brush {}

impl StyleBrush for LayoutStyle {}
impl StyleBrush for Style {}
impl StyleBrush for PartialStyle {}
impl StyleBrush for Option<Style> {}
impl StyleBrush for Attribute {}
impl StyleBrush for Background {}
impl StyleBrush for Foreground {}

pub trait IntoStyleBrush: IntoBrush<Brush: StyleBrush> {}

impl IntoStyleBrush for LayoutStyle {}
impl IntoStyleBrush for Style {}
impl IntoStyleBrush for PartialStyle {}
impl IntoStyleBrush for Option<Style> {}
impl IntoStyleBrush for Attribute {}
impl IntoStyleBrush for Background {}
impl IntoStyleBrush for Foreground {}
