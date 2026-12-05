use derive_more::Deref;

/// A circle glyph; derefs to its [`char`].
#[derive(Debug, Clone, Copy, Eq, PartialEq, Deref)]
pub struct Circle(char);

impl Circle {
    /// Filled circle (`●`).
    pub const FILLED: Circle = Circle('●');
    /// Outlined circle (`○`).
    pub const OUTLINED: Circle = Circle('○');
    /// Dotted (circle dot) glyph (`◌`).
    pub const DOTTED: Circle = Circle('◌');
    /// Double circle (`◎`).
    pub const DOUBLE: Circle = Circle('◎');
}

/// A diamond glyph; derefs to its [`char`].
#[derive(Debug, Clone, Copy, Eq, PartialEq, Deref)]
pub struct Diamond(char);

impl Diamond {
    /// Filled diamond (`◆`).
    pub const FILLED: Diamond = Diamond('◆');
    /// Outlined diamond (`◇`).
    pub const OUTLINED: Diamond = Diamond('◇');
    /// Small diamond (`⋄`).
    pub const SMALL: Diamond = Diamond('⋄');
}

/// The filled and outlined square glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
    /// Filled square (`■` by default).
    pub filled: char,
    /// Outlined square (`□` by default).
    pub outline: char,
}

impl Square {
    /// Regular squares: `■` / `□`.
    pub const DEFAULT: Self = Self {
        filled: '■',
        outline: '□',
    };
    /// Small squares: `▪` / `▫`.
    pub const SMALL: Self = Self {
        filled: '▪',
        outline: '▫',
    };
}

/// The filled and outlined triangle glyphs, one per orientation.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct Triangle {
    /// Up-pointing triangle.
    pub top: char,
    /// Left-pointing triangle.
    pub left: char,
    /// Right-pointing triangle.
    pub right: char,
    /// Down-pointing triangle.
    pub bottom: char,
}

impl Triangle {
    /// Filled triangles: `▲` `◀` `▶` `▼`.
    pub const FILLED: Self = Self {
        top: '▲',
        left: '◀',
        right: '▶',
        bottom: '▼',
    };
    /// Outlined triangles: `△` `◁` `▷` `▽`.
    pub const OUTLINED: Self = Self {
        top: '△',
        left: '◁',
        right: '▷',
        bottom: '▽',
    };
}
