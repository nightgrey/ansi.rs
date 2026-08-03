

// Inline styling
use ansi::Attribute;
use geometry::Edges;
use maybe::Maybe;
use crate::{BorderSymbols, Dimension};

pub type Sizing<T = Dimension> = ::geometry::Size<T>;
pub type Insets<T = Dimension> = ::geometry::Edges<T>;
pub type Gap<T = Dimension> = ::geometry::Sides<T>;

/// Horizontal alignment of each line within the content box.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Maybe)]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    Strikethrough,
}

impl From<bool> for TextDecoration {
    fn from(value: bool) -> Self {
        if value { Self::Underline } else { Self::None }
    }
}

impl From<TextDecoration> for Attribute {
    fn from(value: TextDecoration) -> Self {
        match value {
            TextDecoration::None => Attribute::empty(),
            TextDecoration::Underline => Attribute::Underline,
            TextDecoration::Strikethrough => Attribute::Strikethrough,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum FontWeight {
    #[default]
    Normal,
    Bold,
}

impl From<usize> for FontWeight {
    fn from(value: usize) -> Self {
        match value {
            100..=400 => Self::Normal,
            500..=800 => Self::Bold,
            _ => Self::Normal,
        }
    }
}

impl From<FontWeight> for Attribute {
    fn from(value: FontWeight) -> Self {
        match value {
            FontWeight::Normal => Attribute::empty(),
            FontWeight::Bold => Attribute::Bold,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

// Block styling
impl From<FontStyle> for Attribute {
    fn from(value: FontStyle) -> Self {
        match value {
            FontStyle::Normal => Attribute::empty(),
            FontStyle::Italic => Attribute::Italic,
        }
    }
}

#[derive(Copy, Debug, Clone, PartialEq, Default)]
pub enum Display {
    /// The node is hidden, and it's children will also be hidden
    None,
    Inline,
    #[default]
    Block,
    Flex,
}

/// The positioning strategy for this item.
///
/// WARNING: this enum follows the behavior of [CSS's `position` property](https://developer.mozilla.org/en-US/docs/Web/CSS/position),
/// which can be unintuitive.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Position {
    /// The element is positioned according to the normal flow of the document.
    /// The top, right, bottom, left, and z-index properties have no effect. This is the default value.
    #[default]
    Static,
    /// The offset is computed relative to this item's closest positioned ancestor, if any.
    /// Otherwise, it is placed relative to the origin.
    /// No space is created for the item in the page layout, and its size will not be altered.
    Absolute,
}

/// Visual style of the border that is drawn around a box or table.
///
/// Each variant maps to a concrete set of Unicode (or ASCII) characters that
/// are used for the top, bottom, left, right, corners and edge centers.
#[derive(Copy, Maybe, Clone, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Border {
    #[none]
    None,
    /// A standard border using normal line-drawing characters
    ///
    /// Creates a clean, lightweight border suitable for general use.
    ///
    /// # Example
    /// ```text
    ///  ┌───────┐
    ///  │       │
    ///  │  xxx  │
    ///  │  xxx  │
    ///  │       │
    ///  └───────┘
    /// ```
    #[default]
    Solid,

    /// A bold border using bold line-drawing characters
    ///
    /// Creates a prominent border with increased visual weight.
    ///
    /// # Example
    /// ```text
    ///  ┏━━━━━━━┓
    ///  ┃       ┃
    ///  ┃  xxx  ┃
    ///  ┃  xxx  ┃
    ///  ┃       ┃
    ///  ┗━━━━━━━┛
    /// ```
    Bold,

    /// A rounded border with smooth corners
    ///
    /// Creates a softer, more approachable visual style.
    ///
    /// # Example
    /// ```text
    ///  ╭───────╮
    ///  │       │
    ///  │  xxx  │
    ///  │  xxx  │
    ///  │       │
    ///  ╰───────╯
    /// ```
    Rounded,

    /// A double-line border using pipe-style characters
    ///
    /// Creates a formal, structured appearance with parallel lines.
    ///
    /// # Example
    /// ```text
    ///  ╔═══════╗
    ///  ║       ║
    ///  ║  xxx  ║
    ///  ║  xxx  ║
    ///  ║       ║
    ///  ╚═══════╝
    /// ```
    Double,

    /// A border using single-dashed lines
    ///
    /// Creates a subtle, non-intrusive border for secondary content.
    ///
    /// # Example
    /// ```text
    ///  ┌╌╌╌╌╌╌╌┐
    ///  ╎       ╎
    ///  ╎  xxx  ╎
    ///  ╎  xxx  ╎
    ///  ╎       ╎
    ///  └╌╌╌╌╌╌╌┘
    /// ```
    Dashed,

    /// A bold border using single-dashed lines
    ///
    /// Combines emphasis with visual lightness through dashed styling.
    ///
    /// # Example
    /// ```text
    ///  ┏╍╍╍╍╍╍╍┓
    ///  ╏       ╏
    ///  ╏  xxx  ╏
    ///  ╏  xxx  ╏
    ///  ╏       ╏
    ///  ┗╍╍╍╍╍╍╍┛
    /// ```
    DashedBold,

    /// A border using triple-dashed lines
    ///
    /// Creates a delicate, decorative border with lighter visual weight.
    ///
    /// # Example
    /// ```text
    ///  ┌┄┄┄┄┄┄┄┐
    ///  ┆       ┆
    ///  ┆  xxx  ┆
    ///  ┆  xxx  ┆
    ///  ┆       ┆
    ///  └┄┄┄┄┄┄┄┘
    /// ```
    DashedTriple,

    /// A bold border using triple-dashed lines
    ///
    /// Provides emphasis while maintaining an airy, segmented appearance.
    ///
    /// # Example
    /// ```text
    ///  ┏┅┅┅┅┅┅┅┓
    ///  ┇       ┇
    ///  ┇  xxx  ┇
    ///  ┇  xxx  ┇
    ///  ┇       ┇
    ///  ┗┅┅┅┅┅┅┅┛
    /// ```
    DashedTripleBold,

    /// A border using quadruple-dashed lines
    ///
    /// Creates the most subtle dashed border, ideal for minimal interference.
    ///
    /// # Example
    /// ```text
    ///  ┌┈┈┈┈┈┈┈┐
    ///  ┊       ┊
    ///  ┊  xxx  ┊
    ///  ┊  xxx  ┊
    ///  ┊       ┊
    ///  └┈┈┈┈┈┈┈┘
    /// ```
    DashedQuadruple,

    /// A bold border using quadruple-dashed lines
    ///
    /// Balances prominence with segmentation for distinctive framing.
    ///
    /// # Example
    /// ```text
    ///  ┏┉┉┉┉┉┉┉┓
    ///  ┋       ┋
    ///  ┋  xxx  ┋
    ///  ┋  xxx  ┋
    ///  ┋       ┋
    ///  ┗┉┉┉┉┉┉┉┛
    /// ```
    DashedQuadrupleBold,

    /// A thick border using bold block characters pointing outward
    ///
    /// Creates a solid, impactful frame with maximum visual presence.
    ///
    /// # Example
    /// ```text
    ///  ▛▀▀▀▀▀▀▀▜
    ///  ▌       ▐
    ///  ▌  xxx  ▐
    ///  ▌  xxx  ▐
    ///  ▌       ▐
    ///  ▙▄▄▄▄▄▄▄▟
    /// ```
    BlockThickOuter,

    /// A thick border using block characters pointing inward
    ///
    /// Creates an inverted effect where borders appear to contain the space.
    ///
    /// # Example
    /// ```text
    /// ▗▄▄▄▄▄▄▄▖
    ///  ▌       ▐
    ///  ▌  xxx  ▐
    ///  ▌  xxx  ▐
    ///  ▌       ▐
    ///  ▝▀▀▀▀▀▀▀▘
    /// ```
    BlockThickInner,

    /// A thin border using thin one-eighth block characters
    ///
    /// Creates an extremely subtle frame with minimal visual weight.
    ///
    /// # Example
    /// ```text
    ///  ▁▁▁▁▁▁▁▁▁
    ///  ▏       ▕
    ///  ▏  xxx  ▕
    ///  ▏  xxx  ▕
    ///  ▏       ▕
    ///  ▔▔▔▔▔▔▔▔▔
    /// ```
    BlockThin,

    /// A tall thin border using the `McGugan` rendering technique
    ///
    /// Optimizes vertical alignment for better proportions in terminal display.
    ///
    /// # Example
    /// ```text
    ///  ▕▔▔▔▔▔▔▔▏
    ///  ▕       ▏
    ///  ▕  xxx  ▏
    ///  ▕  xxx  ▏
    ///  ▕       ▏
    ///  ▕▁▁▁▁▁▁▁▏
    /// ```
    BlockThinTall,

    /// A proportional border with balanced visual weight
    ///
    /// Uses four-eighth blocks for top and bottom, eight-eighth for sides,
    /// creating horizontal and vertical lines that appear equal in thickness.
    ///
    /// # Example
    /// ```text
    ///  ▄▄▄▄▄▄▄▄▄
    ///  █       █
    ///  █  xxx  █
    ///  █  xxx  █
    ///  █       █
    ///  ▀▀▀▀▀▀▀▀▀
    /// ```
    BlockMedium,

    /// A tall proportional border with enhanced vertical balance
    ///
    /// Uses eight-eighth blocks for all sides except top and bottom edges,
    /// which use four-eighth blocks to maintain proportional appearance.
    ///
    /// # Example
    /// ```text
    ///  ▕█▀▀▀▀▀▀▀█
    ///  ▕█       █
    ///  ▕█  xxx  █
    ///  ▕█  xxx  █
    ///  ▕█       █
    ///  ▕█▄▄▄▄▄▄▄█
    /// ```
    BlockTallMediumTall,

    /// A solid block border using full-width characters
    ///
    /// Creates the most substantial border with complete visual enclosure.
    ///
    /// # Example
    /// ```text
    ///  ██████████
    ///  █        █
    ///  █  xxx   █
    ///  █  xxx   █
    ///  █        █
    ///  ██████████
    /// ```
    BlockSolid,

    /// An invisible border using whitespace
    ///
    /// Preserves spacing and layout structure without visible border characters.
    /// Useful for consistent padding, layering effects, or placeholder borders.
    ///
    /// # Example
    /// ```text
    ///
    ///
    ///     xxx
    ///     xxx
    ///
    ///
    /// ```
    Invisible,
}

impl Border {
    #[must_use]
    pub fn is_visible(&self) -> bool {
        match self {
            Border::None | Border::Invisible => false,
            _ => true,
        }
    }

    /// Returns the width of the borders as [`Edges`].
    #[must_use]
    pub fn into_edges(self) -> Edges {
        if !self.is_some() {
            return Edges::ZERO;
        }

        self.into_symbols().to_edges()
    }
    
    pub fn into_inset(self) -> Insets {
        if !self.is_some() {
            return Insets::ZERO;
        }

        self.into_symbols().to_inset()
    }
    
    /// Convert a border style into a [`BorderSymbols`].
    #[must_use]
    pub fn into_symbols(self) -> BorderSymbols {
        match self {
            Border::Solid => BorderSymbols::SINGLE,
            Border::Bold => BorderSymbols::BOLD,
            Border::Rounded => BorderSymbols::ROUNDED,
            Border::Double => BorderSymbols::DOUBLE,
            Border::Dashed => BorderSymbols::DASHED,
            Border::DashedBold => BorderSymbols::DASHED_BOLD,
            Border::DashedTriple => BorderSymbols::DASHED_TRIPLE,
            Border::DashedTripleBold => BorderSymbols::DASHED_TRIPLE_BOLD,
            Border::DashedQuadruple => BorderSymbols::DASHED_QUADRUPLE,
            Border::DashedQuadrupleBold => BorderSymbols::DASHED_QUADRUPLE_BOLD,
            Border::BlockThickOuter => BorderSymbols::BLOCK_THICK_OUTER,
            Border::BlockThickInner => BorderSymbols::BLOCK_THICK_INNER,
            Border::BlockThin => BorderSymbols::BLOCK_THIN,
            Border::BlockThinTall => BorderSymbols::BLOCK_THIN_TALL,
            Border::BlockMedium => BorderSymbols::BLOCK_MEDIUM,
            Border::BlockTallMediumTall => BorderSymbols::BLOCK_MEDIUM_TALL,
            Border::BlockSolid => BorderSymbols::BLOCK_SOLID,
            Border::Invisible => BorderSymbols::INVISIBLE,
            Border::None => BorderSymbols::NONE,
        }
    }
}
impl From<Border> for BorderSymbols {
    fn from(style: Border) -> Self {
        style.into_symbols()
    }
}

pub type FlexDirection = taffy::FlexDirection;
pub type FlexWrap = taffy::FlexWrap;

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub enum ItemAlignment {
    #[default]
    /// Items are packed toward the start of the axis
    Start,
    /// Items are packed toward the end of the axis
    End,
    /// Items are packed along the center of the cross axis
    Center,
    /// Items are aligned such as their baselines align
    Baseline,
    /// Stretch to fill the container
    Stretch,
}

impl From<ItemAlignment> for taffy::AlignItems {
    fn from(val: ItemAlignment) -> Self {
        match val {
            ItemAlignment::Start => taffy::AlignItems::START,
            ItemAlignment::End => taffy::AlignItems::END,
            ItemAlignment::Center => taffy::AlignItems::CENTER,
            ItemAlignment::Baseline => taffy::AlignItems::BASELINE,
            ItemAlignment::Stretch => taffy::AlignItems::STRETCH,
        }
    }
}

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum ContentAlignment {
    #[default]
    /// Items are packed toward the start of the axis
    Start,
    /// Items are packed toward the end of the axis
    End,
    /// Items are centered around the middle of the axis
    Center,
    /// Items are stretched to fill the container
    Stretch,
    /// The first and last items are aligned flush with the edges of the container (no gap)
    /// The gap between items is distributed evenly.
    SpaceBetween,
    /// The gap between the first and last items is exactly THE SAME as the gap between items.
    /// The gaps are distributed evenly
    SpaceEvenly,
    /// The gap between the first and last items is exactly HALF the gap between items.
    /// The gaps are distributed evenly in proportion to these ratios.
    SpaceAround,
}

impl From<ContentAlignment> for taffy::AlignContent {
    fn from(val: ContentAlignment) -> Self {
        match val {
            ContentAlignment::Start => taffy::AlignContent::START,
            ContentAlignment::End => taffy::AlignContent::END,
            ContentAlignment::Center => taffy::AlignContent::CENTER,
            ContentAlignment::Stretch => taffy::AlignContent::STRETCH,
            ContentAlignment::SpaceBetween => taffy::AlignContent::SPACE_BETWEEN,
            ContentAlignment::SpaceEvenly => taffy::AlignContent::SPACE_EVENLY,
            ContentAlignment::SpaceAround => taffy::AlignContent::SPACE_AROUND,
        }
    }
}

pub type AlignSelf = AlignItems;
pub type AlignContent = ContentAlignment;
pub type AlignItems = ItemAlignment;
pub type JustifyContent = ContentAlignment;
pub type JustifyItems = ItemAlignment;
pub type JustifySelf = JustifyItems;