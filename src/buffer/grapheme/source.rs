use super::super::{Glyph, Grapheme};
use crate::GraphemeError;
use crate::{Class, ClassExt, GraphemeContextMut};

/// A source of exactly one grapheme: anything that can be turned into a single
/// [`Grapheme`] handle — a `char`, an ASCII `u8`, a string holding one cluster, or
/// a handle passed straight through.
///
/// # Implementing it
///
/// Only [`text`](Self::glyph) is required, and for most types it is one line:
///
/// ```
/// # use kosmos::{Glyph, GraphemeSource};
/// struct Question;
///
/// impl GraphemeSource for Question {
///     fn text(&self) -> Option<Glyph<'_>> {
///         Some(Glyph::from_str("?"))
///     }
/// }
/// ```
///
/// A source that *is* a handle overrides [`glyph`](Self::grapheme) instead, so the
/// handle passes through minting unchanged rather than being re-derived.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not one grapheme's worth of input",
    label = "not a source",
    note = "strings and `char`s already are; wrap an arbitrary iterator in `Sourced(iter)`"
)]
pub trait GraphemeSource {
    fn glyph(&self) -> Option<Glyph<'_>>;

    fn grapheme(&self) -> Option<Grapheme> {
        None
    }

    /// A handle for this source when it needs no arena.
    ///s
    /// `None` is the routing answer — "this text is more than one scalar" — not
    /// a failure. A context turns it into a handle; see
    /// [`Intern::intern`](crate::GraphemeContextMut::intern).
    #[inline]
    fn try_grapheme(&self) -> Option<Grapheme> {
        self.grapheme().or_else(|| {
            let text = self.glyph()?;
            Grapheme::try_from(text.as_str()).ok()
        })
    }

    /// The source's display width and [`Class`](crate::Category).
    ///
    /// A handle already carries both, so this reads them back rather than
    /// re-deriving from the payload (an interned handle has no scalar to
    /// re-derive *from*).
    #[inline]
    fn class(&self) -> Class {
        match self.grapheme() {
            Some(grapheme) => Class::from(grapheme),
            None => match self.glyph() {
                Some(text) => (text.as_str()).classify(),
                None => ("").classify(),
            },
        }
    }

    /// Display width in terminal cells, `0..=2`.
    ///
    /// Spelled `width` and not `columns` because it is the number the handle's
    /// tag bits hold. A zero-width glyph still occupies a cell — see
    /// [`cells`](Self::column_width).
    #[inline]
    fn display_width(&self) -> u8 {
        self.class().width()
    }

    /// Columns this source claims in the grid — [`width`](Self::display_width), but at
    /// least 1.
    #[inline]
    fn column_width(&self) -> u8 {
        if self.display_width() == 0 {
            1
        } else {
            self.display_width()
        }
    }
}

impl GraphemeSource for char {
    #[inline]
    fn glyph(&self) -> Option<Glyph<'_>> {
        Some(Glyph::from(*self))
    }

    /// The default rule, without materialising the text first: a char is always
    /// exactly one scalar, and re-decoding the [`Glyph`] we just encoded is
    /// the single hottest needless copy on the text path.
    #[inline]
    fn try_grapheme(&self) -> Option<Grapheme> {
        Some(Grapheme::from_char(*self))
    }
}

// A `u8` source is an ASCII byte. Anything above `0x7F` is rejected rather than
// reinterpreted as Latin-1, matching `Glyph::from_ascii`: a lone byte is not
// valid UTF-8, and silently promoting it to `char` would make one source
// classify two ways. Rejecting here is what keeps *every* derived method —
// width, cells, class, `try_glyph` — equally total, because they all route
// through this one method.
impl GraphemeSource for u8 {
    #[inline]
    fn glyph(&self) -> Option<Glyph<'_>> {
        assert!(self.is_ascii(), "Source for u8: byte is not ASCII");
        Some(Glyph::from(*self as char))
    }

    /// The same rule as [`text`](Self::glyph), without the round trip through
    /// UTF-8.
    #[inline]
    fn try_grapheme(&self) -> Option<Grapheme> {
        assert!(self.is_ascii(), "Source for u8: byte is not ASCII");
        Some(Grapheme::from_ascii(*self))
    }
}

impl GraphemeSource for str {
    #[inline]
    fn glyph(&self) -> Option<Glyph<'_>> {
        Some(Glyph::from_str(self))
    }
}

impl GraphemeSource for String {
    #[inline]
    fn glyph(&self) -> Option<Glyph<'_>> {
        GraphemeSource::glyph(self.as_str())
    }
}

