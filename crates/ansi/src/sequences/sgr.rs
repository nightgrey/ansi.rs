use crate::{Attribute, Color, CostModel, Escape, Style};
use maybe::Maybe;
use std::io;
use std::io::Write;

/// [SGR] - Select Graphic Rendition
///
/// Selects one or more character attributes at the same time.
///
/// ## Format
///
/// **CSI** *Ps* [ **;** *Ps* ... ] **m**
///
/// ## Parameters
/// - `Ps` can be anything that implements [`Styleable`], for example [`Style`] or [`Attributes`].
///
/// This control function selects visual character attributes.
///
/// After you select an attribute, the terminal applies that attribute to all new
/// characters received. If you move characters by scrolling, then the attributes
/// move with the characters.
///
/// [`SGR`]: https://vt100.net/docs/vt510-rm/SGR.html
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SelectGraphicRendition {
    Reset,
    Set(Style),
    Unset(Style),
    Diff(Style, Style),
}

impl SelectGraphicRendition {
    pub fn apply(&self, style: &mut Style) {
        match self {
            Self::Reset => *style = Style::None,
            Self::Set(sgr) => {
                style.attributes |= sgr.attributes;
                style.foreground = sgr.foreground;
                style.background = sgr.background;
            }
            Self::Unset(sgr) => {
                style.attributes &= !sgr.attributes;
                style.foreground = style.foreground.union(sgr.foreground);
                style.background = style.background.union(sgr.background);
            }
            Self::Diff(from, to) => {
                // Mirror of the escape: unset what only `from` has, set what
                // only `to` has, with SGR 22 clearing both intensity bits.
                let unset = from.attributes.difference(to.attributes);
                if unset.intersects(Attribute::Intensity) {
                    style.attributes &= !Attribute::Intensity;
                    style.attributes |= to.attributes.intersection(Attribute::Intensity);
                }
                style.attributes &= !unset.difference(Attribute::Intensity);
                style.attributes |= to.attributes.difference(from.attributes);
                if from.foreground != to.foreground {
                    style.foreground = to.foreground;
                }
                if from.background != to.background {
                    style.background = to.background;
                }
            }
        }
    }
}

impl Escape for SelectGraphicRendition {
    fn escape(&self, w: &mut dyn io::Write) -> io::Result<()> {
        match self {
            Self::Reset => w.write_all(b"\x1B[0m"),
            Self::Set(style) => {
                if style.is_none() {
                    return Ok(());
                }

                let mut params = Buffer::new();
                params.extend(b"\x1B[");

                if style.background.is_some() {
                    params.push_background(style.background);
                }

                if style.foreground.is_some() {
                    params.push_foreground(style.foreground);
                }

                // Attributes (bold, underline, etc.)
                for attr in style.attributes.iter_sgr() {
                    params.push_param(attr.as_bytes());
                }

                params.push(b'm');
                params.write_to(w)
            }
            Self::Unset(style) => {
                if style.is_none() {
                    return Ok(());
                }

                let mut p = Buffer::new();
                p.extend(b"\x1B[");

                if style.background.is_some() {
                    p.push_param(b"49");
                }

                if style.foreground.is_some() {
                    p.push_param(b"39");
                }

                // Attributes (bold, underline, etc.)
                for attr in style.attributes.iter_reset() {
                    p.push_param(attr.as_bytes());
                }

                p.push(b'm');
                p.write_to(w)
            }
            Self::Diff(from, to) => {
                if from == to {
                    return Ok(());
                }

                let mut p = Buffer::new();
                p.extend(b"\x1B[");

                let unset = from.attributes.difference(to.attributes);
                let mut set = to.attributes.difference(from.attributes);

                if unset.intersects(Attribute::Intensity) {
                    // SGR 22 clears both intensity bits.
                    p.push_param(b"22");
                    // survivors + additions of the pair, re-set after the clear
                    set |= to.attributes.intersection(Attribute::Intensity);
                }

                for attr in unset.difference(Attribute::Intensity).iter_reset() {
                    p.push_param(attr.as_bytes());
                }

                for attr in set.iter_sgr() {
                    p.push_param(attr.as_bytes());
                }

                if from.foreground != to.foreground {
                    p.push_foreground(to.foreground);
                }

                if from.background != to.background {
                    p.push_background(to.background);
                }

                p.push(b'm');
                p.write_to(w)
            }
        }
    }
}

