use crate::{Attribute, Color, CostModel, Escape, Style, Write};
use maybe::Maybe;
use std::fmt::Debug;
use utils::separate_by;
use std::io;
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
    fn escape(&self, mut w: &mut dyn io::Write) -> io::Result<()> {
        match self {
            Self::Reset => w.write_all(b"\x1B[0m"),
            Self::Set(style) => {
                if style.is_none() {
                    return Ok(());
                }

                w.write_all(b"\x1B[")?;

                separate_by! {
                    w.write_all(b";")?
                };

                if style.background.is_some() {
                    separate! {
                        w.write_escape(Background::Set(style.background))?
                    };
                }

                if style.foreground.is_some() {
                    separate! {
                        w.write_escape(Foreground::Set(style.foreground))?
                    };
                }

                // Attributes (bold, underline, etc.)
                for attr in style.attributes.iter_sgr() {
                    separate! {
                        w.write_all(attr.as_bytes())?
                    };
                }

                w.write_all(b"m")
            }
            Self::Unset(style) => {
                if style.is_none() {
                    return Ok(());
                }
                w.write_all(b"\x1B[")?;

                separate_by! {
                    w.write_all(b";")?
                };

                if style.background.is_some() {
                    separate! {
                        w.write_escape(Background::Reset)?
                    };
                }

                if style.foreground.is_some() {
                    separate! {
                        w.write_escape(Foreground::Reset)?
                    };
                }

                // Attributes (bold, underline, etc.)
                for attr in style.attributes.iter_reset() {
                    separate! {
                        w.write_all(attr.as_bytes())?
                    };
                }

                w.write_all(b"m")
            }
            Self::Diff(from, to) => {
                if from == to {
                    return Ok(());
                }

                w.write_all(b"\x1B[")?;

                separate_by!(w.write_all(b";")?);

                let unset = from.attributes.difference(to.attributes);
                let mut set = to.attributes.difference(from.attributes);

                if unset.intersects(Attribute::Intensity) {
                    separate!(w.write_all(Attribute::Bold.to_reset().as_bytes())?);
                    // survivors + additions of the pair, re-set after the clear
                    set |= to.attributes.intersection(Attribute::Intensity);
                }

                for attr in unset.difference(Attribute::Intensity).iter_reset() {
                    separate!(w.write_all(attr.as_bytes())?);
                }

                for attr in set.iter_sgr() {
                    separate!(w.write_all(attr.as_bytes())?);
                }

                if from.foreground != to.foreground {
                    separate!(if to.foreground.is_some() {
                        w.write_escape(Foreground::Set(to.foreground))?;
                    } else {
                        w.write_escape(Foreground::Reset)?;
                    });
                }
                if from.background != to.background {
                    separate!(if to.background.is_some() {
                        w.write_escape(Background::Set(to.background))?;
                    } else {
                        w.write_escape(Background::Reset)?;
                    });
                }


                w.write_all(b"m")
            }
        }
    }
}

impl CostModel for SelectGraphicRendition {
    fn cost(self) -> usize {
        match self {
            Self::Reset => {
                3 // \x1B[ + m
            },
            Self::Unset(style) => {
                if !style.is_none() {
                    return 0;
                }

                let mut cost = 3; // \x1B[ + m

                for attr in style.attributes.iter_reset() {
                    cost += attr.len();
                }

                if style.foreground.is_some() {
                    cost += Foreground::Reset.cost();
                }

                if style.background.is_some() {
                    cost += Background::Reset.cost();
                }

                cost
            },
            Self::Set(style) => {
                if style.is_none() {
                    return 0;
                }

                let mut cost = 3; // \x1B[ + m

                if style.foreground.is_some() {
                    cost += Foreground::Set(style.foreground).cost();
                }

                if style.background.is_some() {
                    cost += Background::Set(style.background).cost();
                }

                for attr in style.attributes.iter_sgr() {
                    cost += attr.len();
                }

                cost
            },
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
                        cost += Foreground::Set(to.foreground).cost();
                    } else {
                        cost += Foreground::Reset.cost();
                    };
                }

                if from.background != to.background {
                    if to.background.is_some() {
                        cost += Background::Set(to.background).cost();
                    } else {
                        cost += Background::Reset.cost();
                    }
                }

                cost
            },
        }
    }
}

/// [SGR] - Background attribute
///
/// ## Formats
///
/// 1. **b**
/// 2. **r**;**g**;**b**
///
/// [`SGR`]: https://vt100.net/docs/vt510-rm/SGR.html
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Background {
    Reset,
    Set(Color),
}

impl Escape for Background {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use Color::*;

