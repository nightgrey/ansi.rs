use crate::{Color, ColorSpace};

const impl Color {
    /// Convert to the closest 256-color palette index. Base colors map to
    /// `0..=15`; RGB colors are matched against the color cube and the grey
    /// ramp.
    fn to_index(self) -> Self {
        match self {
            Color::None => self,
            Color::Black => Color::Index(0),
            Color::Red => Color::Index(1),
            Color::Green => Color::Index(2),
            Color::Yellow => Color::Index(3),
            Color::Blue => Color::Index(4),
            Color::Magenta => Color::Index(5),
            Color::Cyan => Color::Index(6),
            Color::White => Color::Index(7),
            Color::BrightBlack => Color::Index(8),
            Color::BrightRed => Color::Index(9),
            Color::BrightGreen => Color::Index(10),
            Color::BrightYellow => Color::Index(11),
            Color::BrightBlue => Color::Index(12),
            Color::BrightMagenta => Color::Index(13),
            Color::BrightCyan => Color::Index(14),
            Color::BrightWhite => Color::Index(15),
            Color::Index(_) => self,
            Color::Rgb(r, g, b) => Color::Index(rgb_to_index((r, g, b))),
        }
    }

    /// Convert to the closest one of the sixteen base ANSI colors.
    fn to_basic(self) -> Self {
        match self {
            Color::None => Color::None,
            Color::Index(i) => Color::from(index_to_basic(i)),
            Color::Rgb(r, g, b) => Color::from(rgb_to_basic((r, g, b))),
            _ => self,
        }
    }

    /// Convert to an explicit RGB triple using the reference palette.
    fn to_rgb(self) -> Self {
        match self {
            Color::None => Color::None,
            Color::Black => Color::Rgb(0, 0, 0),
            Color::Red => Color::Rgb(128, 0, 0),
            Color::Green => Color::Rgb(0, 128, 0),
            Color::Yellow => Color::Rgb(128, 128, 0),
            Color::Blue => Color::Rgb(0, 0, 128),
            Color::Magenta => Color::Rgb(128, 0, 128),
            Color::Cyan => Color::Rgb(0, 128, 128),
            Color::White => Color::Rgb(192, 192, 192),
            Color::BrightBlack => Color::Rgb(0, 0, 0),
            Color::BrightRed => Color::Rgb(255, 0, 0),
            Color::BrightGreen => Color::Rgb(0, 255, 0),
            Color::BrightYellow => Color::Rgb(255, 255, 0),
            Color::BrightBlue => Color::Rgb(0, 0, 255),
            Color::BrightMagenta => Color::Rgb(255, 0, 255),
            Color::BrightCyan => Color::Rgb(0, 255, 255),
            Color::BrightWhite => Color::Rgb(255, 255, 255),
            Color::Index(i) => Color::from(index_to_rgb(i)),
            Color::Rgb(_, _, _) => self,
        }
    }

    /// Convert to the given color space; [`ColorSpace::None`] yields
    /// [`Color::None`].
    fn convert(self, space: ColorSpace) -> Self {
        match space {
            ColorSpace::None => Color::None,
            ColorSpace::Base => self.to_basic(),
            ColorSpace::Extended => self.to_index(),
            ColorSpace::Rgb => self.to_rgb(),
        }
    }
}

/// Converts an RGB value to an ANSI 256-color index.
///
/// > The implementation of this function is from [ansi_colours](https://github.com/mina86/ansi_colours/blob/3714236bbcf61f1972b9e9f466c4f64f8cfb36c8/src/ansi256.rs). See the source code for the full copyright notice.
const fn rgb_to_index(rgb: (u8, u8, u8)) -> u8 {
    const fn distance(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
        let r_sum = (a.0 as i32) + (b.0 as i32);
        let r = (a.0 as i32) - (b.0 as i32);
        let g = (a.1 as i32) - (b.1 as i32);
        let b = (a.2 as i32) - (b.2 as i32);

        ((1024 + r_sum) * r * r + 2048 * g * g + (1534 - r_sum) * b * b) as u32
    }

    const fn luminance(r: u8, g: u8, b: u8) -> u8 {
        let v = 3567664u32 * (r as u32) + 11998547u32 * (g as u32) + 1211005u32 * (b as u32);
        ((v + (1u32 << 23)) >> 24) as u8
    }

    const fn cube(r: u8, g: u8, b: u8) -> (u8, (u8, u8, u8)) {
        const fn cube_thresholds(v: u8, a: u8, b: u8, c: u8, d: u8, e: u8) -> (u8, u8) {
            if v < a {
                (0, 0)
            } else if v < b {
                (1, 95)
            } else if v < c {
                (2, 135)
            } else if v < d {
                (3, 175)
            } else if v < e {
                (4, 215)
            } else {
                (5, 255)
            }
        }

        const fn cube_index_red(v: u8) -> (u8, u8) {
            let (i, v) = cube_thresholds(v, 38, 115, 155, 196, 235);
            (i * 36 + 16, v)
        }

        const fn cube_index_green(v: u8) -> (u8, u8) {
            let (i, v) = cube_thresholds(v, 36, 116, 154, 195, 235);
            (i * 6, v)
        }

        const fn cube_index_blue(v: u8) -> (u8, u8) {
            cube_thresholds(v, 35, 115, 155, 195, 235)
        }

        let r = cube_index_red(r);
        let g = cube_index_green(g);
        let b = cube_index_blue(b);
        (r.0 + g.0 + b.0, (r.1, g.1, b.1))
    }

    let r = rgb.0;
    let g = rgb.1;
    let b = rgb.2;

    let (cube_index, cube_color) = cube(r, g, b);

    let grey_index = INDEX_TO_GREY[luminance(r, g, b) as usize];
    let grey_color = INDEX_TO_RGB[grey_index as usize];

    if distance((r, g, b), cube_color) <= distance((r, g, b), grey_color) {
        cube_index
    } else {
        grey_index
    }
}

