use super::Stylize;
use super::{
    AlignContent, AlignItems, AlignSelf, Border, Display, FlexDirection, FlexWrap, FontStyle,
    FontWeight, Gap, Insets, JustifyContent, JustifyItems, JustifySelf, Length, Position,
    TextAlign, TextDecoration,
};
use crate::{Sizing, Space};
use ansi::{Attribute, Color};
use compact_str::CompactString;
use number::Zero;
use taffy::prelude::TaffyZero;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    // Block
    pub display: Display,
    pub position: Position,
    pub inset: Insets,
    pub size: Sizing,
    pub min_size: Sizing,
    pub max_size: Sizing,
    // Inline

    // This
    pub padding: Insets,
    pub margin: Insets,
    pub border: Border,

    // Flex
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_basis: Length,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub gap: Gap,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,
    pub align_content: Option<AlignContent>,
    pub justify_items: Option<JustifyItems>,
    pub justify_self: Option<JustifySelf>,
    pub justify_content: Option<JustifyContent>,

    // Inline (inheritable)
    pub color: Option<Color>,
    pub background: Option<Color>,
    pub text_decoration: Option<TextDecoration>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub text_align: Option<TextAlign>,
}

#[allow(non_upper_case_globals)]
impl Style {
    pub const DEFAULT: Style = Style {
        display: Display::Block,
        position: Position::Static,
        margin: Insets::ZERO,
        padding: Insets::ZERO,
        border: Border::None,
        color: None,
        background: None,
        text_decoration: None,
        font_weight: None,
        size: Sizing::both(Length::Auto),
        min_size: Sizing::both(Length::Auto),
        max_size: Sizing::both(Length::Auto),
        gap: Gap::ZERO,
        // Alignment
        align_items: None,
        align_self: None,
        justify_items: None,
        justify_self: None,
        align_content: None,
        justify_content: None,
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::NoWrap,
        flex_grow: 0.0,
        flex_shrink: 1.0,
        flex_basis: Length::Auto,
        font_style: None,
        text_align: None,
        // `auto`, not zero — the CSS default, and the only one that behaves.
        // With zero the *opposite* edge of an absolutely-positioned box is
        // pinned to its container, so `.absolute().top(3).left(36)` on an
        // auto-sized element stretches it to the container's bottom-right
        // corner instead of shrink-wrapping at (36, 3). `Position::Static`
        // is unaffected either way: taffy resolves an auto inset to zero for
        // in-flow boxes.
        inset: Insets::new(Length::Auto, Length::Auto, Length::Auto, Length::Auto),
    };

    #[must_use]
    pub const fn new() -> Self {
        Self::DEFAULT
    }

    #[must_use]
    pub fn inherit(self, parent: &Self) -> Self {
        let mut next = self;

        fn inherit<T>(parent: Option<T>, current: Option<T>) -> Option<T> {
            match (parent, current) {
                (Some(_), Some(x)) => Some(x),
                (Some(x), None) => Some(x),
                (None, Some(x)) => Some(x),
                (None, None) => None,
            }
        }

        next.color = inherit(parent.color, self.color);
        next.background = inherit(parent.background, self.background);
        next.text_decoration = inherit(parent.text_decoration, self.text_decoration);
        next.font_weight = inherit(parent.font_weight, self.font_weight);
        next.font_style = inherit(parent.font_style, self.font_style);
        next.text_align = inherit(parent.text_align, self.text_align);

        next
    }

    #[must_use]
    pub fn is_default(&self) -> bool {
        self == &Self::DEFAULT
    }
}

impl From<ansi::Style> for Style {
    fn from(style: ansi::Style) -> Self {
        let mut result = Self::DEFAULT;

        if style.attributes.contains(ansi::Attribute::Bold) {
            result.font_weight = Some(FontWeight::Bold);
        }
        if style.attributes.contains(ansi::Attribute::Italic) {
            result.font_style = Some(FontStyle::Italic);
        }
        if style.attributes.contains(ansi::Attribute::Underline) {
            result.text_decoration = Some(TextDecoration::Underline);
        }
        if style.attributes.contains(ansi::Attribute::Strikethrough) {
            result.text_decoration = Some(TextDecoration::Strikethrough);
        }

        result.color = Some(style.foreground);
        result.background = Some(style.background);

        result
    }
}

