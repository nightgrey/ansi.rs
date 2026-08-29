use super::{Block, LineSymbols};
use crate::{Insets, Length};
use geometry::Edges;
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct BorderSymbols {
    pub top_left: char,
    pub top: char,
    pub top_right: char,

    pub right: char,

    pub bottom_left: char,
    pub bottom: char,
    pub bottom_right: char,

    pub left: char,

    pub horizontal: char,
    pub vertical: char,
}

impl BorderSymbols {
    #[must_use]
    pub fn new(
        top_left: char,
        top: char,
        top_right: char,
        right: char,
        bottom_left: char,
        bottom: char,
        bottom_right: char,
        left: char,
        horizontal: char,
        vertical: char,
    ) -> Self {
        Self {
            top_left,
            top,
            top_right,
            right,
            bottom_left,
            bottom,
            bottom_right,
            left,
            horizontal,
            vertical,
        }
    }

    #[must_use]
    pub fn top_width(&self) -> usize {
        let top_left = self.top_left.width().unwrap_or(0);
        let top = self.top.width().unwrap_or(0);
        let top_right = self.top_right.width().unwrap_or(0);

        top_left.max(top).max(top_right)
    }

    #[must_use]
    pub fn right_width(&self) -> usize {
        let top_right = self.top_right.width().unwrap_or(0);
        let top = self.top.width().unwrap_or(0);
        let bottom_right = self.bottom_right.width().unwrap_or(0);

        top_right.max(top).max(bottom_right)
    }

    #[must_use]
    pub fn left_width(&self) -> usize {
        let top_left = self.top_left.width().unwrap_or(0);
        let left = self.left.width().unwrap_or(0);
        let bottom_left = self.bottom_left.width().unwrap_or(0);

        top_left.max(left).max(bottom_left)
    }

    #[must_use]
    pub fn bottom_width(&self) -> usize {
        let bottom_left = self.bottom_left.width().unwrap_or(0);
        let bottom = self.bottom.width().unwrap_or(0);
        let bottom_right = self.bottom_right.width().unwrap_or(0);

        bottom_left.max(bottom).max(bottom_right)
    }

    #[must_use]
    pub fn horizontal_width(&self) -> usize {
        let left = self.left.width().unwrap_or(0);
        let right = self.right.width().unwrap_or(0);

        left.max(right)
    }

    #[must_use]
    pub fn vertical_width(&self) -> usize {
        let top = self.top.width().unwrap_or(0);
        let bottom = self.bottom.width().unwrap_or(0);

        top.max(bottom)
    }

    #[must_use]
    pub fn to_edges(self) -> Edges {
        Edges::new(
            self.top_width() as u16,
            self.right_width() as u16,
            self.bottom_width() as u16,
            self.left_width() as u16,
        )
    }

    pub fn to_inset(self) -> Insets {
        Insets::new(
            Length::Value(self.top_width() as u16),
            Length::Value(self.right_width() as u16),
            Length::Value(self.bottom_width() as u16),
            Length::Value(self.left_width() as u16),
        )
    }

    #[must_use]
    pub const fn from_line(line: LineSymbols) -> Self {
        Self {
            top_left: line.top_left,
            top_right: line.top_right,
            bottom_left: line.bottom_left,
            bottom_right: line.bottom_right,
            left: line.vertical,
            right: line.vertical,
            top: line.horizontal,
            bottom: line.horizontal,
            vertical: line.vertical,
            horizontal: line.horizontal,
        }
    }
}

impl BorderSymbols {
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
    pub const SINGLE: Self = BorderSymbols::from_line(LineSymbols::LIGHT);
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
    pub const BOLD: Self = BorderSymbols::from_line(LineSymbols::BOLD);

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
    pub const ROUNDED: Self = BorderSymbols::from_line(LineSymbols::ROUNDED);

    /// A border using double-line characters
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
    pub const DOUBLE: Self = BorderSymbols::from_line(LineSymbols::DOUBLE);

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
    pub const DASHED: Self = BorderSymbols::from_line(LineSymbols::DASHED_DOUBLE);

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
    pub const DASHED_BOLD: Self = BorderSymbols::from_line(LineSymbols::DASHED_DOUBLE_BOLD);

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
    pub const DASHED_TRIPLE: Self = BorderSymbols::from_line(LineSymbols::DASHED_TRIPLE);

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
    pub const DASHED_TRIPLE_BOLD: Self = BorderSymbols::from_line(LineSymbols::DASHED_TRIPLE_BOLD);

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
    pub const DASHED_QUADRUPLE: Self = BorderSymbols::from_line(LineSymbols::DASHED_QUADRUPLE);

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
    pub const DASHED_QUADRUPLE_BOLD: Self =
        BorderSymbols::from_line(LineSymbols::DASHED_QUADRUPLE_BOLD);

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
    pub const BLOCK_THICK_OUTER: Self = BorderSymbols {
        top_left: Block::CORNER.top_left,
        top_right: Block::CORNER.top_right,
        bottom_left: Block::CORNER.bottom_left,
        bottom_right: Block::CORNER.bottom_right,

        left: Block::LEFT.four_eighth,
        right: Block::RIGHT.four_eighth,
        top: Block::TOP.four_eighth,
        bottom: Block::BOTTOM.four_eighth,

        horizontal: Block::BOTTOM.four_eighth,
        vertical: Block::BOTTOM.four_eighth,
    };

