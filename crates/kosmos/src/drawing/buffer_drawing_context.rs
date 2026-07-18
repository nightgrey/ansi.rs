use itertools::Itertools;
use crate::drawing::DrawingContext;
use crate::{Border, Buffer, Cells, DrawingContextError, DrawingContextExt, DrawingContextState, FontStyle, FontWeight, Grapheme, Graphemes, Layout, Source, MeasurableSource, TextDecoration};
use ansi::{Attribute, Color, Style};
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
use maybe::Maybe;
use smallvec::SmallVec;
use tinyvec::SliceVec;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// 2D drawing context for terminal buffers.
///
/// Modeled after HTML Canvas — mutable "current state" with a save/restore
/// stack. All coordinates are relative to `origin`; all draws are clipped
/// to the current clip rect.
#[derive(Debug)]
pub struct BufferDrawingContext<'a> {
    buffer: &'a mut Buffer,
    arena: &'a mut Graphemes,
    state: BufferDrawingContextState,
    stacks: SmallVec<BufferDrawingContextState, 16>,
}

impl<'buf> BufferDrawingContext<'buf> {
    /// Create a new context spanning the full buffer.
    pub fn new(buffer: &'buf mut Buffer, arena: &'buf mut Graphemes) -> Self {
        let clip = buffer.bounds(); // full buffer rect
        Self {
            buffer,
            arena,
            state: BufferDrawingContextState {
                clip,
                origin: Point::ZERO,
                border_style: None,
                color: None,
                background: None,
                attributes: None,
                glyph: None,
            },
            stacks: SmallVec::new(),
        }
    }

    pub fn glyph(&mut self, glyph: impl Into<Option<char>>) -> &mut Self {
        self.state.glyph = glyph.into();
        self
    }


    fn style(&self) -> Option<Style> {
        if self.state.attributes.is_none() && self.state.color.is_none() && self.state.background.is_none() {
            return None;
        }
        Some(Style {
            attributes: self.state.attributes.unwrap_or_default(),
            foreground: self.state.color.unwrap_or(Color::None),
            background: self.state.background.unwrap_or(Color::None),
        })
    }

}

impl<'a> DrawingContext for BufferDrawingContext<'a> {
    type Error = DrawingContextError;
    type State = BufferDrawingContextState;

    fn state(&self) -> &Self::State {
        &self.state
    }
    fn state_mut(&mut self) -> &mut Self::State {
        &mut self.state
    }

    fn stacks(&self) -> &[Self::State] {
        &self.stacks
    }

