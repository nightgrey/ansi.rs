use geometry::Size;
use std::fmt;
use utils::bitflags;

/// A terminal-resize event, in pixels, cells, or cells plus cell size.
#[derive(Copy, Debug, Clone, PartialEq, Eq)]
pub enum Resize {
    /// A resize event in pixels.
    Pixel(u16, u16),
    /// A resize event in terminal cells.
    Cell(u16, u16),
    /// A resize event in terminal cells with a fixed cell size.
    CellSize(u16, u16),
}

impl Resize {
    /// The new width, in the event's units.
    pub fn width(&self) -> u16 {
        match self {
            Resize::Pixel(width, _) | Resize::Cell(width, _) | Resize::CellSize(width, _) => *width,
        }
    }

    /// The new height, in the event's units.
    pub fn height(&self) -> u16 {
        match self {
            Resize::Pixel(_, height) | Resize::Cell(_, height) | Resize::CellSize(_, height) => {
                *height
            }
        }
    }

    /// The new size, in the event's units.
    pub fn size(&self) -> Size {
        match self {
            Resize::Pixel(width, height)
            | Resize::Cell(width, height)
            | Resize::CellSize(width, height) => Size::new(*width, *height),
        }
    }
}
impl PartialEq<Size> for Resize {
    fn eq(&self, other: &Size) -> bool {
        self.size() == *other
    }
}

impl PartialEq<Resize> for Size {
    fn eq(&self, other: &Resize) -> bool {
        other.size() == *self
    }
}

/// The terminal's color scheme.
#[derive(Copy, Debug, Clone, PartialEq, Eq, Default)]
pub enum ColorScheme {
    /// Dark scheme (default).
    #[default]
    Dark,
    /// Light scheme.
    Light,
}

bitflags!(
    /// Modifier and lock flags carried by events.
    pub struct Meta: u16 {
        /// The `Shift` modifier.
        const Shift = 0;
        /// The `Ctrl` modifier.
        const Ctrl = 1;
        /// The `Alt` (Option) modifier.
        const Alt = 2;
        /// The `Super` (Command/Windows) modifier.
        const Super = 3;
        /// The `Hyper` (Mac Hyper key) modifier.
        const Hyper = 4;
        /// The `Meta` (AltGr / Mac Option as Meta) modifier.
        const Meta = 5;
        /// The Caps Lock state.
        const CapsLock = 6;
        /// The Num Lock state.
        const NumLock = 7;
        /// The Scroll Lock state.
        const ScrollLock = 8;
        /// The event originated in the numpad.
        const Keypad = 9;
    }
);

impl fmt::Display for Meta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, flag) in self.names().enumerate() {
            if i > 0 {
                f.write_str("+")?;
            }
            f.write_str(flag)?;
        }
        Ok(())
    }
}
