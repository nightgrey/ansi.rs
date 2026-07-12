use std::ops::Deref;
use crate::{Border, FontStyle, FontWeight, Layout, TextAlign, TextDecoration};
use bon::Builder;
use ansi::{Attribute, Color, Style};
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
use maybe::Maybe;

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
pub trait DrawingContext {
    type Error;

    fn state(&self) -> &DrawingContextState;
    fn state_mut(&mut self) -> &mut DrawingContextState;

    fn clip(&mut self, rect: impl Into<Rect>) -> &mut Self {
        let rect = rect.into();
        let origin = self.state().origin;
        self.state_mut().clip = self.state().clip.intersect(&rect.translate(&origin));
        self
    }

    fn get_clip(&self) -> Rect {
        self.state().clip
    }

    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state_mut().origin += point.into();
        self
    }

    fn get_origin(&self) -> Point {
        self.state().origin
    }

    fn border_style(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.state_mut().border_style = border.into();
        self
    }

    fn get_border_style(&self) -> Option<Border> {
        self.state().border_style
    }

    fn color(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state_mut().color = color.into();;
        self
    }

    fn get_color(&self) -> Option<Color> {
        self.state().color
    }

    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state_mut().background = background.into();;
        self
    }
   
    fn get_background(&self) -> Option<Color> {
        self.state().background
    }
    
    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        self.state_mut().text_decoration = decoration.into();;
        self
    }

    fn underline(&mut self) -> &mut Self {
        self.text_decoration(TextDecoration::Underline)
    }

    fn get_text_decoration(&self) -> Option<TextDecoration> {
        self.state().text_decoration
    }

    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        self.state_mut().font_weight = weight.into();;
        self
    }

    fn bold(&mut self) -> &mut Self {
        self.font_weight(FontWeight::Bold)
    }
    
    fn get_font_weight(&self) -> Option<FontWeight> {
        self.state().font_weight
    }

    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {
        self.state_mut().font_style = style.into();;
        self
    }

    fn italic(&mut self) -> &mut Self {
        self.font_style(FontStyle::Italic)
    }

    fn normal(&mut self) -> &mut Self {
        self.font_style(FontStyle::Normal).font_weight(FontWeight::Normal)
    }

    fn get_font_style(&self) -> Option<FontStyle> {
        self.state().font_style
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

        fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error>;

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl AsRef<str>,
    ) -> Result<usize, Self::Error>;

    fn char(&mut self, position: impl Into<Point>, ch: char) -> Result<usize, Self::Error>;

    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        length: u16,
    ) -> Result<&mut Self, Self::Error>;

    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        length: u16,
    ) -> Result<&mut Self, Self::Error>;

    fn outline(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = rect.into();

        self.horizontal_line(rect.min, rect.width())?;

        if rect.height() > 1 {
            self.horizontal_line(
                Point::new(rect.left(), rect.bottom() - 1),
                rect.width(),
            )?;
        }

        if rect.height() > 2 {
            self.vertical_line(
                Point::new(rect.left(), rect.top() + 1),
                rect.height() - 2
            )?;
        }

        if rect.width() > 1 && rect.height() > 2 {
            self.vertical_line(
                Point::new(rect.right() - 1, rect.top() + 1),
                rect.height() - 2
            )?;
        }

        Ok(self)
    }

    fn border(
        &mut self,
        rect: impl Into<Rect>,
    ) -> Result<&mut Self, Self::Error> {
        let mut rect = rect.into();
        let border = self.get_border_style().unwrap_or(Border::None).into_symbols();

        rect.max.x = rect.max.x.saturating_sub(border.right_width() as u16);
        rect.max.y = rect.max.y.saturating_sub(border.bottom_width() as u16);

        if rect.is_empty() {
            return Ok(self);
        }

        let draw = |ctx: &mut Self, position: Point, symbol: char| {
            ctx.char(
                position,
                symbol
            )
        };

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

    /// Fill an area using the current glyph and style.
    fn fill(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        self.rect(rect)
    }

    /// Reset an area to unstyled spaces, independently of the current state.
    fn clear(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        self.rect(
            rect
        )
    }

    fn save(&mut self) -> &mut Self;
    fn restore(&mut self) -> &mut Self;

    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error>;
    fn finish(&mut self) -> Result<&mut Self, Self::Error>;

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
            ctx.clip(Rect::from(rect.size()));
            f(ctx);
        })
    }
}