use geometry::Contains;
use crate::{Border, Buffer, DrawingContext, DrawingContextError, DrawingContextExt, DrawingContextState, FontStyle, FontWeight, Grapheme, Graphemes, SourceWidth, TextDecoration};
use ansi::{Attribute, Color, Style};
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size};
use maybe::Maybe;
use smallvec::SmallVec;
use unicode_width::UnicodeWidthChar;
use geometry::Translate;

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
        let clip = buffer.rect(); // full buffer rect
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
    type Stacks = SmallVec<BufferDrawingContextState, 16>;
    
    fn state(&self) -> &Self::State {
        &self.state
    }
    fn state_mut(&mut self) -> &mut Self::State {
        &mut self.state
    }

    fn stacks(&self) -> &Self::Stacks {
        &self.stacks
    }

    fn stacks_mut(&mut self) -> &mut Self::Stacks {
        &mut self.stacks
    }

    fn intersect(&mut self, rect: impl Into<Rect>) -> &mut Self {
        let rect = rect.into();
        let origin = self.state.origin;
        self.state.clip = self.state.clip.intersect(&rect.translate(&origin));
        self
    }

    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state.origin += point.into();
        self
    }

    fn border_style(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.state.border_style = border.into();
        self
    }

    fn color(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state.color = color.into();
        self
    }

    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state.background = background.into();
        self
    }

    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        let attributes = self.state.attributes.get_or_insert_default();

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

    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {        let attributes = self.state.attributes.get_or_insert_default();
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
        let attributes = self.state.attributes.get_or_insert_default();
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
                        .set_grapheme((x, y), grapheme, self.style());
                    x = x.saturating_add(width);
                }
            }
        }

        Ok(self)
    }

    fn line(&mut self, position: impl Into<Point>, text: impl AsRef<str>) -> Result<usize, Self::Error> {
        let position = self.to_local(position);
        let clip = self.state.clip;
        
        if !clip.contains(&position) {
            return Ok(0);
        }

        let style = self.style();
        let text = text.as_ref();

        Ok(self.buffer.set_line_unchecked(position, text, style, &mut self.arena))
    }

    fn char(&mut self, position: impl Into<Point>, source: impl SourceWidth) -> Result<(), Self::Error> {
        let position = self.to_local(position);
        if !self.state.clip.contains(&position) {
            return Ok(());
        }

        self.buffer
            .set_grapheme_unchecked(position, source, self.style());

        Ok(())
    }

    // The trait defaults push through `stacks_mut`, a `SliceVec` over the
    // SmallVec's *length* — zero spare capacity, so the first `save` panics.
    // Push/pop the SmallVec directly.
    fn save(&mut self) -> &mut Self {
        let state = self.state().clone();
        self.stacks_mut().push(state);
        self
    }

    /// Restore the previous drawing state from the stack.
    ///
    /// Pops the most recently saved state from the stack and replaces the current
    /// state with it. This undoes all changes made since the corresponding `save`.
    ///
    /// If the stack is empty, this method does nothing.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn restore(&mut self) -> &mut Self {
        if let Some(previous) = self.stacks_mut().pop() {
            *self.state_mut() = previous;
        }
        self
    }

    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error> {
        self.buffer.resize(size.width, size.height);
        self.state.clip = self.buffer.rect();
        Ok(self)
    }

    fn finish(&mut self) -> Result<&mut Self, Self::Error> {
        Ok(self)
    }

    fn clone_from(&mut self, style: &crate::Style) -> &mut Self {
        self.state.border_style = style.border.into();
        self.state.color = style.color;
        self.state.background = style.background;

        if let Some(decoration) = style.text_decoration {
            self.state.attributes.get_or_insert_default().insert(decoration.into());
        }
        if let Some(weight) = style.font_weight {
            self.state.attributes.get_or_insert_default().insert(weight.into());
        }
        if let Some(slant) = style.font_style {
            self.state.attributes.get_or_insert_default().insert(slant.into());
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
        if let Some(attributes) = self.attributes {
            return if attributes.contains(Attribute::Underline | Attribute::Strikethrough) {
                Some(TextDecoration::Underline)
            } else if attributes.contains(Attribute::Underline) {
                Some(TextDecoration::Underline)
            } else if attributes.contains(Attribute::Strikethrough) {
                Some(TextDecoration::Strikethrough)
            } else {
                Some(TextDecoration::None)
            }
        }
        None

    }
    fn font_style(&self) -> Option<FontStyle> {
        if let Some(attributes) = self.attributes {
            return if attributes.contains(Attribute::Italic) {
                Some(FontStyle::Italic)
            } else {
                Some(FontStyle::Normal)
            }
        }
        Some(FontStyle::Normal)
    }
    fn font_weight(&self) -> Option<FontWeight> {
        if let Some(attributes) = self.attributes {
            return if attributes.contains(Attribute::Bold) {
                Some(FontWeight::Bold)
            } else {
                Some(FontWeight::Normal)
            }
        }
        Some(FontWeight::Normal)
    }
}