impl From<Style> for ansi::Style {
    fn from(style: Style) -> Self {
        if style.is_default() {
            return ansi::Style::default();
        }
        let mut attributes = ansi::Attribute::empty();

        if let Some(FontWeight::Bold) = style.font_weight {
            attributes.insert(ansi::Attribute::Bold);
        }

        match style.text_decoration {
            Some(TextDecoration::Underline) => attributes.insert(ansi::Attribute::Underline),
            Some(TextDecoration::Strikethrough) => {
                attributes.insert(ansi::Attribute::Strikethrough);
            }
            _ => (),
        }

        if let Some(FontStyle::Italic) = style.font_style {
            attributes.insert(ansi::Attribute::Italic);
        }

        ansi::Style {
            attributes,
            foreground: style.color.unwrap_or_default(),
            background: style.background.unwrap_or_default(),
        }
    }
}

impl From<ansi::PartialStyle> for Style {
    fn from(style: ansi::PartialStyle) -> Self {
        let mut result = Self::DEFAULT;

        if let Some(attr) = style.attributes {
            if attr.contains(ansi::Attribute::Bold) {
                result.font_weight = Some(FontWeight::Bold);
            }
            if attr.contains(ansi::Attribute::Italic) {
                result.font_style = Some(FontStyle::Italic);
            }
            if attr.contains(ansi::Attribute::Underline) {
                result.text_decoration = Some(TextDecoration::Underline);
            }
            if attr.contains(ansi::Attribute::Strikethrough) {
                result.text_decoration = Some(TextDecoration::Strikethrough);
            }
        }
        result.color = style.foreground;
        result.background = style.background;

        result
    }
}

impl From<Style> for ansi::PartialStyle {
    fn from(value: Style) -> Self {
        let mut style = ansi::PartialStyle::None;
        if value.is_default() {
            return style;
        }

        if let Some(FontWeight::Bold) = value.font_weight {
            style.insert(Attribute::Bold);
        }

        match value.text_decoration {
            Some(TextDecoration::Underline) => style.insert(ansi::Attribute::Underline),
            Some(TextDecoration::Strikethrough) => {
                style.insert(ansi::Attribute::Strikethrough);
            }
            _ => (),
        }

        if let Some(FontStyle::Italic) = value.font_style {
            style.insert(ansi::Attribute::Italic);
        }

        style.foreground = value.color;
        style.background = value.background;
        style
    }
}
impl From<Style> for Option<ansi::PartialStyle> {
    fn from(value: Style) -> Self {
        if value.is_default() {
            return None;
        }
        let mut style = ansi::PartialStyle::None;

        if let Some(FontWeight::Bold) = value.font_weight {
            style.insert(Attribute::Bold);
        }

        match value.text_decoration {
            Some(TextDecoration::Underline) => style.insert(ansi::Attribute::Underline),
            Some(TextDecoration::Strikethrough) => {
                style.insert(ansi::Attribute::Strikethrough);
            }
            _ => (),
        }

        if let Some(FontStyle::Italic) = value.font_style {
            style.insert(ansi::Attribute::Italic);
        }

        style.foreground = value.color;
        style.background = value.background;
        Some(style)
    }
}

impl Default for Style {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Stylize for Style {
    fn style(&self) -> &Style {
        self
    }
    fn style_mut(&mut self) -> &mut Style {
        self
    }
}

impl<T: Into<f32>> From<Space<T>> for taffy::AvailableSpace {
    fn from(value: Space<T>) -> Self {
        match value {
            Space::Value(val) => taffy::AvailableSpace::Definite(val.into()),
            Space::Min => taffy::AvailableSpace::MinContent,
            Space::Max => taffy::AvailableSpace::MaxContent,
        }
    }
}

impl<T: Into<f32>> From<Length<T>> for taffy::LengthPercentage {
    fn from(dim: Length<T>) -> Self {
        match dim {
            Length::Auto => taffy::LengthPercentage::ZERO,
            Length::Value(val) => taffy::LengthPercentage::length(val.into()),
            Length::Percent(val) => taffy::LengthPercentage::percent(val),
        }
    }
}

impl<T: Into<f32>> From<Length<T>> for taffy::LengthPercentageAuto {
    fn from(dim: Length<T>) -> Self {
        match dim {
            Length::Auto => taffy::LengthPercentageAuto::auto(),
            Length::Value(val) => taffy::LengthPercentageAuto::length(val.into()),
            Length::Percent(val) => taffy::LengthPercentageAuto::percent(val),
        }
    }
}

impl<T: Into<f32>> From<Length<T>> for taffy::Dimension {
    fn from(dim: Length<T>) -> Self {
        match dim {
            Length::Auto => taffy::Dimension::auto(),
            Length::Value(val) => taffy::Dimension::length(val.into()),
            Length::Percent(val) => taffy::Dimension::percent(val),
        }
    }
}

impl<T: Into<f32>> From<Length<T>> for taffy::CompactLength {
    fn from(dim: Length<T>) -> Self {
        match dim {
            Length::Auto => taffy::CompactLength::auto(),
            Length::Value(val) => taffy::CompactLength::length(val.into()),
            Length::Percent(val) => taffy::CompactLength::percent(val),
        }
    }
}
impl taffy::CoreStyle for Style {
    type CustomIdent = CompactString;

