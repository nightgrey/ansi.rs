//! Conversions from common types into iterators of [`Source`]s.
//!
//! The [`IntoSources`] trait is the front door of the crate: it describes
//! everything that can be turned into graphemes — strings, characters, slices,
//! vectors, options, and (via the [`Sources`] adapter) arbitrary iterators.
//!
//! You rarely need to name this trait yourself. Functions that consume text,
//! like [`Graphemes::new`] or a widget's `set_string`, take
//! `impl IntoSources` and work uniformly across all of these:
//!
//! ```
//! # use kosmos::IntoSources;
//! let from_str  = "héllo".graphemes();
//! let from_char = '中'.graphemes();
//! let from_vec  = vec!['a', 'b'].graphemes();
//! let from_arr  = [b'a', b'b'].graphemes();
//!
//! assert_eq!(from_str.count(), 5);
//! assert_eq!(from_char.count(), 1);
//! assert_eq!(from_vec.count(), 2);
//! assert_eq!(from_arr.count(), 2);
//! ```
//!
//! # Choosing a source type
//!
//! | Input                | What you get                        | Arena needed?           |
//! |----------------------|-------------------------------------|-------------------------|
//! | `&str`, `&String`    | One [`Source`] per extended grapheme | Never                  |
//! | `char`, `u8`         | A single source                      | For extended graphemes |
//! | `Vec<S>`, `[S; N]`   | One source per element               | For extended graphemes |
//! | `&[S]`               | One source per element (by ref)      | For extended graphemes |
//! | `Option<S>`          | Zero or one sources                  | For extended graphemes |
//! | Any iterator         | One source per item, via [`Sources`] | For extended graphemes |
//!
//! If your source type needs an arena to represent multi-`char` graphemes,
//! attach one with [`Graphemes::with_context`].

use crate::RenderCommand::Grapheme;
use crate::{Graphemes, Null, Segmentation, Source, TryGraphemes};
use std::borrow::Cow;
use std::str::Chars;

/// An adapter for wrapping any iterator as a source of [`Source`]s.
///
/// [`IntoSources`] is deliberately implemented for a fixed set of common
/// containers rather than all [`IntoIterator`]s, so that the trait needs no
/// dispatch marker and stays trivial to use in generic APIs. If you have an
/// arbitrary iterator — filtered, reversed, mapped, chained — wrap it in
/// [`Sources`] to opt in:
///
/// ```
/// # use kosmos::{IntoSources, Sources};
/// let graphemes: Vec<_> = Sources("hello".chars().rev()).graphemes().collect();
/// ```
///
/// Because it is a tuple struct with a public field, no helper function is
/// needed — construct it directly at the call site.
///
/// # Examples
///
/// ```
/// # use kosmos::{IntoSources, Sources};
/// // Any iterator whose items are sources:
/// let it = vec!['h', 'é', 'l', 'l', 'o'].into_iter().filter(|c| *c != 'l');
/// assert_eq!(Sources(it).graphemes().count(), 3);
/// ```

pub struct Sources<I>(pub I);

impl<I: Iterator<Item: Source>> IntoSources for Sources<I> {
    type Iter = I;
    fn into_sources(self) -> I {
        self.0
    }
}

/// A type that can be converted into an iterator of [`Source`]s.
///
/// This trait is the crate's unified input type. Anything that implements it
/// can be encoded into graphemes, and functions accepting grapheme input
/// should take `impl IntoSources` rather than any one concrete type.
///
/// # Provided implementations
///
/// **Text** — borrowed strings segment into one [`Source`] per extended
/// grapheme cluster, borrowing directly from the input with no allocation:
///
/// - `&str`, `&String`, `&Cow<str>`
///
/// **Single sources** — wrapped in [`std::iter::once`]:
///
/// - [`char`], [`u8`], [`Grapheme`](crate::Grapheme),
///   [`Cluster`](crate::Cluster)
///
/// **Containers** — one source per element:
///
/// - `Vec<S>`, `[S; N]`, `Option<S>`, `&Vec<S>`, `&[S]` where `S: Source`
///
/// **Iterators** — everything else, via the [`Sources`] adapter.
///
/// # Examples
///
/// Encoding a string:
///
/// ```
/// # use kosmos::IntoSources;
/// let graphemes: Vec<_> = "e\u{0301}!".graphemes().collect();
/// assert_eq!(graphemes.len(), 2);
/// ```
///
/// Encoding a single character:
///
/// ```
/// # use kosmos::IntoSources;
/// let graphemes: Vec<_> = '🦀'.graphemes().collect();
/// assert_eq!(graphemes.len(), 1);
/// ```
pub trait IntoSources {
    /// The iterator this type converts into.
    ///
    /// Each implementation picks the most efficient iterator available —
    /// [`Segmentation`] for borrowed text, [`std::vec::IntoIter`] for owned
    /// vectors, [`std::slice::Iter`] for borrowed slices, and so on — so
    /// encoding never costs more than the input already requires.
    type Iter: Iterator<Item: Source>;

