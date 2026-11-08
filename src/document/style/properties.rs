use crate::symbols::BorderSymbols;
use ansi::Attribute;
use maybe::Maybe;
use number::{Max, Min, Number, One, TryFromAny, Zero};
use std::fmt;
use std::marker::Destruct;

/// A width and height, both [`Length`]s.
pub type Sizing = ::geometry::Size<Length>;
/// A width and height, both [`Space`]s.
pub type Spacing = ::geometry::Size<Space>;
/// One [`Length`] per side: top, right, bottom, left.
pub type Insets = ::geometry::Edges<Length>;
/// One [`Length`] per axis: horizontal and vertical.
pub type Gap = ::geometry::Sides<Length>;

/// The amount of space a node is laid out against: a definite number or an
/// indefinite constraint.
#[derive(Copy, Debug)]
#[derive_const(Clone, PartialEq, Default, Eq)]
pub enum Space<T = u16> {
    /// The amount of space available is a definite number.
    Value(T),
    #[default]
    /// The amount of space available is indefinite and the node should be laid out under a min-content constraint
    Min,
    /// The amount of space available is indefinite and the node should be laid out under a max-content constraint
    Max,
}

impl<T> Space<T> {
    /// A definite amount of space.
    #[must_use]
    pub const fn new(value: impl [const] Into<T> + Copy) -> Self {
        Self::Value(value.into())
    }

    /// Resolve the constraint against the given min/max-content sizes.
    pub fn resolve(self, min: T, max: T) -> T {
        match self {
            Self::Value(value) => value,
            Self::Min => min,
            Self::Max => max,
        }
    }
}

impl<T: Min + Max> Space<T> {
    /// Collapse to a number, treating the min/max constraints as the
    /// smallest and largest representable values.
    pub fn into(self) -> T {
        match self {
            Self::Value(value) => value,
            Self::Min => T::MIN,
            Self::Max => T::MAX,
        }
    }
}

const impl<T: [const] Zero> Zero for Space<T> {
    const ZERO: Self = Self::Value(T::ZERO);
}

const impl<T: [const] One> One for Space<T> {
    const ONE: Self = Self::Value(T::ONE);
}
const impl<T: [const] Max> Max for Space<T> {
    const MAX: Self = Self::Max;
}

const impl<T: [const] Min> Min for Space<T> {
    const MIN: Self = Self::Min;
}

// Not `impl<T> From<T> for Space<T>`: `smallvec` 2 ships a blanket
// `impl<Item, const INLINE: usize, Heap> From<SmallVec<Item, INLINE, Heap>>
// for <Vec<Item, Global> as Like>::Type`, and coherence cannot rule out that
// this projection *is* `Space<T>`, so a fully generic `From` here is rejected
// as overlapping (E0119). The payload is `u16` everywhere in this crate, so
// the conversion is implemented for it only.
const impl From<u16> for Space<u16> {
    fn from(value: u16) -> Self {
        Space::Value(value)
    }
}


const impl<T> From<Space<T>> for Length<T>
where
    T: [const] Destruct,
{
    fn from(value: Space<T>) -> Self {
        match value {
            Space::Value(value) => Length::Value(value),
            Space::Min => Length::Auto,
            Space::Max => Length::Auto,
        }
    }
}
/// A length for layout: `Auto` (the content decides), a definite number, or
/// a percentage of the space offered.
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Default)]
pub enum Length<T = u16> {
    /// Unresolved: the axis is answered by measuring the content.
    #[default]
    Auto,
    /// A definite number.
    Value(T),
    /// A fraction (0.0–1.0) of the offered space.
    Percent(f32),
}

const impl<T> Length<T> {
    /// `true` when the length is `Auto`.
    #[inline]
    pub fn is_auto(self) -> bool
    where
        Self: [const] Destruct,
    {
        matches!(self, Self::Auto)
    }

    /// Resolves authored intent by arithmetic alone.
    ///
    /// - `Value(n)` → `n`, whatever is on offer — a definite length does not
    ///   need a basis, and reporting one as unresolved would hand a
    ///   placement-sized box back to the content to decide.
    /// - `Percent(p)` of a **definite** basis → `basis × p`
    /// - `Percent(p)` of an **indefinite** basis → `None`. It has no
    ///   arithmetic answer and falls back to auto, exactly as taffy does —
    ///   the fallback that makes the stock `Percent(1.0)` root shrink-wrap in
    ///   inline mode with zero configuration.
    /// - `Auto` → `None`, by definition.
    ///
    /// `None` therefore means exactly one thing — **the content decides this
    /// axis** — which is why [`needs_content`](Self::needs_content) is defined
    /// in terms of this method rather than re-deriving the same three cases.
    /// An overflowing percentage saturates rather than returning `None`, so
    /// arithmetic failure can never masquerade as authored intent.
    pub fn resolve(self, space: Space<T>) -> Option<T>
    where
        T: [const] Number + [const] Max,
    {
        match self {
            Self::Value(value) => Some(value),
            Self::Percent(fraction) => match space {
                Space::Value(basis) => Some(
                    T::try_from_any((f32::from_any(basis) * fraction).round()).unwrap_or(T::MAX),
                ),
                _ => None,
            },
            Self::Auto => None,
        }
    }

    /// Whether this axis can only be answered by measuring the content.
    #[inline]
    pub fn needs_content(self, space: Space<T>) -> bool
    where
        T: [const] Number + [const] Max,
    {
        self.resolve(space).is_none()
    }
}

