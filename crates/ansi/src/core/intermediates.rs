use crate::{Inter, ParseAnsiCharError};
use derive_more::{AsMut, Deref, DerefMut, Index, IndexMut, IntoIterator};
use itertools::{FoldWhile, Itertools};
use maybe::Maybe;
use std::borrow::{Borrow, BorrowMut};
use std::fmt;
use std::fmt::Debug;
use std::str::FromStr;
use tinyvec::ArrayVec;

/// The intermediate bytes (0x20–0x2F) of an ANSI sequence, of which there
/// are at most two.
#[derive(
    Eq, Clone, Copy, PartialOrd, Ord, Deref, DerefMut, Index, IndexMut, AsMut, IntoIterator,
)]
#[as_mut(forward)]
#[into_iterator(owned, ref, ref_mut)]
pub struct Intermediates(ArrayVec<[Inter; 2]>);

impl Intermediates {
    /// The maximum number of intermediate bytes (two).
    pub const CAPACITY: usize = 2;

    /// An empty `Intermediates` (no bytes).
    #[inline]
    #[must_use]
    pub fn empty() -> Self {
        Self(ArrayVec::default())
    }

    /// Creates `Intermediates` from an iterator of convertible values.
    ///
    /// See [`Intermediates::from_iter_lossy`].
    #[inline]
    pub fn new<T>(intermediates: impl IntoIterator<Item = T>) -> Self
    where
        Inter: TryFrom<T>,
    {
        Self::from_iter_lossy(intermediates)
    }

    /// Creates `Intermediates` from an array.
    pub fn from_array(array: [Inter; Intermediates::CAPACITY]) -> Self {
        Self(ArrayVec::from(array))
    }

    /// Creates a `Intermediates` from an iterator of convertible values.
    ///
    /// Fails if the iterator contains more than two items or if any character is invalid.
    ///
    /// # Examples
    ///
    /// ```
    /// use ansi::{Intermediates, ParseAnsiCharError};
    ///
    /// assert_eq!(
    ///     Intermediates::try_from_iter(['$', '!']),
    ///     Ok(Intermediates::from_str_lossy("$!"))
    /// );
    ///
    /// // Fails if any character is invalid...
    /// assert_eq!(Intermediates::try_from_iter(['a', 'b']), Err(ParseAnsiCharError::Invalid));
    /// // ...or if more than two items are given.
    /// assert_eq!(Intermediates::try_from_iter(['$', '$', '$']), Err(ParseAnsiCharError::Overflow));
    /// ```
    #[inline]
    pub fn try_from_iter<'a, I, T>(iter: I) -> Result<Self, ParseAnsiCharError>
    where
        I: IntoIterator<Item = T>,
        Inter: TryFrom<T>,
    {
        iter.into_iter()
            .try_fold(
                ArrayVec::<[Inter; 2]>::default(),
                |mut array, maybe_intermediate| {
                    if array.len() == 2 {
                        return Err(ParseAnsiCharError::Overflow);
                    }

                    if let Ok(intermediate) = Inter::try_from(maybe_intermediate)
                        && intermediate.is_some()
                    {
                        if array.try_push(intermediate).is_some() {
                            return Err(ParseAnsiCharError::Overflow);
                        }
                    } else {
                        return Err(ParseAnsiCharError::Invalid);
                    }
                    Ok(array)
                },
            )
            .map(Self)
    }

    /// Creates `Intermediates` from a byte slice.
    ///
    /// See [`Intermediates::try_from_iter`].
    #[inline]
    pub fn try_from_bytes(bytes: &[u8]) -> Result<Self, ParseAnsiCharError> {
        Self::try_from_iter(bytes.iter().copied())
    }

    /// Creates `Intermediates` from a string.
    ///
    /// See [`Intermediates::try_from_iter`].
    #[inline]
    pub fn try_from_str(string: &str) -> Result<Self, ParseAnsiCharError> {
        // NOTE: The original implementation used `filter_map`, which silently skips
        // non-Intermediate characters instead of returning an error.
        Self::try_from_iter(string.chars())
    }

