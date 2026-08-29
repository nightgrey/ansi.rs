use crate::{
    Arena, Buffer, Cell, Cells, Grapheme, Graphemes, IntoSources, PainterError, RenderCommand,
    Source,
};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect};
use std::ops::Range;

pub trait Surface {
    /// The bounded region of this surface, if known.
    ///
    /// Returns `None` for unbounded surfaces (e.g., a recording surface).
    fn bounds(&self) -> Option<Rect> {
        None
    }
    /// Fill a rectangle with the given grapheme and style.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
    /// Place one grapheme at the given position.
    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
    /// Write text across a row range, starting at `position.start`.
    ///
    /// Text is segmented into grapheme clusters, and each cluster is placed
    /// at the next available column. Drawing stops when the range end is
    /// reached or the text is exhausted.
    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
}

/// Marker trait for surfaces that own mutable access.
///
/// Currently empty; reserved for future bounds that distinguish owned
/// surfaces (like [`BufferSurface`]) from borrowed ones.
pub trait SurfaceMut: Surface {}

/// A [`Surface`] that writes directly into a [`Buffer`] with an [`Arena`]
/// for grapheme interning.
#[derive(Debug)]
pub struct BufferSurface<'a> {
    pub buffer: &'a mut Buffer,
    pub arena: &'a mut Arena,
}

impl Surface for BufferSurface<'_> {
    fn bounds(&self) -> Option<Rect> {
        Some(self.buffer.rect())
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);

        let left = rect.left();
        let right = rect.right();
        for y in rect.range_y() {
            let start = y * self.buffer.width + left;
            let row = &mut self.buffer[start..start + (right - left)];

            match style {
                Some(style) => row.fill(Cell {
                    grapheme: Grapheme::SPACE,
                    style,
                }),
                None => {
                    for cell in row {
                        cell.grapheme = Grapheme::SPACE;
                    }
                }
            }
        }

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);

        self.buffer
            .set_grapheme_unchecked(position, grapheme, style); // + width bookkeeping

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.buffer.set_text_unchecked(position, text, style);

        Ok(())
    }
}
impl SurfaceMut for BufferSurface<'_> {}

/// A [`Surface`] that records drawing operations as [`RenderCommand`]s.
///
/// Text segmentation happens immediately, with one [`RenderCommand::Grapheme`]
/// per cluster. The display list feeds the encoder, never the wire, so
/// nothing is lost by not keeping runs whole. An [`Arena`] is required for
/// grapheme interning.
#[derive(Debug)]
pub struct CommandSurface<'a> {
    pub commands: &'a mut Vec<RenderCommand>,
    pub arena: &'a mut Arena,
}

impl Surface for CommandSurface<'_> {
    /// One [`RenderCommand::Fill`], not a command per cell — the encoder
    /// expands it, and a rectangle is what the caller meant.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Move(rect.top_left()));
        self.commands
            .push(RenderCommand::Fill(rect.size(), Grapheme::inline(grapheme)));

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.commands.push(RenderCommand::Move(position));
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands
            .push(RenderCommand::Grapheme(Grapheme::inline(grapheme)));

        Ok(())
    }

    /// Segments `text` *now* and records one [`RenderCommand::Grapheme`] per cluster.
    ///
    /// The display list feeds the encoder, never the wire directly, so nothing
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`RenderCommand`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        range: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));

        for (x, grapheme) in Cells::new(Graphemes::extended(text, &mut *self.arena)) {
            let width = u16::from(grapheme.column_width());
            if range.start.x.saturating_add(width) > range.end.x {
                break;
            }

            self.commands
                .push(RenderCommand::Move(Point::new(x as u16, range.start.y)));
            self.commands.push(RenderCommand::Grapheme(grapheme));
        }

        Ok(())
    }
}
/// Record drawing operations as [`RenderCommand`]s without arena dependency.
///
/// Text segmentation uses [`Graphemes::inline`], so graphemes must be single
/// characters. Use [`CommandSurface`] when you need arena-based interning for
/// extended clusters.
impl Surface for Vec<RenderCommand> {
    /// One [`RenderCommand::Fill`], not a command per cell — the encoder
    /// expands it, and a rectangle is what the caller meant.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.push(RenderCommand::Style(style.unwrap_or_default()));
        self.push(RenderCommand::Move(rect.top_left()));
        self.push(RenderCommand::Fill(rect.size(), Grapheme::inline(grapheme)));

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.push(RenderCommand::Move(position));
        self.push(RenderCommand::Style(style.unwrap_or_default()));
        self.push(RenderCommand::Grapheme(Grapheme::inline(grapheme)));

        Ok(())
    }

    /// Segments `text` *now* and records one [`RenderCommand::Grapheme`] per cluster.
    ///
    /// The display list feeds the encoder, never the wire directly, so nothing
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`RenderCommand`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        range: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.push(RenderCommand::Style(style.unwrap_or_default()));

        for (x, grapheme) in Cells::new(Graphemes::inline(text)) {
            let width = u16::from(grapheme.column_width());
            if range.start.x.saturating_add(width) > range.end.x {
                break;
            }

            self.push(RenderCommand::Move(Point::new(x as u16, range.start.y)));
            self.push(RenderCommand::Grapheme(grapheme));
        }

        Ok(())
    }
}

/// Direct write into a [`Buffer`] without arena support.
///
/// All graphemes must be inline (single-char). Extended clusters will
/// fail with [`PainterError::Char`].
impl Surface for Buffer {
    fn bounds(&self) -> Option<Rect> {
        Some(self.rect())
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = grapheme.try_inline().map_err(|e| PainterError::Char)?;
        for y in rect.top()..rect.bottom() {
            for x in rect.left()..rect.right() {
                self.set_grapheme((x, y), grapheme, style);
            }
        }

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = grapheme.try_inline().map_err(|e| PainterError::Char)?;

        self.set_grapheme_unchecked(position, grapheme, style); // + width bookkeeping

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.set_text_unchecked(position, text, style);

        Ok(())
    }
}