impl CostModel for SelectGraphicRendition {
    fn cost(self) -> usize {
        match self {
            Self::Reset => 4, // \x1B[0m
            Self::Set(style) => {
                if style.is_none() {
                    return 4; // \x1B[0m
                }

                let mut cost = 3; // \x1B[ + m

                if style.foreground.is_some() {
                    cost += ColorAttribute::Foreground(style.foreground).cost();
                }

                if style.background.is_some() {
                    cost += ColorAttribute::Background(style.background).cost();
                }

                for attr in style.attributes.iter_sgr() {
                    cost += attr.len();
                }

                cost
            }
            Self::Unset(style) => {
                if !style.is_none() {
                    return 0;
                }

                let mut cost = 3; // \x1B[ + m

                for attr in style.attributes.iter_reset() {
                    cost += attr.len();
                }

                if style.foreground.is_some() {
                    cost += ColorAttribute::Foreground(Color::None).cost();
                }

                if style.background.is_some() {
                    cost += ColorAttribute::Background(Color::None).cost();
                }

                cost
            }
            Self::Diff(from, to) => {
                if from == to {
                    return 0;
                }

                let mut cost = 3; // \x1B[ + m

                let unset = from.attributes.difference(to.attributes);
                let mut set = to.attributes.difference(from.attributes);

                if unset.intersects(Attribute::Intensity) {
                    cost += 2;
                    // survivors + additions of the pair, re-set after the clear
                    set |= to.attributes.intersection(Attribute::Intensity);
                }

                for attr in unset.difference(Attribute::Intensity).iter_reset() {
                    cost += attr.len();
                }

                for attr in set.iter_sgr() {
                    cost += attr.len();
                }

                if from.foreground != to.foreground {
                    if to.foreground.is_some() {
                        cost += ColorAttribute::Foreground(to.foreground).cost();
                    } else {
                        cost += ColorAttribute::Foreground(Color::None).cost();
                    };
                }

                if from.background != to.background {
                    if to.background.is_some() {
                        cost += ColorAttribute::Background(to.background).cost();
                    } else {
                        cost += ColorAttribute::Background(Color::None).cost();
                    }
                }

                cost
            }
        }
    }
}

/// [SGR] - Color attribute
///
/// Selects a foreground, background, or underline color.
///
/// ## Format
///
/// **Introducer** ; *C*
///
/// ## Parameters
///
/// - *C* is a [`Color`]. If *C* is [`Color::None`], the attribute is reset.
///
/// [`SGR`]: https://vt100.net/docs/vt510-rm/SGR.html
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ColorAttribute {
    Background(Color),
    Foreground(Color),
    Underline(Color),
}

impl Escape for ColorAttribute {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        let mut buffer = Buffer::new();

        match self {
            Self::Background(color) => buffer.push_background(*color),
            Self::Foreground(color) => buffer.push_foreground(*color),
            Self::Underline(color) => buffer.push_underline(*color),
        }

        buffer.write_to(w)
    }
}

impl CostModel for ColorAttribute {
    fn cost(self) -> usize {
        match self {
            // Both background and foreground
            Self::Foreground(color) => match color {
                Color::None => 2,                                                  // "39"
                Color::Black => 2,                                                 // "30"
                Color::Red => 2,                                                   // "31"
                Color::Green => 2,                                                 // "32"
                Color::Yellow => 2,                                                // "33"
                Color::Blue => 2,                                                  // "34"
                Color::Magenta => 2,                                               // "35"
                Color::Cyan => 2,                                                  // "36"
                Color::White => 2,                                                 // "37"
                Color::BrightRed => 2,                                             // "90"
                Color::BrightGreen => 2,                                           // "91"
                Color::BrightYellow => 2,                                          // "93"
                Color::BrightBlue => 2,                                            // "94"
                Color::BrightMagenta => 2,                                         // "95"
                Color::BrightCyan => 2,                                            // "96"
                Color::BrightWhite => 2,                                           // "97"
                Color::BrightBlack => 2,                                           // "98"
                Color::Index(i) => 5 + i.cost(),                                   // 38;5;<index>
                Color::Rgb(r, g, b) => 5 + r.cost() + 1 + g.cost() + 1 + b.cost(), // 38;2;<r>;<g>;<b>
            },
            Self::Background(color) => match color {
                Color::None => 2,                                                  // "49"
                Color::Black => 2,                                                 // "40"
                Color::Red => 2,                                                   // "41"
                Color::Green => 2,                                                 // "42"
                Color::Yellow => 2,                                                // "43"
                Color::Blue => 2,                                                  // "44"
                Color::Magenta => 2,                                               // "45"
                Color::Cyan => 2,                                                  // "46"
                Color::White => 2,                                                 // "47"
                Color::BrightBlack => 3,                                           // "100"
                Color::BrightRed => 3,                                             // "101"
                Color::BrightGreen => 3,                                           // "103"
                Color::BrightYellow => 3,                                          // "103"
                Color::BrightBlue => 3,                                            // "104"
                Color::BrightMagenta => 3,                                         // "105"
                Color::BrightCyan => 3,                                            // "106"
                Color::BrightWhite => 3,                                           // "107"
                Color::Index(i) => 5 + i.cost(),                                   // 48;5;<index>
                Color::Rgb(r, g, b) => 5 + r.cost() + 1 + g.cost() + 1 + b.cost(), // 48;2;<r>;<g>;<b>
            },
            Self::Underline(color) => match color {
                Color::None => 2,                                                  // "59"
                Color::Index(i) => 5 + i.cost(),                                   // 58;5;<index>
                Color::Rgb(r, g, b) => 5 + r.cost() + 1 + g.cost() + 1 + b.cost(), // 58;2;<r>;<g>;<b>
                _ => 5 + color.as_index().unwrap().cost(),                         // 58;5;<index>
            },
        }
    }
}
/// Worst case is a `Diff` that resets every attribute while switching
/// both colors to RGB: 2 (CSI) + 15 attribute params of ≤ 3 bytes incl.
/// separator + 2 × 17 color bytes + 1 (`m`) < 96 bytes.
const MAX_CAPACITY: usize = 128;

