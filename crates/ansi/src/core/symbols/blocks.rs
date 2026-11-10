/// One orientation of the Unicode block glyphs: which fraction of the cell
/// is filled, in eighths, from the named edge.
///
/// Each constant names an orientation — `TOP` fills from the top, `LEFT`
/// from the left, and so on. Fields an orientation has no glyph for (e.g. a
/// quarter block at the top) are blank.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Block {
    /// 1/8 filled.
    pub one_eighth: char,
    /// 2/8 filled.
    pub two_eighth: char,
    /// 3/8 filled.
    pub three_eighth: char,
    /// 4/8 (half) filled.
    pub four_eighth: char,
    /// 5/8 filled.
    pub five_eighth: char,
    /// 6/8 filled.
    pub six_eighth: char,
    /// 7/8 filled.
    pub seven_eighth: char,
    /// Fully filled (`█` where the family has one).
    pub eight_eighth: char,
}

impl Block {
    /// Blocks filled from the top: `▔` (1/8), `▀` (1/2).
    pub const TOP: Block = Block {
        one_eighth: '▔',
        two_eighth: ' ',
        three_eighth: ' ',
        four_eighth: '▀',
        five_eighth: ' ',
        six_eighth: ' ',
        seven_eighth: ' ',
        eight_eighth: ' ',
    };
    /// Blocks filled from the right: `▕` (1/8), `▐` (1/2), `█` (full), plus
    /// the 2/8–7/8 extensions.
    pub const RIGHT: Block = Block {
        one_eighth: '▕',
        two_eighth: '🮇',
        three_eighth: '🮈',
        four_eighth: '▐',
        five_eighth: '🮉',
        six_eighth: '🮊',
        seven_eighth: '🮋',
        eight_eighth: '█',
    };
    /// Blocks filled from the bottom: `▁` (1/8) through `▇` (7/8), `█` full.
    pub const BOTTOM: Block = Block {
        one_eighth: '▁',
        two_eighth: '▂',
        three_eighth: '▃',
        four_eighth: '▄',
        five_eighth: '▅',
        six_eighth: '▆',
        seven_eighth: '▇',
        eight_eighth: '█',
    };
    /// Blocks filled from the left: `▏` (1/8) through `▉` (7/8), `█` full.
    pub const LEFT: Block = Block {
        one_eighth: '▏',
        two_eighth: '▎',
        three_eighth: '▍',
        four_eighth: '▌',
        five_eighth: '▋',
        six_eighth: '▊',
        seven_eighth: '▉',
        eight_eighth: '█',
    };

    /// The quarter-filled corners: `▘` `▝` `▖` `▗`.
    pub const CORNER: Corner = Corner {
        top_left: '▘',
        top_right: '▝',
        bottom_left: '▖',
        bottom_right: '▗',
    };

    /// The three-quarter-filled corners: `▛` `▜` `▙` `▟`.
    pub const BOLD_CORNER: Corner = Corner {
        top_left: '▛',
        top_right: '▜',
        bottom_left: '▙',
        bottom_right: '▟',
    };

    /// The quarter-filled diagonal glyphs: `▚` (top-left) and `▞`
    /// (top-right).
    pub const DIAGONAL: Diagonal = Diagonal {
        left: '▚',
        right: '▞',
    };

    /// The blocks filled from the top edge.
    #[must_use]
    pub const fn top(&self) -> Self {
        Self::TOP
    }

    /// The blocks filled from the right edge.
    #[must_use]
    pub const fn right(&self) -> Self {
        Self::RIGHT
    }

    /// The blocks filled from the bottom edge.
    #[must_use]
    pub const fn bottom(&self) -> Self {
        Self::BOTTOM
    }

    /// The blocks filled from the left edge.
    #[must_use]
    pub const fn left(&self) -> Self {
        Self::LEFT
    }

    /// The quarter-filled corners.
    #[must_use]
    pub const fn corners(&self) -> Corner {
        Self::CORNER
    }

    /// The three-quarter-filled corners.
    #[must_use]
    pub const fn bold_corners(&self) -> Corner {
        Self::BOLD_CORNER
    }

    /// The quarter-filled diagonal glyphs.
    #[must_use]
    pub const fn diagonal(&self) -> Diagonal {
        Self::DIAGONAL
    }

    /// The quarter-filled block (2/8) of this orientation.
    #[inline]
    #[must_use]
    pub const fn quarter(&self) -> char {
        self.two_eighth
    }

    /// The half-filled block (4/8) of this orientation.
    #[inline]
    #[must_use]
    pub const fn half(&self) -> char {
        self.four_eighth
    }

    /// The three-quarter-filled block (6/8) of this orientation.
    #[inline]
    #[must_use]
    pub const fn three_quarter(&self) -> char {
        self.six_eighth
    }

    /// The fully-filled block of this orientation — blank for `TOP`, which
    /// has no full glyph.
    #[inline]
    #[must_use]
    pub const fn full(&self) -> char {
        self.eight_eighth
    }
}

/// The four corner glyphs of one fill fraction.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Corner {
    /// Top-left corner.
    pub top_left: char,
    /// Top-right corner.
    pub top_right: char,
    /// Bottom-left corner.
    pub bottom_left: char,
    /// Bottom-right corner.
    pub bottom_right: char,
}

/// The two quadrant diagonal glyphs: a quarter cell filled beside one of
/// the two diagonals.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Diagonal {
    /// Quadrant filled beside the `\\` diagonal (lower-left).
    pub left: char,
    /// Quadrant filled beside the `/` diagonal (upper-right).
    pub right: char,
}