    /// Creates `Intermediates` from a slice of characters.
    ///
    /// See [`Intermediates::try_from_iter`].
    #[inline]
    pub fn try_from_chars(chars: &[char]) -> Result<Self, ParseAnsiCharError> {
        Self::try_from_iter(chars.iter().copied())
    }

    /// Creates a lossy `Intermediates` from an iterator of convertible values.
    ///
    /// It parses **until it encounters an invalid character** or reaches the maximum capacity of two items.
    /// This means that any valid character after an invalid one is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use ansi::Intermediates;
    ///
    /// // Only takes items until an invalid character is encountered.
    /// let intermediates = Intermediates::from_iter_lossy(['a', '$']);
    /// assert_eq!(intermediates.as_str(), "");
    ///
    /// // Only takes at most two items.
    /// let intermediates = Intermediates::from_iter_lossy("$$$$$".chars());
    /// assert_eq!(intermediates.as_str(), "$$");
    /// ```
    #[inline]
    pub fn from_iter_lossy<I, T>(iter: I) -> Self
    where
        I: IntoIterator<Item = T>,
        Inter: TryFrom<T>,
    {
        Self(
            iter.into_iter()
                .map_while(|maybe_intermediate| Inter::try_from(maybe_intermediate).ok())
                .filter(Inter::is_some)
                .fold_while(ArrayVec::<[Inter; 2]>::default(), |mut array, inter| {
                    if array.len() == 2 {
                        return FoldWhile::Done(array);
                    }

                    if array.try_push(inter).is_some() {
                        FoldWhile::Done(array)
                    } else {
                        FoldWhile::Continue(array)
                    }
                })
                .into_inner(),
        )
    }

    /// Creates a lossy `Intermediates` from an iterator of convertible values.
    ///
    /// See [`Intermediates::from_iter_lossy`].
    #[inline]
    #[must_use]
    pub fn from_bytes_lossy(bytes: &[u8]) -> Self {
        Self::from_iter_lossy(bytes.iter().copied())
    }

    /// Creates a lossy `Intermediates` from an iterator of convertible values.
    ///
    /// See [`Intermediates::from_iter_lossy`].
    #[inline]
    #[must_use]
    pub fn from_str_lossy(string: &str) -> Self {
        Self::from_iter_lossy(string.chars())
    }

    /// Creates a lossy `Intermediates` from an iterator of convertible values.
    ///
    /// See [`Intermediates::from_iter_lossy`].
    #[inline]
    #[must_use]
    pub fn from_chars_lossy(chars: &[char]) -> Self {
        Self::from_iter_lossy(chars.iter().copied())
    }

    /// Pushes an intermediate onto the end of the `Intermediates`.
    ///
    /// # Panics
    ///
    /// If the intermediate is invalid or `Intermediates` is full.
    #[inline]
    pub fn push<T>(&mut self, intermediate: T)
    where
        Inter: TryFrom<T, Error = ParseAnsiCharError>,
    {
        self.0.push(Inter::try_from(intermediate).unwrap());
    }

    /// Pushes an intermediate onto the end, reporting invalid input or
    /// overflow instead of panicking.
    #[inline]
    pub fn try_push<T>(&mut self, intermediate: T) -> Result<(), ParseAnsiCharError>
    where
        Inter: TryFrom<T, Error = ParseAnsiCharError>,
    {
        match Inter::try_from(intermediate) {
            Ok(intermediate) => {
                if self.0.try_push(intermediate).is_some() {
                    Err(ParseAnsiCharError::Overflow)
                } else {
                    Ok(())
                }
            }
            Err(e) => Err(e),
        }
    }

    /// The intermediates as a slice.
    #[inline]
    #[must_use]
    pub const fn as_slice(&self) -> &[Inter] {
        self.0.as_inner()
    }

    /// Returns `Intermediates` as a slice of characters.
    ///
    /// Note: `Inter::None` will be represented as `char::MIN`.
    #[inline]
    #[must_use]
    pub fn as_chars(&self) -> &[char] {
        unsafe {
            &*core::ptr::slice_from_raw_parts(
                std::ptr::from_ref::<[Inter]>(self.0.as_inner()) as *const char,
                self.0.len(),
            )
        }
    }

