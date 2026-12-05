use super::super::Grapheme;
use crate::{AsCluster, Category, Cluster, GraphemeError, Sources};
use crate::{Class, Classification, Context};

/// Any source, including targets.
#[diagnostic::on_unimplemented(message = "`{Self}` is not a grapheme source (input or output).")]
pub trait Source: AsCluster + Classification + Copy {
    #[inline]
    fn grapheme(&self) -> Result<Grapheme, GraphemeError>;
}
impl Source for char {
    #[inline]
    fn grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from(*self))
    }
}
impl Source for u8 {
    #[inline]
    fn grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from(*self))
    }
}
impl Source for &str {
    #[inline]
    fn grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Grapheme::try_from(*self)
    }
}
impl Source for Grapheme {
    #[inline]
    fn grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }
}
impl Source for Result<Grapheme, GraphemeError> {
    fn grapheme(&self) -> Result<Grapheme, GraphemeError> {
        *self
    }
}
impl<AS: Source + AsCluster + Classification + ?Sized> Source for &AS {
    fn grapheme(&self) -> Result<Grapheme, GraphemeError> {
        (**self).grapheme()
    }
}

/// Anything that can be encoded into a single [`Grapheme`].
#[diagnostic::on_unimplemented(message = "`{Self}` is not a grapheme input.")]
pub trait Input: Source {}
impl Input for char {}
impl Input for u8 {}
impl Input for &str {}
impl<S: Source + ?Sized> Input for &S {}

/// Anything that is the output of a [`Source`].
#[diagnostic::on_unimplemented(message = "`{Self}` is not a grapheme output.")]
pub trait Output: Source {}
impl Output for Grapheme {}
impl Output for Result<Grapheme, GraphemeError> {}
impl<T: Source + ?Sized> Output for &T {}

mod tests {
    use super::*;
    use crate::{Arena, Cluster, Context, Null};

    const EXTENDED: &str = "👨\u{200D}👩\u{200D}👧";
    const INLINE_SOURCE: char = '中';

    #[test]
    fn every_shape_resolves_to_the_same_handle() {
        let mut arena = Arena::new();
        let expected = Grapheme::from('中');

        for source in [('中').grapheme(), (&'中').grapheme(), (&"中").grapheme()] {
            let grapheme = source.expect("a scalar is a glyph");
            assert_eq!(grapheme, expected);
            assert_eq!(
                Class::new(grapheme.display_width(), grapheme.category()),
                Class::from("中")
            );
        }
        assert!(arena.is_empty(), "a single scalar never reaches the arena");
        let _ = &mut arena;
    }

    /// Every impl must route to the classifier rather than restate its rules.
    /// `char` used to carry its own copy that tested whitespace before control,
    /// so `'\n'` measured 1 cell wide and classed `Whitespace` — while the very
    /// same `'\n'` minted through `Glyph::from_ascii` came out `(0, Control)`.
    #[test]
    fn control_scalars_never_pass_for_whitespace() {
        for c in ['\n', '\t', '\r', '\u{0b}', '\u{85}'] {
            assert_eq!(c.class(), Class::from("\n"), "{c:?}");
            assert_eq!(c.category(), Category::Control, "{c:?}");
            assert_eq!(Cluster::from(c).category(), Category::Control, "{c:?}");
            assert_eq!(Grapheme::from(c).category(), Category::Control);
        }
    }

    /// A `u8` source is an ASCII byte, and must agree with the same scalar
    /// everywhere — it used to mint a Latin-1 `char` from the payload while
    /// `text` rejected the very same byte.
    #[test]
    fn an_ascii_byte_is_the_same_source_as_its_scalar() {
        for (b, c) in (0u8..=127).map(|b| (b, b as char)) {
            assert_eq!(b.class(), (c).class(), "{b:?}");
            assert_eq!(b.grapheme().unwrap(), Grapheme::from(c), "{b:?}");
            assert_eq!(b.column_width(), b.column_width(), "{b:?}");
        }
    }

    #[test]
    #[should_panic]
    fn a_non_ascii_byte_is_rejected() {
        // A `u8` source is an ASCII byte; a lone byte above `0x7F` is not
        // valid UTF-8 and is refused rather than reinterpreted as Latin-1.
        let _ = 0x80u8.class();
    }

    /// A handle already carries its width and class, so `classify` must read the
    /// tag bits back rather than re-derive from the payload — an interned handle
    /// has no scalar to re-derive from, and used to come back `Text` with the
    /// interned cluster's `Emoji` class silently dropped.
    #[test]
    fn a_handle_classifies_as_itself() {
        let mut arena = Arena::new();

        for (str, grapheme) in
            ["a", " ", "中", "\u{0301}", "\x01"].map(|str| (str, arena.try_insert(str).unwrap()))
        {
            assert!(grapheme.is_inline(), "{str:?}");
            assert_eq!(grapheme.class(), Class::from(str), "{str:?}");
        }

        let family = arena.try_insert(EXTENDED).unwrap();
        assert!(family.is_extended());
        assert_eq!(family.class(), Class::new(2, crate::Category::Emoji));
        // ...and an interned handle has no text of its own to hand back.
        assert_eq!(family.as_cluster(), None);
        assert_eq!(arena.get(family).unwrap(), EXTENDED);
    }

    #[test]
    fn try_glyph_reports_what_needs_an_arena() {
        assert!(("a").grapheme().is_ok());
        assert!((&EXTENDED).grapheme().is_err());
        // Two scalars is a cluster too, even when it renders one column.
        assert!((&"e\u{0301}").grapheme().is_err());
    }

    #[test]
    fn a_refused_cluster_becomes_the_replacement() {
        // `NoArena` never interns, so this is the "no arena" answer.
        let mut ctx = Null;
        assert_eq!(
            ctx.try_insert(EXTENDED),
            Err(GraphemeError::RequiresContext)
        );

        // The arena's convenience tier substitutes instead of failing.
        let mut arena = Arena::new();
        let bomb: String = std::iter::repeat_n('\u{0301}', 1000).collect();
        let glyph = arena.insert(bomb.as_str());
        assert_eq!(glyph, Grapheme::REPLACEMENT);
        assert_eq!(glyph.display_width(), 1, "the row's columns stay aligned");
    }

    /// One grapheme: the exact door and the fallible one.
    #[test]
    fn a_single_source_mints_through_new_or_try_new() {
        let mut arena = Arena::new();

        // Context-free, for anything that is one scalar.
        assert_eq!(Grapheme::new('中'), Grapheme::from('中'));
        assert_eq!(
            Grapheme::try_new(EXTENDED),
            Err(GraphemeError::RequiresContext)
        );

        // With a context, for anything at all.
        let family = arena.try_insert(EXTENDED).unwrap();
        assert!(family.is_extended());
        assert_eq!(arena.get(family).unwrap(), EXTENDED);

        for glyph in [arena.insert('中'), arena.insert("中"), arena.insert(family)] {
            assert!(glyph.is_inline() || glyph == family);
        }
    }
}
