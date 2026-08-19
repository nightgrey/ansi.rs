use geometry::Size;
use std::fmt;
use utils::bitflags;

#[derive(Copy, Debug, Clone, PartialEq, Eq)]
pub enum Resize {
    /// A resize event in pixels.
    Pixel { width: u16, height: u16 },
    /// A resize event in terminal cells.
    Cell { width: u16, height: u16 },
    /// A resize event in terminal cells with a fixed cell size.
    CellSize { width: u16, height: u16 },
}

impl Resize {
    pub fn width(&self) -> u16 {
        match self {
            Resize::Pixel { width, .. }
            | Resize::Cell { width, .. }
            | Resize::CellSize { width, .. } => *width,
        }
    }

    pub fn height(&self) -> u16 {
        match self {
            Resize::Pixel { height, .. }
            | Resize::Cell { height, .. }
            | Resize::CellSize { height, .. } => *height,
        }
    }

    pub fn size(&self) -> Size {
        match self {
            Resize::Pixel { width, height }
            | Resize::Cell { width, height }
            | Resize::CellSize { width, height } => Size::new(*width, *height),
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

#[derive(Copy, Debug, Clone, PartialEq, Eq, Default)]
/// A color scheme change event.
pub enum ColorScheme {
    #[default]
    Dark,
    Light,
}

bitflags!(
    pub struct Meta: u16 {
        const Shift = 0;
        const Ctrl = 1;
        const Alt = 2;
        const Super = 3;
        const Hyper = 4;
        const Meta = 5;
        const CapsLock = 6;
        const NumLock = 7;
        const ScrollLock = 8;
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
