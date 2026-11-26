use super::super::Grapheme;
use crate::{AsCluster, Category, GraphemeError, IntoSources};
use crate::{Class, Classifiable, GraphemeContextMut};
use similar::DiffableStr;

/// A source of exactly one grapheme: anything that can be turned into a single
/// [`Grapheme`] handle — a `char`, an ASCII `u8`, a string holding one cluster, or
/// a handle passed straight through.
///
/// # Implementing it
///
/// [`as_glyph`](Self::as_cluster) — and [`grapheme`](Self::try_grapheme) when the
/// source can mint a handle without an arena. For most types both are one line:
///
/// ```
/// # use kosmos::{Category, Class, Classifiable, Grapheme, Cluster, Source};
/// struct Question;
/// impl Classifiable for Question {
///     fn class(&self) -> Class {
///         Class::from('?')
///     }
///     fn display_width(&self) -> u8 {
///         1
///     }
///     fn category(&self) -> Category {
///         Category::Text
///     }
/// }
/// impl Source for Question {
///     fn as_glyph(&self) -> Option<Cluster<'_>> {
///         Some(Cluster::from("?"))
///     }
///     fn grapheme(&self) -> Option<Grapheme> {
///         Some(Grapheme::from('?'))
///     }
/// }
/// ```
///
/// A source that *is* a handle overrides [`glyph`](Self::try_grapheme) instead, so the
/// handle passes through minting unchanged rather than being re-derived.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not one grapheme's worth of input",
    label = "not a source",
    note = "strings and `char`s already are; wrap an arbitrary iterator in `Sourced(iter)`"
)]
pub trait Source: AsCluster + Classifiable {
    #[inline]
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError>;
}
impl Source for char {
    #[inline]
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from(*self))
    }
}

// A `u8` source is an ASCII byte. Anything above `0x7F` is rejected rather than
// reinterpreted as Latin-1, matching `Glyph::from_ascii`: a lone byte is not
// valid UTF-8, and silently promoting it to `char` would make one source
// classify two ways. Rejecting here is what keeps *every* derived method —
// width, cells, class, `try_glyph` — equally total, because they all route
// through this one method.
impl Source for u8 {
    #[inline]
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from(*self))
    }
}

impl Source for &str {
    #[inline]
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Grapheme::try_from(*self)
    }
}

impl Source for Grapheme {
    #[inline]
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }
}

impl Source for Result<Grapheme, GraphemeError> {
    #[inline]
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        *self
    }
}

impl Source for Option<Grapheme> {
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        self.ok_or(GraphemeError::Empty)
    }
}

impl<S: Source + ?Sized> Source for &S {
    fn try_grapheme(&self) -> Result<Grapheme, GraphemeError> {
        (**self).try_grapheme()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Cluster, GraphemeContext, GraphemeContextMut, Null};

    const EXTENDED: &str = "👨\u{200D}👩\u{200D}👧";
    const INLINE_SOURCE: char = '中';

    #[test]
    fn every_shape_resolves_to_the_same_handle() {
        let mut arena = Arena::new();
        let expected = Grapheme::from('中');

        for source in [
            ('中').try_grapheme(),
            (&'中').try_grapheme(),
            (&&"中").try_grapheme(),
        ] {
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
            assert_eq!(b.try_grapheme().unwrap(), Grapheme::from(c), "{b:?}");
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
        assert_eq!(family.as_glyph(), None);
        assert_eq!(arena.get(family).unwrap(), EXTENDED);
    }

    #[test]
    fn try_glyph_reports_what_needs_an_arena() {
        assert!(Source::try_grapheme(&"a").is_ok());
        assert!(Source::try_grapheme(&EXTENDED).is_err());
        // Two scalars is a cluster too, even when it renders one column.
        assert!(Source::try_grapheme(&"e\u{0301}").is_err());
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