const impl<T: [const] Zero> Zero for Length<T> {
    const ZERO: Self = Self::Value(T::ZERO);
}

const impl<T: [const] One> One for Length<T> {
    const ONE: Self = Self::Value(T::ONE);
}
const impl<T: [const] Max> Max for Length<T> {
    const MAX: Self = Self::Percent(1.0);
}
const impl<T: [const] Min> Min for Length<T> {
    const MIN: Self = Self::Auto;
}
// Same coherence limitation as `Space`'s `From` impl above: a blanket
// `impl<T> From<T> for Length<T>` collides with `smallvec`'s
// `From<SmallVec<..>>`. Only one integer impl may exist, or integer literals
// passed to `impl Into<Length>` setters would become ambiguous.
const impl From<u16> for Length {
    fn from(value: u16) -> Self {
        Self::Value(value)
    }
}

const impl From<f32> for Length {
    fn from(value: f32) -> Self {
        Self::Percent(value)
    }
}

impl<T: fmt::Display> fmt::Display for Length<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Length::Value(n) => write!(f, "{}", *n),
            Length::Percent(n) => write!(f, "{:?}%", *n * 100.0),
            Length::Auto => write!(f, "Auto"),
        }
    }
}
impl<T: fmt::Debug> fmt::Debug for Length<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Length::Value(n) => write!(f, "{:?}", *n),
            Length::Percent(n) => write!(f, "{:?}%", *n * 100.0),
            Length::Auto => write!(f, "Auto"),
        }
    }
}

/// Horizontal alignment of each line within the content box.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// A text decoration line drawn through the element's text.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Maybe)]
pub enum TextDecoration {
    #[default]
    /// No decoration.
    None,
    /// A line under the text.
    Underline,
    /// A line through the middle of the text.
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

/// How heavy the text is drawn.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum FontWeight {
    #[default]
    /// Regular weight.
    Normal,
    /// Bold weight.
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

/// How the text is slanted.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum FontStyle {
    #[default]
    /// Upright text.
    Normal,
    /// Slanted text.
    Italic,
}

impl From<FontStyle> for Attribute {
    fn from(value: FontStyle) -> Self {
        match value {
            FontStyle::Normal => Attribute::empty(),
            FontStyle::Italic => Attribute::Italic,
        }
    }
}

/// How a node participates in its parent's layout.
#[derive(Copy, Debug, Clone, PartialEq, Default)]
pub enum Display {
    /// The node is hidden, and it's children will also be hidden
    None,
    /// The node flows inline with its siblings.
    Inline,
    /// The node is a block: it starts a new line and stacks its children.
    #[default]
    Block,
    /// The node is a flex container for its children.
    Flex,
}

/// The positioning strategy for this item.
///
/// WARNING: this enum follows the behavior of [CSS's `position` property](https://developer.mozilla.org/en-US/docs/Web/CSS/position),
/// which can be unintuitive.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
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

pub type BorderStyle = crate::symbols::BorderStyle;
pub type LineStyle = crate::symbols::LineStyle;

pub type FlexDirection = taffy::FlexDirection;
pub type FlexWrap = taffy::FlexWrap;

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub enum Align {
    #[default]
    /// Aligns toward the start of the axis
    Start,
    /// Aligns toward the end of the axis
    End,
    /// Aligns along the center of the cross axis
    Center,
    /// Stretches to fill the parent container
    Stretch,
}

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

// The CSS alignment properties share value sets, so the role-specific
// names in [`Style`](super::Style) are aliases of these two.
/// Cross-axis alignment of a flex item.
pub type AlignSelf = AlignItems;
/// Alignment of wrapped flex lines inside a container.
pub type AlignContent = ContentAlignment;
/// Cross-axis alignment of a container's flex items.
pub type AlignItems = ItemAlignment;
/// Main-axis distribution of a container's items.
pub type JustifyContent = ContentAlignment;
/// Inline-axis alignment of an item in its grid cell.
pub type JustifyItems = ItemAlignment;
/// Inline-axis alignment of a single item in its grid cell.
pub type JustifySelf = JustifyItems;
