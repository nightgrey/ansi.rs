#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Block {
    pub one_eighth: char,
    pub two_eighth: char,
    pub three_eighth: char,
    pub four_eighth: char,
    pub five_eighth: char,
    pub six_eighth: char,
    pub seven_eighth: char,
    pub eight_eighth: char,
}

impl Block {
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

    pub const CORNER: Corner = Corner {
        top_left: '▘',
        top_right: '▝',
        bottom_left: '▖',
        bottom_right: '▗',
    };

    pub const BOLD_CORNER: Corner = Corner {
        top_left: '▛',
        top_right: '▜',
        bottom_left: '▙',
        bottom_right: '▟',
    };

    pub const DIAGONAL: Diagonal = Diagonal {
        left: '▚',
        right: '▞',
    };

    #[must_use]
    pub const fn top(&self) -> Self {
        Self::TOP
    }

    #[must_use]
    pub const fn right(&self) -> Self {
        Self::RIGHT
    }

    #[must_use]
    pub const fn bottom(&self) -> Self {
        Self::BOTTOM
    }

    #[must_use]
    pub const fn left(&self) -> Self {
        Self::LEFT
    }

    #[must_use]
    pub const fn corners(&self) -> Corner {
        Self::CORNER
    }

    #[must_use]
    pub const fn bold_corners(&self) -> Corner {
        Self::BOLD_CORNER
    }

    #[must_use]
    pub const fn diagonal(&self) -> Diagonal {
        Self::DIAGONAL
    }

    #[inline]
    #[must_use]
    pub const fn quarter(&self) -> char {
        self.four_eighth
    }

    #[inline]
    #[must_use]
    pub const fn half(&self) -> char {
        self.eight_eighth
    }

    #[inline]
    #[must_use]
    pub const fn three_quarter(&self) -> char {
        self.three_eighth
    }

    #[inline]
    #[must_use]
    pub const fn full(&self) -> char {
        self.eight_eighth
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Corner {
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Diagonal {
    pub left: char,
    pub right: char,
}