/// Accumulates one full escape sequence on the stack so it reaches the
/// writer in a single `write_all`.
///
/// `Escape` writes through `&mut dyn io::Write`, so every call is virtual
/// and can't be inlined — emitting a sequence as a dozen 2-byte fragments
/// costs far more than encoding it. Batching into a stack buffer also lets
/// numbers be formatted manually instead of through `core::fmt`.
struct Buffer<const N: usize = MAX_CAPACITY> {
    buf: [u8; N],
    len: usize,
    /// No parameter written yet — the next `sep()` is a no-op.
    fresh: bool,
}

const impl Buffer {
    #[inline]
    fn new() -> Self {
        Self {
            buf: [0; MAX_CAPACITY],
            len: 0,
            fresh: true,
        }
    }
}

impl<const N: usize> Buffer<N> {
    #[inline]
    fn with_capacity() -> Buffer<N> {
        Buffer {
            buf: [0; N],
            len: 0,
            fresh: true,
        }
    }

    #[inline]
    fn push(&mut self, byte: u8) {
        self.buf[self.len] = byte;
        self.len += 1;
    }

    #[inline]
    fn extend(&mut self, bytes: &[u8]) {
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
    }

    #[inline]
    fn push_separator(&mut self) {
        self.push(b';');
    }

    #[inline]
    fn separate(&mut self) {
        if !self.fresh {
            self.push(b';');
        } else {
            self.fresh = false;
        };
    }

    #[inline]
    fn push_param(&mut self, bytes: &[u8]) {
        self.separate();
        self.extend(bytes);
    }

    /// Decimal digits of `value`, bypassing `core::fmt`.
    #[inline]
    fn push_digits(&mut self, value: u8) {
        match value {
            0..10 => self.push(b'0' + value),
            10..100 => {
                self.push(b'0' + value / 10);
                self.push(b'0' + value % 10);
            }
            _ => {
                self.push(b'0' + value / 100);
                self.push(b'0' + value / 10 % 10);
                self.push(b'0' + value % 10);
            }
        }
    }