/// Converts an (8-bit) ANSI color index to an RGB color.
const fn index_to_rgb(index: u8) -> (u8, u8, u8) {
    INDEX_TO_RGB[index as usize]
}

/// Converts an RGB color to a basic (4-bit) ANSI color index.
const fn rgb_to_basic(rgb: (u8, u8, u8)) -> u8 {
    let index = rgb_to_index(rgb);
    INDEX_TO_BASIC[index as usize]
}

/// Converts an (8-bit) ANSI color index to a basic (4-bit) ANSI color index.
const fn index_to_basic(index: u8) -> u8 {
    INDEX_TO_BASIC[index as usize]
}

/// A lookup table for converting from ANSI 256-color indices to RGB values.
static INDEX_TO_RGB: [(u8, u8, u8); 256] = {
    let mut colors: [(u8, u8, u8); 256] = [(0, 0, 0); 256];

    let mut basic = 0;
    while basic < 16 {
        let level = if basic > 8 {
            255
        } else if basic == 7 {
            229
        } else {
            205
        };

        let r = if basic == 8 {
            127
        } else if (basic & 1) != 0 {
            level
        } else if basic == 12 {
            92
        } else {
            0
        };

        let g = if basic == 8 {
            127
        } else if (basic & 2) != 0 {
            level
        } else if basic == 12 {
            92
        } else {
            0
        };

        let b = if basic == 8 {
            127
        } else if basic == 4 {
            238
        } else if (basic & 4) != 0 {
            level
        } else {
            0
        };

        colors[basic].0 = r;
        colors[basic].1 = g;
        colors[basic].2 = b;
        basic += 1;
    }

    let mut red = 0;
    while red < 6 {
        let mut green = 0;
        while green < 6 {
            let mut blue = 0;
            while blue < 6 {
                let index = 16 + (red * 36) + (green * 6) + blue;

                colors[index].0 = (if red != 0 { red * 40 + 55 } else { 0 }) as u8;
                colors[index].1 = (if green != 0 { green * 40 + 55 } else { 0 }) as u8;
                colors[index].2 = (if blue != 0 { blue * 40 + 55 } else { 0 }) as u8;
                blue += 1;
            }
            green += 1;
        }
        red += 1;
    }

    let mut gray = 0;
    while gray < 24 {
        let level = (gray * 10 + 8) as u8;
        let index = 232 + gray;

        colors[index].0 = level;
        colors[index].1 = level;
        colors[index].2 = level;
        gray += 1;
    }

    colors
};