    /// Converts `self` into an iterator of [`Source`]s.
    ///
    /// This is a low-level building block. Usually you want [`encode`] or
    /// [`try_encode`], which wrap the result in a grapheme iterator.
    ///
    /// [`encode`]: IntoSources::graphemes
    /// [`try_encode`]: IntoSources::try_graphemes
    fn into_sources(self) -> Self::Iter;

    /// Encodes `self` into an iterator of [`Grapheme`](crate::Grapheme)s,
    /// one per source.
    ///
    /// If a source does not bring an arena, graphemes that would need one
    /// are substituted with
    /// [`Grapheme::REPLACEMENT`](crate::Grapheme::REPLACEMENT).
    ///
    /// Add an arena with [`Graphemes::with_context`] and neither happens:
    ///
    /// ```
    /// # use kosmos::{Arena, IntoSources};
    /// let mut arena = Arena::new();
    /// let handles: Vec<_> = "e\u{0301}!".graphemes().with_context(&mut arena).collect();
    ///
    /// assert!(handles[0].is_extended());
    /// assert_eq!(handles.len(), 2);
    /// ```
    #[inline]
    fn graphemes(self) -> Graphemes<Self::Iter>
    where
        Self: Sized,
    {
        Graphemes::inline(self)
    }

    /// Encodes `self` into an iterator of [`Grapheme`](crate::Grapheme)s,
    /// one per source, reporting errors instead of substituting.
    ///
    /// If a source does not bring an arena, graphemes that would need one
    /// are returned as [`Err`] instead of being replaced — unlike
    /// [`encode`], nothing is silently lost.
    ///
    /// [`encode`]: IntoSources::graphemes
    ///
    /// # Examples
    ///
    /// ```
    /// # use kosmos::{Arena, IntoSources};
    /// let mut arena = Arena::new();
    /// let handles: Vec<_> = "e\u{0301}!".try_graphemes().collect();
    ///
    /// assert!(handles[0].is_ok());
    /// assert_eq!(handles.len(), 2);
    /// ```
    fn try_graphemes(self) -> TryGraphemes<Self::Iter>
    where
        Self: Sized,
    {
        TryGraphemes::inline(self)
    }
}

impl<'a> IntoSources for &'a str {
    type Iter = Segmentation<'a>;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        Segmentation::new(self)
    }
}
impl<'a> IntoSources for &'a String {
    type Iter = Segmentation<'a>;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        Segmentation::new(self)
    }
}
impl<'a> IntoSources for &'a Cow<'a, str> {
    type Iter = Segmentation<'a>;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        Segmentation::new(self)
    }
}

macro_rules! sources_for_one {
    ($($ty:ty),* $(,)?) => {$(
        impl<'a> IntoSources for $ty {
            type Iter = std::iter::Once<Self>;

            #[inline]
            fn into_sources(self) -> Self::Iter {
                std::iter::once(self)
            }
        }
    )*};
}

sources_for_one!(char, u8, crate::Grapheme, crate::Cluster<'a>);

impl<S: Source> IntoSources for Vec<S> {
    type Iter = std::vec::IntoIter<S>;

    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a Vec<S> {
    type Iter = std::slice::Iter<'a, S>;

    fn into_sources(self) -> Self::Iter {
        (self).into_iter()
    }
}
impl<S: Source, const N: usize> IntoSources for [S; N] {
    type Iter = std::array::IntoIter<S, N>;

    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}
impl<S: Source> IntoSources for Option<S> {
    type Iter = std::option::IntoIter<S>;

    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}
impl<'a, S: Source + Copy> IntoSources for &'a [S] {
    type Iter = std::slice::Iter<'a, S>;
    fn into_sources(self) -> Self::Iter {
        (self).into_iter()
    }
}
impl<'a> IntoSources for Chars<'a> {
    type Iter = Chars<'a>;

    fn into_sources(self) -> Self::Iter {
        self
    }
}
impl<'a> IntoSources for Segmentation<'a> {
    type Iter = Segmentation<'a>;

    fn into_sources(self) -> Self::Iter {
        self
    }
}