    /// A color parameter: `introducer` is `38`/`48`/`58`, named colors map
    /// to `base`/`bright_base` plus their palette index.
    #[inline]
    fn push_color_inner(
        &mut self,
        color: Color,
        introducer: [u8; 2],
        reset: [u8; 2],
        base: u8,
        bright_base: u8,
    ) {
        match color {
            Color::None => {
                self.separate();
                self.extend(&reset);
            }
            Color::Black => {
                self.separate();
                self.push_digits(base);
            }
            Color::Red => {
                self.separate();
                self.push_digits(base + 1);
            }
            Color::Green => {
                self.separate();
                self.push_digits(base + 2);
            }
            Color::Yellow => {
                self.separate();
                self.push_digits(base + 3);
            }
            Color::Blue => {
                self.separate();
                self.push_digits(base + 4);
            }
            Color::Magenta => {
                self.separate();
                self.push_digits(base + 5);
            }
            Color::Cyan => {
                self.separate();
                self.push_digits(base + 6);
            }
            Color::White => {
                self.separate();
                self.push_digits(base + 7);
            }
            Color::BrightBlack => {
                self.separate();
                self.push_digits(bright_base + 8 - 8);
            }
            Color::BrightRed => {
                self.separate();
                self.push_digits(bright_base + 9 - 8);
            }
            Color::BrightGreen => {
                self.separate();
                self.push_digits(bright_base + 10 - 8);
            }
            Color::BrightYellow => {
                self.separate();
                self.push_digits(bright_base + 11 - 8);
            }
            Color::BrightBlue => {
                self.separate();
                self.push_digits(bright_base + 12 - 8);
            }
            Color::BrightMagenta => {
                self.separate();
                self.push_digits(bright_base + 13 - 8);
            }
            Color::BrightCyan => {
                self.separate();
                self.push_digits(bright_base + 14 - 8);
            }
            Color::BrightWhite => {
                self.separate();
                self.push_digits(bright_base + 15 - 8);
            }
            Color::Index(i) => {
                self.separate();
                self.extend(&introducer);
                self.extend(b";5;");
                self.push_digits(i);
            }
            Color::Rgb(r, g, b) => {
                self.separate();
                self.extend(&introducer);
                self.extend(b";2;");
                self.push_digits(r);
                self.push_separator();
                self.push_digits(g);
                self.push_separator();
                self.push_digits(b);
            }
        }
    }

    #[inline]
    fn push_foreground(&mut self, color: Color) {
        self.push_color_inner(color, *b"38", *b"39", 30, 90);
    }

    #[inline]
    fn push_background(&mut self, color: Color) {
        self.push_color_inner(color, *b"48", *b"49", 40, 100);
    }

    #[inline]
    fn push_underline(&mut self, color: Color) {
        match color {
            Color::None | Color::Index(_) | Color::Rgb(_, _, _) => {
                self.push_color_inner(color, *b"58", *b"59", 0, 0)
            }
            _ => self.push_color_inner(
                Color::Index(color.as_index().unwrap()),
                *b"58",
                *b"59",
                0,
                0,
            ),
        }
    }