    #[inline(always)]
    fn is_block(&self) -> bool {
        matches!(self.display, Display::Block)
    }

    fn box_sizing(&self) -> taffy::BoxSizing {
        taffy::BoxSizing::BorderBox
    }

    #[inline(always)]
    fn position(&self) -> taffy::Position {
        match self.position {
            Position::Static => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
        }
    }

    #[inline(always)]
    fn inset(&self) -> taffy::Rect<taffy::LengthPercentageAuto> {
        taffy::Rect {
            left: self.inset.left.into(),
            right: self.inset.right.into(),
            top: self.inset.top.into(),
            bottom: self.inset.bottom.into(),
        }
    }

    #[inline(always)]
    fn size(&self) -> taffy::Size<taffy::Dimension> {
        taffy::Size {
            width: self.size.width.into(),
            height: self.size.height.into(),
        }
    }

    #[inline(always)]
    fn min_size(&self) -> taffy::Size<taffy::LengthPercentageAuto> {
        taffy::Size {
            width: self.min_size.width.into(),
            height: self.min_size.height.into(),
        }
    }

    #[inline(always)]
    fn max_size(&self) -> taffy::Size<taffy::LengthPercentageAuto> {
        taffy::Size {
            width: self.max_size.width.into(),
            height: self.max_size.height.into(),
        }
    }

    #[inline(always)]
    fn margin(&self) -> taffy::Rect<taffy::LengthPercentageAuto> {
        taffy::Rect {
            left: self.margin.left.into(),
            right: self.margin.right.into(),
            top: self.margin.top.into(),
            bottom: self.margin.bottom.into(),
        }
    }
    #[inline(always)]
    fn padding(&self) -> taffy::Rect<taffy::LengthPercentage> {
        taffy::Rect {
            left: self.padding.left.into(),
            right: self.padding.right.into(),
            top: self.padding.top.into(),
            bottom: self.padding.bottom.into(),
        }
    }
    #[inline(always)]
    fn border(&self) -> taffy::Rect<taffy::LengthPercentage> {
        let insets = self.border.into_insets();

        taffy::Rect {
            left: insets.left.into(),
            right: insets.right.into(),
            top: insets.top.into(),
            bottom: insets.bottom.into(),
        }
    }
}
impl taffy::BlockContainerStyle for Style {}

impl taffy::BlockItemStyle for Style {}

impl taffy::FlexboxContainerStyle for Style {
    #[inline(always)]
    fn flex_direction(&self) -> FlexDirection {
        self.flex_direction
    }
    #[inline(always)]
    fn flex_wrap(&self) -> taffy::FlexWrap {
        self.flex_wrap
    }
    #[inline(always)]
    fn gap(&self) -> taffy::Size<taffy::LengthPercentage> {
        taffy::Size {
            width: self.gap.h.into(),
            height: self.gap.v.into(),
        }
    }
    #[inline(always)]
    fn align_content(&self) -> Option<taffy::AlignContent> {
        self.align_content.map(Into::into)
    }
    #[inline(always)]
    fn align_items(&self) -> Option<taffy::AlignItems> {
        self.align_items.map(Into::into)
    }
    #[inline(always)]
    fn justify_content(&self) -> Option<taffy::JustifyContent> {
        self.justify_content.map(Into::into)
    }
}

impl taffy::FlexboxItemStyle for Style {
    #[inline(always)]
    fn flex_basis(&self) -> taffy::Dimension {
        self.flex_basis.into()
    }
    #[inline(always)]
    fn flex_grow(&self) -> f32 {
        self.flex_grow
    }
    #[inline(always)]
    fn flex_shrink(&self) -> f32 {
        self.flex_shrink
    }
    #[inline(always)]
    fn align_self(&self) -> Option<taffy::AlignSelf> {
        self.align_self.map(Into::into)
    }
}
