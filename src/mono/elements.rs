use super::layout::{measure, render};
use super::{AnyMono, Mono};
use crate::{Align, BorderStyle, BufferSurface, Painter, PainterError};
use ansi::{PartialStyle, Style};
use derive_more::{Deref, DerefMut};
use geometry::Axis;
use geometry::{Bounded, Edges, Inset, OrdBy, Point, Size};
use number::{SaturatingAdd, SaturatingSub, Zero};
use std::borrow::Cow;
use unicode_width::UnicodeWidthStr;
use crate::PaintContext;

impl Mono for () {
    fn measure(&self, space: Size) -> Size {
        space
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        Ok(())
    }
}
/// A run of text, split into lines on `\n` when measured and painted.
///
/// The natural size is computed once at construction, so repeated
/// [`measure`](Mono::measure) calls are a cheap clamp rather than a rescan.
#[derive(Clone, Debug)]
pub struct Text<'a> {
    text: Cow<'a, str>,
    size: Size,
}

impl<'a> Text<'a> {
    /// A text node with its natural size already measured.
    #[must_use]
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        let text = text.into();
        Self {
            size: Self::measure(&text),
            text,
        }
    }

    fn measure(text: impl AsRef<str>) -> Size {
        let text = text.as_ref();
        let mut size = Size::ZERO;
        if text.is_empty() {
            return size;
        }

        for line in text.split('\n') {
            let w = line.width().min(u16::MAX as usize) as u16;
            if w > size.width {
                size.width = w;
            }
            size.height = size.height.saturating_add(1);
        }

        size
    }
}