    #[inline]
    fn write_to(&self, w: &mut dyn io::Write) -> io::Result<()> {
        w.write_all(&self.buf[..self.len])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fmt;

    macro_rules! assert_escape(
        ($sequence:expr, $expected:expr) => {
            let mut actual = String::new();
            actual.write_escape($sequence).unwrap();
            let expected = &$expected;

            assert_eq!(
                &actual,
                expected,
                "failed to escape {}. actual: {actual:?} expected: {expected:?}",
                stringify!($sequence)
            );
        }
    );

    mod reference {
        use super::*;

        pub fn fg(color: Color) -> String {
            const FG: [&str; 16] = [
                "30", "31", "32", "33", "34", "35", "36", "37", "90", "91", "92", "93", "94", "95",
                "96", "97",
            ];
            match color {
                Color::None => format!("39"),
                Color::Index(i) => format!("38;5;{i}"),
                Color::Rgb(r, g, b) => format!("38;2;{r};{g};{b}"),
                named => FG[named.as_index().unwrap() as usize].to_string(),
            }
        }

        pub fn bg(color: Color) -> String {
            const BG: [&str; 16] = [
                "40", "41", "42", "43", "44", "45", "46", "47", "100", "101", "102", "103", "104",
                "105", "106", "107",
            ];
            match color {
                Color::None => "49".to_string(),
                Color::Index(i) => format!("48;5;{i}"),
                Color::Rgb(r, g, b) => format!("48;2;{r};{g};{b}"),
                named => BG[named.as_index().unwrap() as usize].to_string(),
            }
        }

        pub fn underline(color: Color) -> String {
            match color {
                Color::None => "59".to_string(),
                Color::Index(i) => format!("58;5;{i}"),
                Color::Rgb(r, g, b) => format!("58;2;{r};{g};{b}"),
                named => format!("58;5;{}", named.as_index().unwrap() as usize),
            }
        }

        fn csi(params: Vec<String>) -> String {
            format!("\x1B[{}m", params.join(";"))
        }

        pub fn set(style: Style) -> String {
            if style.is_none() {
                return String::new();
            }
            let mut params = Vec::new();
            if style.background.is_some() {
                params.push(bg(style.background));
            }
            if style.foreground.is_some() {
                params.push(fg(style.foreground));
            }
            for attr in style.attributes.iter_sgr() {
                params.push(attr.to_string());
            }
            csi(params)
        }

        pub fn unset(style: Style) -> String {
            if style.is_none() {
                return String::new();
            }
            let mut params = Vec::new();
            if style.background.is_some() {
                params.push("49".to_string());
            }
            if style.foreground.is_some() {
                params.push("39".to_string());
            }
            for attr in style.attributes.iter_reset() {
                params.push(attr.to_string());
            }
            csi(params)
        }

        pub fn diff(from: Style, to: Style) -> String {
            if from == to {
                return String::new();
            }
            let mut params = Vec::new();

            let unset = from.attributes.difference(to.attributes);
            let mut set = to.attributes.difference(from.attributes);

            if unset.intersects(Attribute::Intensity) {
                params.push("22".to_string());
                set |= to.attributes.intersection(Attribute::Intensity);
            }
            for attr in unset.difference(Attribute::Intensity).iter_reset() {
                params.push(attr.to_string());
            }
            for attr in set.iter_sgr() {
                params.push(attr.to_string());
            }

            if from.foreground != to.foreground {
                params.push(if to.foreground.is_some() {
                    fg(to.foreground)
                } else {
                    "39".to_string()
                });
            }
            if from.background != to.background {
                params.push(if to.background.is_some() {
                    bg(to.background)
                } else {
                    "49".to_string()
                });
            }
            csi(params)
        }
    }

    fn colors() -> Vec<Color> {
        const COLORS: [Color; 28] = [
            Color::None,
            Color::Black,
            Color::Red,
            Color::Green,
            Color::Yellow,
            Color::Blue,
            Color::Magenta,
            Color::Cyan,
            Color::White,
            Color::BrightBlack,
            Color::BrightRed,
            Color::BrightGreen,
            Color::BrightYellow,
            Color::BrightBlue,
            Color::BrightMagenta,
            Color::BrightCyan,
            Color::BrightWhite,
            Color::Index(0),
            Color::Index(9),
            Color::Index(10),
            Color::Index(42),
            Color::Index(99),
            Color::Index(100),
            Color::Index(255),
            Color::Rgb(0, 0, 0),
            Color::Rgb(1, 22, 255),
            Color::Rgb(200, 5, 99),
            Color::Rgb(255, 255, 255),
        ];

        COLORS.into()
    }

    fn attribute_sets() -> Vec<Attribute> {
        vec![
            Attribute::None,
            Attribute::Bold,
            Attribute::Faint,
            Attribute::Bold | Attribute::Faint,
            Attribute::Italic | Attribute::Underline,
            Attribute::Strikethrough | Attribute::Overline,
            Attribute::UnderlineCurly | Attribute::Frame | Attribute::Blink,
            Attribute::All,
        ]
    }

    fn styles() -> Vec<Style> {
        let colors = colors();
        let mut styles = Vec::new();
        for &foreground in &colors {
            for &background in &colors {
                for &attributes in &attribute_sets() {
                    styles.push(Style {
                        attributes,
                        foreground,
                        background,
                    });
                }
            }
        }
        styles
    }

    #[test]
    fn foreground_matches_reference() {
        for color in colors() {
            assert_escape!(ColorAttribute::Foreground(color), reference::fg(color));
        }
    }

    #[test]
    fn background_matches_reference() {
        for color in colors() {
            assert_escape!(ColorAttribute::Background(color), reference::bg(color));
        }
    }

    #[test]
    fn underline_matches_reference() {
        for color in colors() {
            dbg!(reference::underline(color));
            assert_escape!(
                ColorAttribute::Underline(color),
                reference::underline(color)
            );
        }
    }

    #[test]
    fn reset_escape() {
        assert_escape!(SelectGraphicRendition::Reset, "\x1B[0m");
    }

    #[test]
    fn set_matches_reference() {
        for style in styles() {
            assert_escape!(SelectGraphicRendition::Set(style), reference::set(style));
        }
    }

    #[test]
    fn unset_matches_reference() {
        for style in styles() {
            assert_escape!(
                SelectGraphicRendition::Unset(style),
                reference::unset(style)
            );
        }
    }

    #[test]
    fn diff_matches_reference() {
        let styles = styles();
        // The full cross product is ~3.5M pairs; a strided subsample plus the
        // None/identity edges keeps runtime sane without losing coverage.
        let sample: Vec<Style> = styles.iter().copied().step_by(17).collect();
        for &from in &sample {
            for &to in &sample {
                assert_escape!(
                    SelectGraphicRendition::Diff(from, to),
                    reference::diff(from, to)
                );
            }
        }
        for &style in &styles {
            assert_escape!(SelectGraphicRendition::Diff(style, style), "");
            assert_escape!(
                SelectGraphicRendition::Diff(Style::None, style),
                reference::diff(Style::None, style)
            );
            assert_escape!(
                SelectGraphicRendition::Diff(style, Style::None),
                reference::diff(style, Style::None)
            );
        }
    }
}