    /// A thick border using block characters pointing inward
    ///
    /// Creates an inverted effect where borders appear to contain the space.
    ///
    /// # Example
    /// ```text
    /// ▗▄▄▄▄▄▄▄▖
    /// ▐       ▌
    /// ▐  xxx  ▌
    /// ▐  xxx  ▌
    /// ▐       ▌
    /// ▝▀▀▀▀▀▀▀▘
    /// ```
    pub const BLOCK_THICK_INNER: Self = BorderSymbols {
        top_right: Block::CORNER.bottom_left,
        top_left: Block::CORNER.bottom_right,
        bottom_right: Block::CORNER.top_left,
        bottom_left: Block::CORNER.top_right,
        left: Block::RIGHT.four_eighth,
        right: Block::LEFT.four_eighth,
        top: Block::BOTTOM.four_eighth,
        bottom: Block::TOP.four_eighth,

        horizontal: Block::BOTTOM.four_eighth,
        vertical: Block::RIGHT.four_eighth,
    };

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
    pub const BLOCK_THIN: Self = BorderSymbols {
        top_right: Block::TOP.one_eighth,
        top_left: Block::TOP.one_eighth,
        bottom_right: Block::BOTTOM.one_eighth,
        bottom_left: Block::BOTTOM.one_eighth,
        left: Block::LEFT.one_eighth,
        right: Block::RIGHT.one_eighth,
        top: Block::TOP.one_eighth,
        bottom: Block::BOTTOM.one_eighth,
        horizontal: Block::TOP.one_eighth,
        vertical: Block::LEFT.one_eighth,
    };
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
    pub const BLOCK_THIN_TALL: Self = BorderSymbols {
        top_right: LineSymbols::LIGHT.top_right,
        top_left: Block::RIGHT.one_eighth,
        bottom_right: LineSymbols::LIGHT.bottom_right,
        bottom_left: LineSymbols::LIGHT.bottom_left,
        left: Block::LEFT.one_eighth,
        right: Block::RIGHT.one_eighth,
        top: Block::TOP.one_eighth,
        bottom: Block::BOTTOM.one_eighth,
        horizontal: Block::TOP.one_eighth,
        vertical: Block::LEFT.one_eighth,
    };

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
    pub const BLOCK_MEDIUM: Self = BorderSymbols {
        top_left: Block::BOTTOM.four_eighth,
        top: Block::BOTTOM.four_eighth,
        top_right: Block::BOTTOM.four_eighth,

        right: Block::BOTTOM.eight_eighth,

        bottom_left: Block::TOP.four_eighth,
        bottom: Block::TOP.four_eighth,
        bottom_right: Block::TOP.four_eighth,

        left: Block::BOTTOM.eight_eighth,
        horizontal: Block::BOTTOM.four_eighth,
        vertical: Block::BOTTOM.eight_eighth,
    };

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
    pub const BLOCK_MEDIUM_TALL: Self = BorderSymbols {
        top_left: Block::BOTTOM.eight_eighth,
        top: Block::TOP.four_eighth,
        top_right: Block::BOTTOM.eight_eighth,

        right: Block::BOTTOM.eight_eighth,

        bottom_left: Block::TOP.eight_eighth,
        bottom: Block::BOTTOM.four_eighth,
        bottom_right: Block::TOP.eight_eighth,

        left: Block::BOTTOM.eight_eighth,

        horizontal: Block::BOTTOM.eight_eighth,
        vertical: Block::BOTTOM.four_eighth,
    };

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
    pub const BLOCK_SOLID: Self = BorderSymbols {
        top_left: Block::BOTTOM.eight_eighth,
        top: Block::BOTTOM.eight_eighth,
        top_right: Block::BOTTOM.eight_eighth,

        right: Block::BOTTOM.eight_eighth,

        bottom_left: Block::BOTTOM.eight_eighth,
        bottom: Block::BOTTOM.eight_eighth,
        bottom_right: Block::BOTTOM.eight_eighth,

        left: Block::BOTTOM.eight_eighth,

        horizontal: Block::BOTTOM.eight_eighth,
        vertical: Block::BOTTOM.eight_eighth,
    };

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
    pub const INVISIBLE: Self = BorderSymbols {
        top_left: ' ',
        top_right: ' ',
        bottom_left: ' ',
        bottom_right: ' ',
        left: ' ',
        right: ' ',
        top: ' ',
        bottom: ' ',
        horizontal: ' ',
        vertical: ' ',
    };
    pub const NONE: Self = BorderSymbols {
        top_left: ' ',
        top_right: ' ',
        bottom_left: ' ',
        bottom_right: ' ',
        left: ' ',
        right: ' ',
        top: ' ',
        bottom: ' ',
        horizontal: ' ',
        vertical: ' ',
    };
}

impl Default for BorderSymbols {
    fn default() -> Self {
        Self::SINGLE
    }
}
