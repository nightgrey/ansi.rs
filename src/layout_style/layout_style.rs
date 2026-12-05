use super::LayoutStyled;
use super::{
    AlignContent, AlignItems, AlignSelf, BorderStyle, Display, FlexDirection, FlexWrap, FontStyle,
    FontWeight, Gap, Insets, JustifyContent, JustifyItems, JustifySelf, Length, Position,
    TextAlign, TextDecoration,
};
use crate::{Sizing, Space};
use ansi::{Attribute, Color};
use compact_str::CompactString;
use number::Zero;
use taffy::LengthPercentage;
use taffy::prelude::TaffyZero;

/// The CSS-like style of one document node.
///
/// Unset (`None` or `Auto`/zero) fields mean "inherit or decide during
/// layout"; the inheritable text properties are the `Option`s at the bottom,
/// which [`inherit`](Self::inherit) fills from a parent only when unset.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LayoutStyle {
    /// Whether the node is a block, a flex container, or gone.
    pub display: Display,
    /// In-flow or taken out of it and positioned against an ancestor.
    pub position: Position,
    /// Offsets used by absolutely-positioned nodes.
    pub inset: Insets,
    /// The desired size; `Auto` shrink-wraps.
    pub size: Sizing,
    /// The smallest size the layout may assign.
    pub min_size: Sizing,
    /// The largest size the layout may assign.
    pub max_size: Sizing,

    /// Space between the content and the border.
    pub padding: Insets,
    /// Space between the border and the parent's content.
    pub margin: Insets,
    /// Which borders to draw, and how thick.
    pub border: BorderStyle,

    /// Main axis of a flex container.
    pub flex_direction: FlexDirection,
    /// Whether flex items may wrap to new lines.
    pub flex_wrap: FlexWrap,
    /// Initial main-axis size of a flex item before grow/shrink.
    pub flex_basis: Length,
    /// How much a flex item may grow to fill free space.
    pub flex_grow: f32,
    /// How much a flex item may shrink to fit tight space.
    pub flex_shrink: f32,
    /// Space between flex lines (vertical) and items (horizontal).
    pub gap: Gap,
    /// Cross-axis alignment of a container's items, if overridden.
    pub align_items: AlignItems,
    /// Cross-axis alignment of this item, overriding its container.
    pub align_self: Option<AlignSelf>,
    /// Alignment of wrapped flex lines inside the container.
    pub align_content: AlignContent,
    /// Inline-axis alignment of items inside their grid cell.
    pub justify_items: Option<JustifyItems>,
    /// Inline-axis alignment of this item inside its grid cell.
    pub justify_self: Option<JustifySelf>,
    /// Main-axis distribution of a container's items.
    pub justify_content: JustifyContent,

    // The inheritable text properties: `None` means "inherit from the parent".
    /// The text color.
    pub color: Option<Color>,
    /// The background color.
    pub background: Option<Color>,
    /// Underline or strikethrough, if any.
    pub text_decoration: Option<TextDecoration>,
    /// Bold, if set.
    pub font_weight: Option<FontWeight>,
    /// Italic or normal.
    pub font_style: Option<FontStyle>,
    /// Horizontal alignment of the text content.
    pub text_align: Option<TextAlign>,
}

impl LayoutStyle {
    pub const DEFAULT: LayoutStyle = LayoutStyle {
        display: Display::Block,
        position: Position::Static,
        margin: Insets::ZERO,
        padding: Insets::ZERO,
        border: BorderStyle::None,
        color: None,
        background: None,
        text_decoration: None,
        font_weight: None,
        size: Sizing::both(Length::Auto),
        min_size: Sizing::both(Length::Auto),
        max_size: Sizing::both(Length::Auto),
        gap: Gap::ZERO,
        // Alignment
        align_items: AlignItems::Start,
        align_self: None,
        justify_items: None,
        justify_self: None,
        align_content: AlignContent::Start,
        justify_content: JustifyContent::Start,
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

    /// The default style: block, in-flow, auto-sized, nothing set.
    #[must_use]
    pub const fn new() -> Self {
        Self::DEFAULT
    }

    /// Returns a style with the inheritable text properties filled in from
    /// `parent` wherever this one left them unset.
    #[must_use]
    pub fn inherit(self, parent: &Self) -> Self {
        let mut next = self;
        next.color = parent.color.or(self.color);
        next.background = parent.background.or(self.background);
        next.text_decoration = parent.text_decoration.or(self.text_decoration);
        next.font_weight = parent.font_weight.or(self.font_weight);
        next.font_style = parent.font_style.or(self.font_style);
        next.text_align = parent.text_align.or(self.text_align);
        next
    }

    /// `true` when the style is exactly [`DEFAULT`](Self::DEFAULT).
    #[must_use]
    pub fn is_default(&self) -> bool {
        self == &Self::DEFAULT
    }
}

impl From<ansi::Style> for LayoutStyle {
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

impl From<LayoutStyle> for ansi::Style {
    fn from(style: LayoutStyle) -> Self {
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

impl From<ansi::PartialStyle> for LayoutStyle {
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

impl From<LayoutStyle> for ansi::PartialStyle {
    fn from(value: LayoutStyle) -> Self {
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
impl From<LayoutStyle> for Option<ansi::PartialStyle> {
    fn from(value: LayoutStyle) -> Self {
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

impl Default for LayoutStyle {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl LayoutStyled for LayoutStyle {
    fn style(&self) -> &LayoutStyle {
        self
    }
    fn style_mut(&mut self) -> &mut LayoutStyle {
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
impl taffy::CoreStyle for LayoutStyle {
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
        let symbols = self.border.into_symbols();
        taffy::Rect {
            left: LengthPercentage::length(symbols.left_width() as f32),
            right: LengthPercentage::length(symbols.right_width() as f32),
            top: LengthPercentage::length(symbols.top_width() as f32),
            bottom: LengthPercentage::length(symbols.bottom_width() as f32),
        }
    }
}
impl taffy::BlockContainerStyle for LayoutStyle {}

impl taffy::BlockItemStyle for LayoutStyle {}

impl taffy::FlexboxContainerStyle for LayoutStyle {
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
            width: self.gap.horizontal.into(),
            height: self.gap.vertical.into(),
        }
    }
    #[inline(always)]
    fn align_content(&self) -> taffy::AlignContent {
        self.align_content.into()
    }
    #[inline(always)]
    fn align_items(&self) -> taffy::AlignItems {
        self.align_items.into()
    }
    #[inline(always)]
    fn justify_content(&self) -> taffy::JustifyContent {
        self.justify_content.into()
    }
}

impl taffy::FlexboxItemStyle for LayoutStyle {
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
impl taffy::OofItemStyle for LayoutStyle {}
