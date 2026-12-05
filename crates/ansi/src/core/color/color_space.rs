/// The color space.
///
/// Defines the color space of a color.
#[derive(Default, Debug, Clone, Copy, Eq, PartialEq)]
#[repr(u8)]
pub enum ColorSpace {
    /// No color space (unset).
    #[default]
    None,
    /// One of the sixteen base ANSI colors.
    Base,
    /// An index into the 256-color extended palette.
    Extended,
    /// 24-bit true color.
    Rgb,
}

const impl From<usize> for ColorSpace {
    fn from(value: usize) -> Self {
        match value {
            0 => Self::None,
            1 => Self::Base,
            2 => Self::Extended,
            3 => Self::Rgb,
            _ => panic!("Only `ColorSpace` values can be `set`"),
        }
    }
}

const impl From<ColorSpace> for usize {
    fn from(value: ColorSpace) -> Self {
        match value {
            ColorSpace::None => 0,
            ColorSpace::Base => 1,
            ColorSpace::Extended => 2,
            ColorSpace::Rgb => 3,
        }
    }
}