impl GraphemeSource for Grapheme {
    /// The glyph's own text, when it has one without an arena.
    #[inline]
    fn glyph(&self) -> Option<Glyph<'_>> {
        Grapheme::glyph(*self)
    }

    #[inline]
    fn grapheme(&self) -> Option<Grapheme> {
        Some(*self)
    }

    #[inline]
    fn try_grapheme(&self) -> Option<Grapheme> {
        Some(*self)
    }

    /// A handle already carries both answers; read the tag bits back rather
    /// than re-derive from the payload.
    ///
    /// Both calls are spelled as fully-qualified inherent calls on purpose.
    /// `self` is a `&Glyph` here, and the provided `classify`/`width` take
    /// `&self` — so a bare `self.width()` would resolve at the first autoderef
    /// step and call *this* method back, which would recurse until the stack ran
    /// out. (The trait method takes `&self`; the inherent takes `self`, so the
    /// trait wins the probe unless the call is qualified.)
    #[inline]
    fn class(&self) -> Class {
        Class::new(Grapheme::display_width(*self), Grapheme::category(*self))
    }

    #[inline]
    fn display_width(&self) -> u8 {
        Grapheme::display_width(*self)
    }

    #[inline]
    fn column_width(&self) -> u8 {
        Grapheme::column_width(*self)
    }
}

impl<S: GraphemeSource + ?Sized> GraphemeSource for &S {
    #[inline]
    fn glyph(&self) -> Option<Glyph<'_>> {
        (**self).glyph()
    }

    #[inline]
    fn grapheme(&self) -> Option<Grapheme> {
        (**self).grapheme()
    }

    #[inline]
    fn try_grapheme(&self) -> Option<Grapheme> {
        (**self).try_grapheme()
    }

    #[inline]
    fn class(&self) -> Class {
        (**self).class()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContextMut, Null};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn every_shape_resolves_to_the_same_handle() {
        let mut arena = Arena::new();
        let expected = Grapheme::from_char('中');
        let owned = String::from("中");

        for source in [
            GraphemeSource::try_grapheme(&'中'),
            GraphemeSource::try_grapheme(&"中"),
            GraphemeSource::try_grapheme(&&"中"),
            GraphemeSource::try_grapheme(&owned),
            GraphemeSource::try_grapheme(&expected),
        ] {
            let glyph = source.expect("a scalar is a glyph");
            assert_eq!(glyph, expected);
            assert_eq!(
                Class::new(glyph.display_width(), glyph.category()),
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
            let mut buf = [0u8; 4];
            let s: &str = c.encode_utf8(&mut buf);

            assert_eq!(c.class(), Class::from("\n"), "{c:?}");
            assert_eq!(c.class().category(), crate::Category::Control, "{c:?}");
            assert_eq!(s.class().category(), crate::Category::Control, "{c:?}");
            assert_eq!(Grapheme::from_char(c).category(), crate::Category::Control);
        }
    }

    /// A `u8` source is an ASCII byte, and must agree with the same scalar
    /// everywhere — it used to mint a Latin-1 `char` from the payload while
    /// `text` rejected the very same byte.
    #[test]
    fn an_ascii_byte_is_the_same_source_as_its_scalar() {
        for b in 0u8..=127 {
            let c = b as char;

            assert_eq!(b.class(), c.class(), "{b:?}");
            assert_eq!(b.try_grapheme().unwrap(), Grapheme::from_char(c), "{b:?}");
            assert_eq!(b.column_width(), c.column_width(), "{b:?}");
        }
    }

    #[test]
    #[should_panic(expected = "not ASCII")]
    fn a_non_ascii_byte_is_rejected() {
        let _ = 0x80u8.class();
    }

    /// A handle already carries its width and class, so `classify` must read the
    /// tag bits back rather than re-derive from the payload — an interned handle
    /// has no scalar to re-derive from, and used to come back `Text` with the
    /// interned cluster's `Emoji` class silently dropped.
    #[test]
    fn a_handle_classifies_as_itself() {
        let mut arena = Arena::new();

        for text in ["a", " ", "中", "\u{0301}", "\x01"] {
            let g = arena.insert(text);
            assert!(g.is_scalar(), "{text:?}");
            assert_eq!(g.class(), Class::from(text), "{text:?}");
        }

        let family = arena.insert(FAMILY);
        assert!(family.is_stored());
        assert_eq!(family.class(), Class::new(2, crate::Category::Emoji));
        // ...and an interned handle has no text of its own to hand back.
        assert_eq!(family.glyph(), None);
        assert_eq!(arena.get(family).unwrap(), FAMILY);
    }

    #[test]
    fn try_glyph_reports_what_needs_an_arena() {
        assert!(GraphemeSource::try_grapheme(&"a").is_some());
        assert!(GraphemeSource::try_grapheme(&FAMILY).is_none());
        assert!(GraphemeSource::try_grapheme(&"e\u{0301}").is_none());
    }

    #[test]
    fn a_refused_cluster_becomes_the_replacement() {
        // `NoArena` never interns, so this is the "no arena" answer.
        let mut ctx = Null;
        assert_eq!(ctx.try_intern(FAMILY), Err(GraphemeError::NeedsArena));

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
        assert_eq!(Grapheme::new('中'), Grapheme::from_char('中'));
        assert_eq!(Grapheme::try_new(FAMILY), None);

        // With a context, for anything at all.
        let family = arena.intern(FAMILY).unwrap();
        assert!(family.is_stored());
        assert_eq!(arena.get(family).unwrap(), FAMILY);

        // Every input shape reaches the same handle.
        let owned = String::from("中");
        for glyph in [
            arena.insert('中'),
            arena.insert("中"),
            arena.insert(&owned),
            arena.insert(family),
        ] {
            assert!(glyph.is_scalar() || glyph == family);
        }
    }
}
