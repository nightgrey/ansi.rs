use crate::{Border, FontStyle, FontWeight, Layout, TextDecoration};
use ansi::{Attribute, Color, Style};
use bon::Builder;
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
use maybe::Maybe;
use smallvec::SmallVec;
use std::io;
use std::ops::Deref;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DrawingContextError {
    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("failed to draw character")]
    Char,
    #[error("failed to draw text")]
    Text,
    #[error("failed to draw")]
    Draw,
}

impl From<DrawingContextError> for io::Error {
    fn from(value: DrawingContextError) -> Self {
        match value {
            DrawingContextError::Char => {
                Self::new(io::ErrorKind::InvalidData, "failed to draw character")
            }
            DrawingContextError::Text => {
                Self::new(io::ErrorKind::InvalidData, "failed to draw text")
            }
            DrawingContextError::Draw => Self::new(io::ErrorKind::InvalidData, "failed to draw"),
            DrawingContextError::Io(error) => error,
        }
    }
}

#[derive(Debug, Clone, Default, Builder, Copy)]
pub struct DrawingContextState {
    pub clip: Rect,
    pub origin: Point,
    pub border_style: Option<Border>,
    pub color: Option<Color>,
    pub background: Option<Color>,
    pub text_decoration: Option<TextDecoration>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
}
/// Primitive operations implemented by a drawing backend.
pub trait DrawingContext<const N: usize = 16> {
    type Error;

    fn state(&self) -> &DrawingContextState;
    fn state_mut(&mut self) -> &mut DrawingContextState;

    fn stacks(&self) -> &[DrawingContextState];
    fn stacks_mut(&mut self) -> &mut SmallVec<DrawingContextState, N>;

    fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error>;

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl AsRef<str>,
    ) -> Result<usize, Self::Error>;

    fn char(&mut self, position: impl Into<Point>, ch: char) -> Result<usize, Self::Error>;

    fn save(&mut self) -> &mut Self {
        let state = *self.state();
        self.stacks_mut().push(state);
        self
    }
    fn restore(&mut self) -> &mut Self {
        if let Some(previous) = self.stacks_mut().pop() {
            *self.state_mut() = previous;
        }
        self
    }

    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error>;
    fn finish(&mut self) -> Result<&mut Self, Self::Error> {
        Ok(self)
    }
}

pub trait DrawingContextExt: DrawingContext {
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
        self.state_mut().text_decoration = decoration.into();
        self
    }

    fn underline(&mut self) -> &mut Self {
        self.text_decoration(TextDecoration::Underline)
    }

    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        self.state_mut().font_weight = weight.into();
        self
    }

    fn bold(&mut self) -> &mut Self {
        self.font_weight(FontWeight::Bold)
    }

    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {
        self.state_mut().font_style = style.into();
        self
    }

    fn italic(&mut self) -> &mut Self {
        self.font_style(FontStyle::Italic)
    }

    fn normal(&mut self) -> &mut Self {
        self.font_style(FontStyle::Normal)
            .font_weight(FontWeight::Normal)
    }

    fn layout(&mut self, layout: impl Into<Layout>) -> &mut Self {
        let layout = layout.into();
        let state = self.state_mut();

        if let Some(color) = layout.color {
            state.color.replace(color);
        }
        if let Some(background) = layout.background {
            state.background.replace(background);
        }
        if let Some(decoration) = layout.text_decoration {
            state.text_decoration.replace(decoration);
        }
        if let Some(weight) = layout.font_weight {
            state.font_weight.replace(weight);
        }
        if let Some(style) = layout.font_style {
            state.font_style.replace(style);
        }
        if let Some(border) = layout.border.maybe() {
            state.border_style.replace(border);
        }
        self
    }

    fn style(&mut self, style: Style) -> &mut Self {
        let state = self.state_mut();
        state.color.replace(style.foreground);
        state.background.replace(style.background);
        if style.contains(Attribute::Bold) {
            state.font_weight.replace(FontWeight::Bold);
        }
        if style.contains(Attribute::Italic) {
            state.font_style.replace(FontStyle::Italic);
        }
        if style.contains(Attribute::Underline) {
            state.text_decoration.replace(TextDecoration::Underline);
        }
        if style.contains(Attribute::Strikethrough) {
            state.text_decoration.replace(TextDecoration::Strikethrough);
        }
        self
    }

    fn outline(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = rect.into();

        self.horizontal_line(rect.min, rect.width())?;

        if rect.height() > 1 {
            self.horizontal_line(Point::new(rect.left(), rect.bottom() - 1), rect.width())?;
        }

        if rect.height() > 2 {
            self.vertical_line(Point::new(rect.left(), rect.top() + 1), rect.height() - 2)?;
        }

        if rect.width() > 1 && rect.height() > 2 {
            self.vertical_line(
                Point::new(rect.right() - 1, rect.top() + 1),
                rect.height() - 2,
            )?;
        }

        Ok(self)
    }

    fn border(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let mut rect = rect.into();
        let border = self
            .state()
            .border_style
            .unwrap_or(Border::None)
            .into_symbols();

        rect.max.x = rect.max.x.saturating_sub(border.right_width() as u16);
        rect.max.y = rect.max.y.saturating_sub(border.bottom_width() as u16);

        if rect.is_empty() {
            return Ok(self);
        }

        let draw = |ctx: &mut Self, position: Point, symbol: char| ctx.char(position, symbol);

        draw(self, Point::new(rect.left(), rect.top()), border.top_left)?;
        draw(self, Point::new(rect.right(), rect.top()), border.top_right)?;
        draw(
            self,
            Point::new(rect.left(), rect.bottom()),
            border.bottom_left,
        )?;
        draw(
            self,
            Point::new(rect.right(), rect.bottom()),
            border.bottom_right,
        )?;

        let left_offset = border.left_width() as u16;
        for x in (rect.left() + left_offset)..rect.right() {
            draw(self, Point::new(x, rect.top()), border.top)?;
            draw(self, Point::new(x, rect.bottom()), border.bottom)?;
        }

        let top_offset = border.top_width() as u16;
        for y in (rect.top() + top_offset)..rect.bottom() {
            draw(self, Point::new(rect.left(), y), border.left)?;
            draw(self, Point::new(rect.right(), y), border.right)?;
        }

        Ok(self)
    }

    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        n: u16,
    ) -> Result<&mut Self, Self::Error> {
        let position = position.into();
        self.rect(Rect::new(position.x, position.y, n, 1))
    }

    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        n: u16,
    ) -> Result<&mut Self, Self::Error> {
        let position = position.into();
        self.rect(Rect::new(position.x, position.y, 1, n))
    }

    /// Fill an area using the current glyph and style.
    fn fill(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        self.rect(rect)
    }

    /// Reset an area to unstyled spaces, independently of the current state.
    fn clear(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        self.rect(rect)
    }

    fn with(&mut self, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.save();
        f(self);
        self.restore()
    }

    fn try_with<R>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<R, Self::Error>,
    ) -> Result<R, Self::Error> {
        self.save();
        let result = f(self);
        self.restore();
        result
    }

    fn within(&mut self, rect: impl Into<Rect>, f: impl FnOnce(&mut Self)) -> &mut Self {
        let rect = rect.into();

        self.with(|ctx| {
            ctx.translate(rect.min);
            ctx.intersect(Rect::from(rect.size()));
            f(ctx);
        })
    }
}

impl<D: DrawingContext> DrawingContextExt for D {}