// A lookup table for converting from ANSI 256-color indices to grayscale values.
static INDEX_TO_GREY: [u8; 256] = [
    16, 16, 16, 16, 16, 232, 232, 232, 232, 232, 232, 232, 232, 232, 233, 233, 233, 233, 233, 233,
    233, 233, 233, 233, 234, 234, 234, 234, 234, 234, 234, 234, 234, 234, 235, 235, 235, 235, 235,
    235, 235, 235, 235, 235, 236, 236, 236, 236, 236, 236, 236, 236, 236, 236, 237, 237, 237, 237,
    237, 237, 237, 237, 237, 237, 238, 238, 238, 238, 238, 238, 238, 238, 238, 238, 239, 239, 239,
    239, 239, 239, 239, 239, 239, 239, 240, 240, 240, 240, 240, 240, 240, 240, 59, 59, 59, 59, 59,
    241, 241, 241, 241, 241, 241, 241, 242, 242, 242, 242, 242, 242, 242, 242, 242, 242, 243, 243,
    243, 243, 243, 243, 243, 243, 243, 244, 244, 244, 244, 244, 244, 244, 244, 244, 102, 102, 102,
    102, 102, 245, 245, 245, 245, 245, 245, 246, 246, 246, 246, 246, 246, 246, 246, 246, 246, 247,
    247, 247, 247, 247, 247, 247, 247, 247, 247, 248, 248, 248, 248, 248, 248, 248, 248, 248, 145,
    145, 145, 145, 145, 249, 249, 249, 249, 249, 249, 250, 250, 250, 250, 250, 250, 250, 250, 250,
    250, 251, 251, 251, 251, 251, 251, 251, 251, 251, 251, 252, 252, 252, 252, 252, 252, 252, 252,
    252, 188, 188, 188, 188, 188, 253, 253, 253, 253, 253, 253, 254, 254, 254, 254, 254, 254, 254,
    254, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 231, 231,
    231, 231, 231, 231, 231, 231, 231,
];

/// A lookup table for converting from ANSI 256-color indices to the 16-color
/// palette.
static INDEX_TO_BASIC: [u8; 256] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 4, 4, 4, 12, 12, 2, 6, 4, 4, 12, 12,
    2, 2, 6, 4, 12, 12, 2, 2, 2, 6, 12, 12, 10, 10, 10, 10, 14, 12, 10, 10, 10, 10, 10, 14, 1, 5,
    4, 4, 12, 12, 3, 8, 4, 4, 12, 12, 2, 2, 6, 4, 12, 12, 2, 2, 2, 6, 12, 12, 10, 10, 10, 10, 14,
    12, 10, 10, 10, 10, 10, 14, 1, 1, 5, 4, 12, 12, 1, 1, 5, 4, 12, 12, 3, 3, 8, 4, 12, 12, 2, 2,
    2, 6, 12, 12, 10, 10, 10, 10, 14, 12, 10, 10, 10, 10, 10, 14, 1, 1, 1, 5, 12, 12, 1, 1, 1, 5,
    12, 12, 1, 1, 1, 5, 12, 12, 3, 3, 3, 7, 12, 12, 10, 10, 10, 10, 14, 12, 10, 10, 10, 10, 10, 14,
    9, 9, 9, 9, 13, 12, 9, 9, 9, 9, 13, 12, 9, 9, 9, 9, 13, 12, 9, 9, 9, 9, 13, 12, 11, 11, 11, 11,
    7, 12, 10, 10, 10, 10, 10, 14, 9, 9, 9, 9, 9, 13, 9, 9, 9, 9, 9, 13, 9, 9, 9, 9, 9, 13, 9, 9,
    9, 9, 9, 13, 11, 11, 11, 11, 11, 15, 0, 0, 0, 0, 0, 0, 8, 8, 8, 8, 8, 8, 7, 7, 7, 7, 7, 7, 15,
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_to_index_prefers_grey_ramp_when_closer() {
        // (128,128,128) is exactly the grey-ramp entry at index 244
        // (level 128), so the grey color is distance 0 and must win over the
        // nearest cube color. Before the fix, both branches returned the cube
        // index, so this returned a cube index (16..=231).
        assert_eq!(rgb_to_index((128, 128, 128)), 244);
    }

    #[test]
    fn base_colors_index_stably() {
        for (color, index) in [
            (Color::Black, 0u8),
            (Color::Red, 1),
            (Color::White, 7),
            (Color::BrightWhite, 15),
        ] {
            assert_eq!(color.to_index(), Color::Index(index));
        }
        // A base color is its own best basic match.
        assert_eq!(Color::Red.to_basic(), Color::Red);
    }

    #[test]
    fn to_rgb_round_trips_base_colors() {
        // The base colors map onto the reference palette's RGB values.
        assert_eq!(Color::Black.to_rgb(), Color::Rgb(0, 0, 0));
        assert_eq!(Color::White.to_rgb(), Color::Rgb(192, 192, 192));
        // RGB is its own best RGB match.
        assert_eq!(Color::Rgb(10, 20, 30).to_rgb(), Color::Rgb(10, 20, 30));
        assert_eq!(Color::None.to_rgb(), Color::None);
    }

    #[test]
    fn convert_dispatches_by_space() {
        assert_eq!(Color::Red.convert(ColorSpace::None), Color::None);
        assert_eq!(Color::Red.convert(ColorSpace::Base), Color::Red);
        // Pure black is the cube's first entry (index 16) in the extended
        // palette, not base index 0.
        assert_eq!(
            Color::Rgb(0, 0, 0).convert(ColorSpace::Extended),
            Color::Index(16)
        );
    }
}
