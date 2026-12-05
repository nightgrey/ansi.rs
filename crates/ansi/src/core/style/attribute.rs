use crate::Escape;
use maybe::Maybe;
use utils::{bitflags, separate_by};

bitflags! {
    /// Character attributes (SGR "rendering mode" flags).
    ///
    /// Each flag maps to one or more SGR parameters; see
    /// [`iter_sgr`](Attribute::iter_sgr) for the emitted codes.
    ///
    /// See <https://en.wikipedia.org/wiki/ANSI_escape_code#SGR_parameters>
    pub struct Attribute: u16 {
        /// Bold / increased intensity. SGR 1.
        const Bold = 0;
        /// Faint / decreased intensity. SGR 2.
        const Faint = 1;
        /// Italic. SGR 3.
        const Italic = 2;
        /// Underline (single). SGR 4.
        const Underline = 3;
        /// Slow blink. SGR 5.
        const Blink = 4;
        /// Rapid blink (non-standard; SGR 6).
        const RapidBlink = 5;
        /// Inverse / reverse video. SGR 7.
        const Inverse = 6;
        /// Concealed (invisible). SGR 8.
        const Invisible = 7;
        /// Strikethrough. SGR 9.
        const Strikethrough = 8;
        /// Double underline. SGR 21.
        const UnderlineDouble = 9;
        /// Enclosing frame. SGR 51.
        const Frame = 10;
        /// Enclosing circle. SGR 52.
        const Encircle = 11;
        /// Overline. SGR 53.
        const Overline = 12;
    }
}

macro_rules! sgr {
    // Emit the `SGR` (set) and `RESET` tables from a list of
    // `Flag => ("set", "reset")` pairs, indexed by flag bit position.
    (
        $(
            $variant:ident => ($set:expr, $reset:expr),
        )+
        $(,)?
    ) => {
        pub const SGR: &'static [&'static str] = &[
            $(
                $set,
            )+
        ];
        pub const RESET: &'static [&'static str] = &[
            $(
                $reset,
            )+
        ];
    };
}

impl Attribute {
    sgr! {
        Bold => ("1", "22"),
        Faint => ("2", "22"),
        Italic => ("3", "23"),
        Underline => ("4", "24"),
        Blink => ("5", "25"),
        RapidBlink => ("6", "25"),
        Inverse => ("7", "27"),
        Invisible => ("8", "28"),
        Strikethrough => ("9", "29"),
        UnderlineDouble => ("21", "24"),
        Frame => ("51", "54"),
        Encircle => ("52", "54"),
        Overline => ("53", "55"),
    }

    /// Both intensity attributes together (bold and faint).
    pub const Intensity: Self = Self::Bold | Self::Faint;

    /// Returns an iterator over the SGR parameters for each attribute.
    ///
    /// See <https://en.wikipedia.org/wiki/ANSI_escape_code#SGR_parameters>
    pub const fn iter_sgr(self) -> impl Iterator<Item = &'static str> {
        self.positions().map(|i| Attribute::SGR[i])
    }

    /// Returns an iterator over the SGR reset parameters for each attribute.
    ///
    /// See <https://en.wikipedia.org/wiki/ANSI_escape_code#SGR_parameters>
    pub const fn iter_reset(self) -> impl Iterator<Item = &'static str> {
        self.positions().map(|i| Attribute::RESET[i])
    }
}

impl Escape for Attribute {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        separate_by!(w.write_all(b";")?);
        for param in self.iter_sgr() {
            separate!(w.write_all(param.as_bytes())?);
        }

        Ok(())
    }
}