impl<'a> From<&'a str> for Text<'a> {
    fn from(text: &'a str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Text<'_> {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}
impl Mono for &str {
    fn measure(&self, space: Size) -> Size {
        Text::measure(self).component_min(space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        for (i, line) in self.split('\n').enumerate() {
            let y = ctx.min_y().saturating_add(i as u16);
            if y >= ctx.max_y() {
                break;
            }
            let _ = ctx.text(Point::new(ctx.min_x(), y), line);
        }

        Ok(())
    }
}
impl Mono for String {
    fn measure(&self, space: Size) -> Size {
        self.as_str().measure(space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        self.as_str().render(ctx)
    }
}
impl Mono for Text<'_> {
    fn measure(&self, space: Size) -> Size {
        self.size.component_min(space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        self.text.as_ref().render(ctx)
    }
}

/// Lay children out left to right along the main axis.
#[derive(Deref, DerefMut)]
pub struct HStack<'a> {
    #[deref]
    #[deref_mut]
    children: Vec<AnyMono<'a>>,
    /// Gap between children, in cells.
    pub spacing: u16,
    /// Cross-axis (vertical) alignment of the children.
    pub align: Align,
}

impl<'a> HStack<'a> {
    /// A horizontal stack with no spacing and `Stretch` alignment.
    #[must_use]
    pub fn new(children: impl IntoIterator<Item = impl Mono + 'a>) -> Self {
        Self {
            children: children
                .into_iter()
                .map(|c| Box::new(c) as AnyMono<'a>)
                .collect(),
            spacing: 0,
            align: Align::Stretch,
        }
    }

    /// Appends more children.
    pub fn with(mut self, children: impl IntoIterator<Item = impl Mono + 'a>) -> Self {
        self.children
            .extend(children.into_iter().map(|c| Box::new(c) as AnyMono<'a>));
        self
    }

    /// Sets the gap between children, in cells.
    #[must_use]
    pub fn spacing(mut self, spacing: u16) -> Self {
        self.spacing = spacing;
        self
    }

    /// Sets the cross-axis alignment of the children.
    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
}

impl<'a> Mono for HStack<'a> {
    fn measure(&self, space: Size) -> Size {
        measure(&self.children, self.spacing, Axis::Horizontal, space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        render(
            ctx,
            &self.children,
            self.spacing,
            self.align,
            Axis::Horizontal,
        )
    }
}

/// Lay children out top to bottom along the main axis.
#[derive(Deref, DerefMut)]
pub struct VStack<'a> {
    #[deref]
    #[deref_mut]
    pub children: Vec<AnyMono<'a>>,
    pub spacing: u16,
    pub align: Align,
}

impl<'a> VStack<'a> {
    /// A vertical stack with no spacing and `Stretch` alignment.
    #[must_use]
    pub fn new<I>(children: I) -> Self
    where
        I: IntoIterator,
        I::Item: Mono + 'a,
    {
        Self {
            children: children
                .into_iter()
                .map(|c| Box::new(c) as AnyMono<'a>)
                .collect(),
            spacing: 0,
            align: Align::Stretch,
        }
    }

    /// Appends more children.
    pub fn with(mut self, children: impl IntoIterator<Item = impl Mono + 'a>) -> Self {
        self.children
            .extend(children.into_iter().map(|c| Box::new(c) as AnyMono<'a>));
        self
    }

    /// Sets the gap between children, in cells.
    #[must_use]
    pub fn spacing(mut self, spacing: u16) -> Self {
        self.spacing = spacing;
        self
    }

    /// Sets the cross-axis alignment of the children.
    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
}

impl<'a> Mono for VStack<'a> {
    fn measure(&self, space: Size) -> Size {
        measure(&self.children, self.spacing, Axis::Vertical, space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        render(
            ctx,
            &self.children,
            self.spacing,
            self.align,
            Axis::Vertical,
        )
    }
}

/// Paint every child into the same region, last on top.

#[derive(Deref, DerefMut)]
pub struct ZStack<'a> {
    #[deref]
    #[deref_mut]
    pub children: Vec<AnyMono<'a>>,
}

impl<'a> ZStack<'a> {
    /// A z-stack: every child paints into the same region, last on top.
    #[must_use]
    pub fn new<I>(children: I) -> Self
    where
        I: IntoIterator,
        I::Item: Mono + 'a,
    {
        Self {
            children: children
                .into_iter()
                .map(|c| Box::new(c) as AnyMono<'a>)
                .collect(),
        }
    }

    /// Appends more children.
    pub fn with(mut self, children: impl IntoIterator<Item = impl Mono + 'a>) -> Self {
        self.children
            .extend(children.into_iter().map(|c| Box::new(c) as AnyMono<'a>));
        self
    }
}

impl Mono for ZStack<'_> {
    fn measure(&self, space: Size) -> Size {
        let mut size = Size::new(0, 0);
        for child in &self.children {
            let child_size = child.measure(space);
            if child_size.width > size.width {
                size.width = child_size.width;
            }
            if child_size.height > size.height {
                size.height = child_size.height;
            }
        }
        size
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        for child in &self.children {
            child.render(ctx)?;
        }
        Ok(())
    }
}

/// Inset a child from the edges of the region it paints into.
#[derive(Clone, Debug)]
pub struct Padding<E> {
    /// The padded child.
    pub inner: E,
    /// The inset per side, in cells.
    pub edges: Edges,
}

impl<E> Padding<E> {
    /// Padding with no inset.
    #[must_use]
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            edges: Edges::ZERO,
        }
    }

    /// Sets all four insets.
    pub fn with(mut self, value: impl Into<Edges>) -> Self {
        self.edges = value.into();
        self
    }

    /// Sets the horizontal (left and right) inset.
    pub fn x(mut self, value: u16) -> Self {
        self.edges.left = value;
        self.edges.right = value;
        self
    }

    /// Sets the vertical (top and bottom) inset.
    pub fn y(mut self, value: u16) -> Self {
        self.edges.top = value;
        self.edges.bottom = value;
        self
    }

    /// Sets the top inset.
    pub fn top(mut self, value: u16) -> Self {
        self.edges.top = value;
        self
    }

    /// Sets the right inset.
    pub fn right(mut self, value: u16) -> Self {
        self.edges.right = value;
        self
    }

    /// Sets the bottom inset.
    pub fn bottom(mut self, value: u16) -> Self {
        self.edges.bottom = value;
        self
    }

    /// Sets the left inset.
    pub fn left(mut self, value: u16) -> Self {
        self.edges.left = value;
        self
    }
}

impl<E: Mono> Mono for Padding<E> {
    fn measure(&self, space: Size) -> Size {
        let inner = self.inner.measure(space.saturating_sub(self.edges));
        inner.saturating_add(self.edges)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        let area = ctx.rect().saturating_sub(self.edges);
        if area.is_degenerate() {
            return Ok(());
        }
        ctx.with(|ctx| {
            ctx.clip(area);
            self.inner.render(ctx)
        })
    }
}
/// Pin a child to an explicit width and/or height, falling back to its
/// measured size where an edge is left as `None`.
#[derive(Clone, Debug)]
pub struct Frame<E> {
    /// The framed child.
    pub inner: E,
    /// The fixed width, or `None` to keep the child's measured width.
    pub width: Option<u16>,
    /// The fixed height, or `None` to keep the child's measured height.
    pub height: Option<u16>,
}

impl<E> Frame<E> {
    /// A frame that keeps the child's natural size on both axes.
    #[must_use]
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            width: None,
            height: None,
        }
    }

    /// Sets both fixed dimensions.
    #[must_use]
    pub fn with(mut self, width: impl Into<Option<u16>>, height: impl Into<Option<u16>>) -> Self {
        self.width = width.into();
        self.height = height.into();
        self
    }

    /// Sets the fixed width.
    #[must_use]
    pub fn width(mut self, width: impl Into<Option<u16>>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the fixed height.
    #[must_use]
    pub fn height(mut self, height: impl Into<Option<u16>>) -> Self {
        self.height = height.into();
        self
    }
}

impl<E: Mono> Mono for Frame<E> {
    fn measure(&self, space: Size) -> Size {
        let inner = self.inner.measure(space);
        Size {
            width: self.width.unwrap_or(inner.width),
            height: self.height.unwrap_or(inner.height),
        }
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        self.inner.render(ctx)
    }
}

/// Draw a border around a child.
#[derive(Clone, Debug)]
pub struct Border<E> {
    /// The bordered child.
    pub inner: E,
    /// The line style the border is drawn with.
    pub style: BorderStyle,
}

impl<E> Border<E> {
    /// A border around `inner` in the `Solid` style.
    #[must_use]
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            style: BorderStyle::Solid,
        }
    }

    /// Sets the border line style.
    #[must_use]
    pub fn style(mut self, style: BorderStyle) -> Self {
        self.style = style;
        self
    }
}

impl<E: Mono> Mono for Border<E> {
    fn measure(&self, space: Size) -> Size {
        let inner_max = Size {
            width: space.width.saturating_sub(2),
            height: space.height.saturating_sub(2),
        };
        let inner = self.inner.measure(inner_max);
        Size {
            width: inner.width.saturating_add(2).min(space.width),
            height: inner.height.saturating_add(2).min(space.height),
        }
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        let area = ctx.rect();
        if area.width() < 2 || area.height() < 2 {
            return Ok(());
        }
        let _ = ctx.border(area, self.style);
        ctx.with(|ctx| {
            ctx.clip(area.saturating_sub(Edges::all(1)));
            self.inner.render(ctx)
        })
    }
}

/// Fill the region with a style (foreground, background, attributes),
/// then paint the child into it.
#[derive(Clone, Debug)]
pub struct Styled<E> {
    /// The styled child.
    pub inner: E,
    /// The style the region is filled and the child painted with.
    pub style: PartialStyle,
}

impl<E> Styled<E> {
    /// A styled wrapper with no style set.
    #[must_use]
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            style: PartialStyle::None,
        }
    }
}

impl<E> ansi::PartialStyled for Styled<E> {
    fn partial_style(&self) -> &PartialStyle {
        &self.style
    }
    fn partial_style_mut(&mut self) -> &mut PartialStyle {
        &mut self.style
    }
}

impl<E: Mono> Mono for Styled<E> {
    fn measure(&self, space: Size) -> Size {
        self.inner.measure(space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        ctx.with(|ctx| {
            ctx.style(self.style);
            let area = ctx.rect();
            let _ = ctx.fill(area);
            self.inner.render(ctx)
        })
    }
}

/// Mark a child as flexible, growing into slack along its stack's main axis.
#[derive(Clone, Debug)]
pub struct Flex<E: Mono> {
    /// The flexed child.
    pub inner: E,
    /// Share of the main-axis slack this child claims.
    pub weight: u16,
}

impl<E: Mono> Flex<E> {
    /// Marks `child` as flexible, claiming `weight` shares of the slack.
    #[must_use]
    pub fn new(child: E, weight: u16) -> Self {
        Self {
            inner: child,
            weight,
        }
    }
}

impl<E: Mono> Mono for Flex<E> {
    fn measure(&self, space: Size) -> Size {
        self.inner.measure(space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        self.inner.render(ctx)
    }

    fn weight(&self) -> u16 {
        self.weight
    }
}