        match self {
            Self::Reset => w.write_all(b"49"),
            Self::Set(color) => match color {
                None => Ok(()),
                Black => w.write_all(b"40"),
                Red => w.write_all(b"41"),
                Green => w.write_all(b"42"),
                Yellow => w.write_all(b"43"),
                Blue => w.write_all(b"44"),
                Magenta => w.write_all(b"45"),
                Cyan => w.write_all(b"46"),
                White => w.write_all(b"47"),
                Gray => w.write_all(b"100"),
                BrightRed => w.write_all(b"101"),
                BrightGreen => w.write_all(b"102"),
                BrightYellow => w.write_all(b"103"),
                BrightBlue => w.write_all(b"104"),
                BrightMagenta => w.write_all(b"105"),
                BrightCyan => w.write_all(b"106"),
                BrightWhite => w.write_all(b"107"),
                Index(index) => {
                    write!(w, "48;5;{}", index)
                }
                Rgb(r, g, b) => {
                    write!(w, "48;2;{};{};{}", r, g, b)
                }
            },
        }
    }
}

impl CostModel for Background {
    fn cost(self) -> usize {
        match self {
            Self::Reset => 2,
            Self::Set(color) => match color {
                Color::None => 0,
                Color::Index(_) => 5,
                Color::Rgb(_, _, _) => 13,
                _ => 2,
            },
        }
    }
}

/// [SGR] - Foreground attribute
///
/// ## Formats
///
/// 1. **b**
/// 2. **r**;**g**;**b**
///
/// [`SGR`]: https://vt100.net/docs/vt510-rm/SGR.html
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Foreground {
    Reset,
    Set(Color),
}

impl Escape for Foreground {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use Color::*;

        match self {
            Self::Reset => w.write_all(b"39"),
            Self::Set(color) => match color {
                None => Ok(()),
                Black => w.write_all(b"30"),
                Red => w.write_all(b"31"),
                Green => w.write_all(b"32"),
                Yellow => w.write_all(b"33"),
                Blue => w.write_all(b"34"),
                Magenta => w.write_all(b"35"),
                Cyan => w.write_all(b"36"),
                White => w.write_all(b"37"),
                Gray => w.write_all(b"90"),
                BrightRed => w.write_all(b"91"),
                BrightGreen => w.write_all(b"92"),
                BrightYellow => w.write_all(b"93"),
                BrightBlue => w.write_all(b"94"),
                BrightMagenta => w.write_all(b"95"),
                BrightCyan => w.write_all(b"96"),
                BrightWhite => w.write_all(b"97"),
                Index(i) => {
                    write!(w, "38;5;{}", i)
                }
                Rgb(r, g, b) => {
                    write!(w, "38;2;{};{};{}", r, g, b)
                }
            },
        }
    }
}


impl CostModel for Foreground {
    fn cost(self) -> usize {
        match self {
            Self::Reset => 2,
            Self::Set(color) => match color {
                Color::None => 0,
                Color::Index(_) => 5,
                Color::Rgb(_, _, _) => 13,
                _ => 2,
            },
        }
    }
}
/// [SGR] - Underline attribute
///
/// ## Formats
///
/// 1. **b**
/// 2. **r**;**g**;**b**
///
/// [`SGR`]: https://vt100.net/docs/vt510-rm/SGR.html
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Underline {
    Reset,
    Set(Color),
}

impl Escape for Underline {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use Color::*;
        match self {
            Self::Reset => w.write_all(b"59"),
            Self::Set(color) => match color {
                None => Ok(()),
                Black => w.write_all(b"58;5;0"),
                Red => w.write_all(b"58;5;1"),
                Green => w.write_all(b"58;5;2"),
                Yellow => w.write_all(b"58;5;3"),
                Blue => w.write_all(b"58;5;4"),
                Magenta => w.write_all(b"58;5;5"),
                Cyan => w.write_all(b"58;5;6"),
                White => w.write_all(b"58;5;7"),
                Gray => w.write_all(b"58;5;8"),
                BrightRed => w.write_all(b"58;5;9"),
                BrightGreen => w.write_all(b"58;5;10"),
                BrightYellow => w.write_all(b"58;5;11"),
                BrightBlue => w.write_all(b"58;5;12"),
                BrightMagenta => w.write_all(b"58;5;13"),
                BrightCyan => w.write_all(b"58;5;14"),
                BrightWhite => w.write_all(b"58;5;15"),

                Index(i) => {
                    write!(w, "58;5;{}", i)
                }
                Rgb(r, g, b) => {
                    write!(w, "58;2;{};{};{}", r, g, b)
                }
            },
        }
    }
}

impl CostModel for Underline {
    fn cost(self) -> usize {
        match self {
            Self::Reset => 2,
            Self::Set(color) => match color {
                Color::None => 0,
                Color::Index(_) => 5,
                Color::Rgb(_, _, _) => 13,
                _ => 2,
            },
        }
    }
}