    fn stacks_mut(&mut self) -> SliceVec<'_, Self::State> {
        SliceVec::from(&mut self.stacks)
    }

    // The trait defaults push through `stacks_mut`, a `SliceVec` over the
    // SmallVec's *length* — zero spare capacity, so the first `save` panics.
    // Push/pop the SmallVec directly.
    fn save(&mut self) -> &mut Self {
        let state = self.state;
        self.stacks.push(state);
        self
    }

    fn restore(&mut self) -> &mut Self {
        if let Some(previous) = self.stacks.pop() {
            self.state = previous;
        }
        self
    }

    fn intersect(&mut self, rect: impl Into<Rect>) -> &mut Self {
        let rect = rect.into();
        let origin = self.state().origin;
        self.state_mut().clip = self.state().clip.intersect(&rect.translate(&origin));
        self
    }

    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state_mut().origin += point.into();
        self
    }

    fn border_style(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.state_mut().border_style = border.into();
        self
    }

    fn color(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state_mut().color = color.into();
        self
    }

    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state_mut().background = background.into();
        self
    }

    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        let attributes = self.state_mut().attributes.get_or_insert_default();

        match decoration.into() {
            Some(decoration) => match decoration {
                TextDecoration::None => attributes.remove(Attribute::Underline | Attribute::Strikethrough),
                TextDecoration::Underline => attributes.insert(Attribute::Underline),
                TextDecoration::Strikethrough => attributes.insert(Attribute::Strikethrough),
            },
            None => attributes.remove(Attribute::Underline | Attribute::Strikethrough),
        };

        self
    }

    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {        let attributes = self.state_mut().attributes.get_or_insert_default();
        match style.into() {
            Some(style) => match style {
                FontStyle::Normal => attributes.remove(Attribute::Italic),
                FontStyle::Italic => attributes.insert(Attribute::Italic),
            },
            None => attributes.remove(Attribute::Italic),
        };;
        self
    }

    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        let attributes = self.state_mut().attributes.get_or_insert_default();
        match weight.into() {
            Some(weight) => match weight {
                FontWeight::Normal => attributes.remove(Attribute::Bold),
                FontWeight::Bold => attributes.insert(Attribute::Bold),
            },
            None => attributes.remove(Attribute::Bold),
        };

        self
    }

    fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = self.to_local(rect);

        let grapheme =  self.state.glyph.map(Grapheme::new).unwrap_or(Grapheme::SPACE);
        if let Some(clipped) = self.state.clip.try_intersect(&rect) {
            let width = ' '.width().unwrap_or(0) as u16;
            for y in clipped.top()..clipped.bottom() {
                let mut x = clipped.left();

                while x.saturating_add(width) <= clipped.right() {
                    self.buffer
                        .set_grapheme((x, y), grapheme, width as usize, self.style());
                    x = x.saturating_add(width);
                }
            }
        }

        Ok(self)
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl AsRef<str>,
    ) -> Result<usize, Self::Error> {
        let position = self.to_local(position);
        let clip = &self.state.clip;

        if position.y < clip.min.y || position.y >= clip.max.y {
            return Ok(0);
        }

        let y = position.y;
        let mut x = position.x;
        let mut written = 0;
        let style = self.style();

        for (grapheme, width) in text.as_ref().graphemes(true)
            .filter(|g| !g.contains(char::is_control))
            .map(|g| (g, g.width() as u16))
            .filter(|(_, width)| *width != 0)
        {
            let next_x = x.saturating_add(width);

            if next_x > clip.right() {
                break;
            }

            if x >= clip.left() {
                let grapheme = Grapheme::new((grapheme, &mut *self.arena));
                let index = y as usize * self.buffer.width as usize + x as usize;

                written += Cells::write_grapheme(
                    &mut self.buffer[index..index + width as usize],
                    grapheme,
                    width as usize,
                    style,
                );
            }

            x = next_x;
        }

        Ok(written)
    }

    fn char(&mut self, position: impl Into<Point>, char: char) -> Result<(), Self::Error> {
        let width = char.width().unwrap_or(0);

        self.buffer
            .set_char(self.to_local(position), char, width, self.style())
            .map(|_| ())
            .ok_or(DrawingContextError::Text)
    }

    fn grapheme(&mut self, position: impl Into<Point>, grapheme: impl MeasurableSource) -> Result<(), Self::Error> {
        let width = grapheme.measure().unwrap_or(0);

        self.buffer
            .set_grapheme(self.to_local(position), Grapheme::new(grapheme), width, self.style())
            .map(|_| ())
            .ok_or(DrawingContextError::Text)
    }


    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error> {
        self.buffer.resize(size.width, size.height);
        self.state.clip = self.buffer.bounds();
        Ok(self)
    }

    fn finish(&mut self) -> Result<&mut Self, Self::Error> {
        Ok(self)
    }

    fn clone_from_layout(&mut self, other: &Layout) -> &mut Self {
        self.state.border_style = other.border.into();
        self.state.color = other.color;
        self.state.background = other.background;

        if let Some(decoration) = other.text_decoration {
            self.state.attributes.get_or_insert_default().insert(decoration.into());
        }
        if let Some(weight) = other.font_weight {
            self.state.attributes.get_or_insert_default().insert(weight.into());
        }
        if let Some(style) = other.font_style {
            self.state.attributes.get_or_insert_default().insert(style.into());
        }
        self
    }

    fn clone_from_style(&mut self, style: Style) -> &mut Self {
        if !style.attributes.is_empty() {
            let attributes = self.state.attributes.get_or_insert_default();
            attributes.insert(style.attributes);
        }
        if style.foreground.is_some() {
            self.state.color = Some(style.foreground);
        }
        if style.background.is_some() {
            self.state.background = Some(style.background);
        }
        self

    }
}

#[derive(Debug, Copy, Clone, Default)]
pub struct BufferDrawingContextState {
    pub clip: Rect,
    pub origin: Point,
    pub color: Option<Color>,
    pub background: Option<Color>,
    pub attributes: Option<Attribute>,
    pub border_style: Option<Border>,
    pub glyph: Option<char>,
}

impl DrawingContextState for BufferDrawingContextState {
    fn clip(&self) -> Rect {
        self.clip
    }
    fn origin(&self) -> Point {
        self.origin
    }
    fn border_style(&self) -> Option<Border> {
        self.border_style
    }
    fn color(&self) -> Option<Color> {
        self.color
    }
    fn background(&self) -> Option<Color> {
        self.background
    }
    fn text_decoration(&self) -> Option<TextDecoration> {
        None
    }
    fn font_style(&self) -> Option<FontStyle> {
        None
    }
    fn font_weight(&self) -> Option<FontWeight> {
        None
    }
}