const impl Maybe for Attribute {
    #[allow(non_upper_case_globals)]
    const None: Self = Attribute::from_bits_retained(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_attributes() {
        let attrs = Attribute::None;
        assert_eq!(attrs.into_inner(), 0);
        assert!(attrs.is_empty());
        assert!(!attrs.is_some());
        assert_eq!(attrs.iter_sgr().count(), 0);
    }

    #[test]
    fn single_attribute() {
        let bold = Attribute::Bold;
        assert!(bold.contains(Attribute::Bold));
        assert!(!bold.contains(Attribute::Italic));
        assert!(bold.is_some());
    }

    #[test]
    fn combine_attributes() {
        let styled = Attribute::Bold | Attribute::Italic | Attribute::Underline;
        assert!(styled.contains(Attribute::Bold));
        assert!(styled.contains(Attribute::Italic));
        assert!(styled.contains(Attribute::Underline));
        assert!(!styled.contains(Attribute::Strikethrough));
    }

    #[test]
    fn union() {
        let attrs = Attribute::Bold.union(Attribute::Italic);
        assert!(attrs.contains(Attribute::Bold));
        assert!(attrs.contains(Attribute::Italic));
    }

    #[test]
    fn intersection() {
        let a = Attribute::Bold | Attribute::Italic;
        let b = Attribute::Italic | Attribute::Underline;
        let result = a.intersection(b);
        assert!(!result.contains(Attribute::Bold));
        assert!(result.contains(Attribute::Italic));
        assert!(!result.contains(Attribute::Underline));
    }

    #[test]
    fn difference() {
        let a = Attribute::Bold | Attribute::Italic;
        let result = a.difference(Attribute::Italic);
        assert!(result.contains(Attribute::Bold));
        assert!(!result.contains(Attribute::Italic));
    }

    #[test]
    fn symmetric_difference() {
        let a = Attribute::Bold | Attribute::Italic;
        let b = Attribute::Italic | Attribute::Underline;
        let result = a.symmetric_difference(b);
        assert!(result.contains(Attribute::Bold));
        assert!(!result.contains(Attribute::Italic));
        assert!(result.contains(Attribute::Underline));
    }

    #[test]
    fn insert_remove() {
        let mut attrs = Attribute::None;
        attrs.insert(Attribute::Bold);
        assert!(attrs.contains(Attribute::Bold));
        attrs.remove(Attribute::Bold);
        assert!(!attrs.contains(Attribute::Bold));
    }

    #[test]
    fn toggle() {
        let mut attrs = Attribute::Bold;
        attrs.toggle(Attribute::Bold);
        assert!(!attrs.contains(Attribute::Bold));
        attrs.toggle(Attribute::Bold);
        assert!(attrs.contains(Attribute::Bold));
    }
    #[test]
    fn clear() {
        let mut attrs = Attribute::Bold | Attribute::Italic;
        attrs.clear();
        assert!(attrs.is_none());
    }

    mod sgr {
        use super::*;

        #[test]
        fn sgr_single() {
            let bold = Attribute::Bold;
            let sgr: Vec<&'static str> = bold.iter_sgr().collect();
            assert_eq!(sgr, vec!["1"]);
        }

        #[test]
        fn sgr_multiple() {
            let styled = Attribute::Bold | Attribute::Italic | Attribute::Underline;
            let sgr: Vec<&'static str> = styled.iter_sgr().collect();
            assert!(sgr.contains(&"1")); // Bold
            assert!(sgr.contains(&"3")); // Italic
            assert!(sgr.contains(&"4")); // Underline
            assert_eq!(sgr.len(), 3);
        }

        #[test]
        fn sgr_frame_encircle_overline() {
            let attrs = Attribute::Frame | Attribute::Encircle | Attribute::Overline;
            let sgr: Vec<&'static str> = attrs.iter_sgr().collect();
            dbg!(&sgr);
            assert!(sgr.contains(&"51")); // Frame
            assert!(sgr.contains(&"52")); // Encircle
            assert!(sgr.contains(&"53")); // Overline
        }
    }

    #[test]
    fn debug() {
        assert_eq!(format!("{:?}", Attribute::None), "Attribute::None");
        assert_eq!(format!("{:?}", Attribute::Bold), "Attribute(Bold)");
        assert_eq!(
            format!("{:?}", Attribute::Italic | Attribute::Bold),
            "Attribute(Bold | Italic)"
        );
    }

    #[test]
    fn debug_multiple() {
        let attrs = Attribute::Bold | Attribute::Italic;
        dbg!(&attrs.is_empty());
        let debug = format!("{:?}", attrs);
        dbg!(&debug);
        assert!(debug.contains("Bold"));
        assert!(debug.contains("Italic"));
        assert!(debug.contains(" | "));
    }

    #[test]
    fn constants_all() {
        let all = Attribute::All;
        assert!(all.contains(Attribute::Bold));
        assert!(all.contains(Attribute::Italic));
        assert!(all.contains(Attribute::Overline));

        assert!(all.is_all());
    }
}