    /// Returns `Intermediates` as a slice of bytes.
    ///
    /// Note: `Inter::None` will be represented as `0`.
    #[inline]
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        unsafe {
            &*core::ptr::slice_from_raw_parts(
                std::ptr::from_ref::<[Inter]>(self.0.as_inner()) as *const u8,
                self.0.len(),
            )
        }
    }

    /// Returns `Intermediates` as a string.
    ///
    /// Note: `Inter::None` will be represented as `\0`.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        unsafe { str::from_utf8_unchecked(self.as_bytes()) }
    }
}

impl fmt::Display for Intermediates {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        std::fmt::Display::fmt(&self.as_str(), f)
    }
}

impl fmt::Debug for Intermediates {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("Intermediates::None");
        }
        f.debug_list().entries(self.iter()).finish()
    }
}
impl Default for Intermediates {
    fn default() -> Self {
        Self::empty()
    }
}

impl AsRef<[u8]> for Intermediates {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl AsRef<str> for Intermediates {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<[Inter]> for Intermediates {
    #[inline]
    fn as_ref(&self) -> &[Inter] {
        self.0.as_slice()
    }
}

impl Borrow<[Inter]> for Intermediates {
    fn borrow(&self) -> &[Inter] {
        self.as_slice()
    }
}

impl BorrowMut<[Inter]> for Intermediates {
    fn borrow_mut(&mut self) -> &mut [Inter] {
        self.as_mut_slice()
    }
}

impl Borrow<str> for Intermediates {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq<Intermediates> for [u8] {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        self == other.as_bytes()
    }
}

impl PartialEq<&[u8]> for Intermediates {
    #[inline]
    fn eq(&self, other: &&[u8]) -> bool {
        self.as_bytes() == *other
    }
}

impl PartialEq<Intermediates> for &[u8] {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        *self == other.as_bytes()
    }
}

impl<const M: usize> PartialEq<[u8; M]> for Intermediates {
    #[inline]
    fn eq(&self, other: &[u8; M]) -> bool {
        self.as_bytes() == other
    }
}

impl<const M: usize> PartialEq<Intermediates> for [u8; M] {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        self.as_slice() == other.as_bytes()
    }
}

impl PartialEq<str> for Intermediates {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}
impl PartialEq<Intermediates> for str {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialEq<&str> for Intermediates {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<Intermediates> for &str {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<String> for Intermediates {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Intermediates> for String {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Vec<u8>> for Intermediates {
    #[inline]
    fn eq(&self, other: &Vec<u8>) -> bool {
        self.as_bytes() == other.as_slice()
    }
}

impl PartialEq<Intermediates> for Vec<u8> {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        self.as_slice() == other.as_bytes()
    }
}

impl PartialEq<Intermediates> for Intermediates {
    #[inline]
    fn eq(&self, other: &Intermediates) -> bool {
        self.0 == other.0
    }
}

impl TryFrom<&str> for Intermediates {
    type Error = ParseAnsiCharError;

    #[inline]
    fn try_from(string: &str) -> Result<Self, Self::Error> {
        Self::try_from_str(string)
    }
}

impl<T: Copy> From<&[T]> for Intermediates
where
    Inter: TryFrom<T>,
{
    #[inline]
    fn from(bytes: &[T]) -> Self {
        Self::from_iter_lossy(bytes.iter().copied())
    }
}

impl<T, const M: usize> From<[T; M]> for Intermediates
where
    Inter: TryFrom<T>,
{
    #[inline]
    fn from(array: [T; M]) -> Self {
        Self::from_iter_lossy(array)
    }
}

impl<T> FromIterator<T> for Intermediates
where
    Inter: TryFrom<T>,
{
    fn from_iter<__T: IntoIterator<Item = T>>(iter: __T) -> Self {
        Self::from_iter_lossy(iter)
    }
}

impl<T> Extend<T> for Intermediates
where
    Inter: TryFrom<T>,
{
    #[inline]
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        Extend::extend(
            &mut self.0,
            iter.into_iter()
                .map_while(|maybe_intermediate| Inter::try_from(maybe_intermediate).ok()),
        );
    }
}

impl FromStr for Intermediates {
    type Err = ParseAnsiCharError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_str() {
        assert_eq!(Intermediates::from_str_lossy("a$"), "");
    }
}
