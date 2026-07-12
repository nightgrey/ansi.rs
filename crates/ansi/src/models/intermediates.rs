use crate::Char;
use derive_more::{AsMut, Deref, DerefMut, Index, IndexMut, IntoIterator};
use std::borrow::{Borrow, BorrowMut};
use std::fmt;
use thiserror::Error;
use tinyvec::ArrayVec;

#[derive(
    Eq, Hash, Clone, PartialOrd, Ord, Deref, DerefMut, Index, IndexMut, AsMut, IntoIterator,
)]
#[as_mut(forward)]
#[into_iterator(owned, ref, ref_mut)]
pub struct Intermediates<const N: usize = 2>(ArrayVec<[Char; N]>);

impl<const N: usize> Intermediates<N> {
    #[inline]
    #[must_use]
    pub fn empty() -> Self {
        Self(ArrayVec::default())
    }

    #[inline]
    pub fn new<I>(intermediates: impl IntoIterator<Item = I>) -> Self
    where
        Self: FromIterator<I>,
    {
        Self::from_iter(intermediates)
    }

    #[inline]
    pub fn try_from_iter<I>(iter: I) -> Result<Self, ParseIntermediatesError>
    where
        I: IntoIterator<Item = Result<Char, ParseIntermediatesError>>,
    {
        iter.into_iter()
            .try_fold(
                ArrayVec::<[Char; N]>::default(),
                |mut array, maybe_intermediate| {
                    // `try_push` returns `Some(item)` when the array is full
                    if array.try_push(maybe_intermediate?).is_some() {
                        return Err(ParseIntermediatesError::TooMany);
                    }

                    Ok(array)
                },
            )
            .map(Self)
    }

    #[inline]
    fn from_iter_lossy<I, T>(iter: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<Option<Char>>,
    {
        Self(ArrayVec::from_iter(
            iter.into_iter().filter_map(Into::into).take(N),
        ))
    }

    #[inline]
    pub fn try_from_bytes(bytes: &[u8]) -> Result<Self, ParseIntermediatesError> {
        Self::try_from_iter(
            bytes
                .iter()
                .map(|&byte| Char::from_u8(byte).ok_or(ParseIntermediatesError::Invalid)),
        )
    }

    #[inline]
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::from_iter(bytes)
    }

    #[inline]
    pub fn try_from_str(string: &str) -> Result<Self, ParseIntermediatesError> {
        // NOTE: The original implementation used `filter_map`, which silently skips
        // non-ASCII characters instead of returning an error.
        Self::try_from_iter(string.chars().filter_map(|c| c.as_ascii()).map(Ok))
    }

    #[inline]
    #[must_use]
    pub fn from_str(string: &str) -> Self {
        Self::from_iter(string.chars())
    }

    #[inline]
    pub fn try_from_chars(chars: &[char]) -> Result<Self, ParseIntermediatesError> {
        Self::try_from_iter(
            chars
                .iter()
                .map(|&char| char.as_ascii().ok_or(ParseIntermediatesError::Invalid)),
        )
    }

    #[inline]
    #[must_use]
    pub fn from_chars(chars: &[char]) -> Self {
        Self::from_iter(chars)
    }

    #[inline]
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        unsafe { &*(std::ptr::from_ref::<[Char]>(self.0.as_slice()) as *const [u8]) }
    }

    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        unsafe { str::from_utf8_unchecked(self.as_bytes()) }
    }
}

impl<const N: usize> fmt::Display for Intermediates<N> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl<const N: usize> fmt::Debug for Intermediates<N> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}
impl<const N: usize> Default for Intermediates<N> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<const N: usize> AsRef<[u8]> for Intermediates<N> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl<const N: usize> AsRef<str> for Intermediates<N> {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize> AsRef<[Char]> for Intermediates<N> {
    #[inline]
    fn as_ref(&self) -> &[Char] {
        self.0.as_slice()
    }
}

impl<const N: usize> Borrow<[Char]> for Intermediates<N> {
    fn borrow(&self) -> &[Char] {
        self.as_slice()
    }
}

impl<const N: usize> BorrowMut<[Char]> for Intermediates<N> {
    fn borrow_mut(&mut self) -> &mut [Char] {
        self.as_mut_slice()
    }
}

impl<const N: usize> Borrow<str> for Intermediates<N> {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize> PartialEq<Intermediates<N>> for [u8] {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        self == other.as_bytes()
    }
}

impl<const N: usize> PartialEq<&[u8]> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &&[u8]) -> bool {
        self.as_bytes() == *other
    }
}

impl<const N: usize> PartialEq<Intermediates<N>> for &[u8] {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        *self == other.as_bytes()
    }
}

impl<const N: usize, const M: usize> PartialEq<[u8; M]> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &[u8; M]) -> bool {
        self.as_bytes() == other
    }
}

impl<const N: usize, const M: usize> PartialEq<Intermediates<N>> for [u8; M] {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        self.as_slice() == other.as_bytes()
    }
}

impl<const N: usize> PartialEq<str> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}
impl<const N: usize> PartialEq<Intermediates<N>> for str {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl<const N: usize> PartialEq<&str> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl<const N: usize> PartialEq<Intermediates<N>> for &str {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        *self == other.as_str()
    }
}

impl<const N: usize> PartialEq<String> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> PartialEq<Intermediates<N>> for String {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> PartialEq<Vec<u8>> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &Vec<u8>) -> bool {
        self.as_bytes() == other.as_slice()
    }
}

impl<const N: usize> PartialEq<Intermediates<N>> for Vec<u8> {
    #[inline]
    fn eq(&self, other: &Intermediates<N>) -> bool {
        self.as_slice() == other.as_bytes()
    }
}

impl<const N: usize, const M: usize> PartialEq<Intermediates<M>> for Intermediates<N> {
    #[inline]
    fn eq(&self, other: &Intermediates<M>) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

#[derive(Debug, Error)]
pub enum ParseIntermediatesError {
    #[error("Too many intermediates")]
    TooMany,
    #[error("Invalid intermediate")]
    Invalid,
}
impl<const N: usize> TryFrom<&[u8]> for Intermediates<N> {
    type Error = ParseIntermediatesError;

    #[inline]
    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        Self::try_from_bytes(bytes)
    }
}
impl<const N: usize> TryFrom<&str> for Intermediates<N> {
    type Error = ParseIntermediatesError;

    #[inline]
    fn try_from(string: &str) -> Result<Self, Self::Error> {
        Self::try_from_str(string)
    }
}

impl<const N: usize> TryFrom<&[char]> for Intermediates<N> {
    type Error = ParseIntermediatesError;

    #[inline]
    fn try_from(chars: &[char]) -> Result<Self, Self::Error> {
        Self::try_from_chars(chars)
    }
}

impl<const N: usize> From<[u8; N]> for Intermediates<N> {
    #[inline]
    fn from(bytes: [u8; N]) -> Self {
        Self::from_bytes(&bytes)
    }
}
impl<const N: usize> From<[char; N]> for Intermediates<N> {
    #[inline]
    fn from(chars: [char; N]) -> Self {
        Self::from_chars(&chars)
    }
}

impl<const N: usize> FromIterator<Char> for Intermediates<N> {
    fn from_iter<__T: IntoIterator<Item = Char>>(iter: __T) -> Self {
        Self(ArrayVec::from_iter(iter))
    }
}

impl<'a, const N: usize> FromIterator<&'a Char> for Intermediates<N> {
    fn from_iter<__T: IntoIterator<Item = &'a Char>>(iter: __T) -> Self {
        Self::from_iter(iter.into_iter().copied())
    }
}

impl<const N: usize> FromIterator<u8> for Intermediates<N> {
    fn from_iter<__T: IntoIterator<Item = u8>>(iter: __T) -> Self {
        Self::from_iter_lossy(iter.into_iter().map(Char::from_u8))
    }
}

impl<'a, const N: usize> FromIterator<&'a u8> for Intermediates<N> {
    fn from_iter<__T: IntoIterator<Item = &'a u8>>(iter: __T) -> Self {
        Self::from_iter_lossy(iter.into_iter().map(|&byte| Char::from_u8(byte)))
    }
}

impl<'a, const N: usize> FromIterator<char> for Intermediates<N> {
    fn from_iter<__T: IntoIterator<Item = char>>(iter: __T) -> Self {
        Self::from_iter_lossy(iter.into_iter().map(|char| char.as_ascii()))
    }
}

impl<'a, const N: usize> FromIterator<&'a char> for Intermediates<N> {
    fn from_iter<__T: IntoIterator<Item = &'a char>>(iter: __T) -> Self {
        Self::from_iter_lossy(iter.into_iter().map(char::as_ascii))
    }
}

impl<const N: usize> Extend<Char> for Intermediates<N> {
    #[inline]
    fn extend<I: IntoIterator<Item = Char>>(&mut self, iter: I) {
        Extend::extend(&mut self.0, iter);
    }
}

impl<const N: usize> Extend<u8> for Intermediates<N> {
    #[inline]
    fn extend<I: IntoIterator<Item = u8>>(&mut self, iter: I) {
        Extend::extend(self, iter.into_iter().filter_map(Char::from_u8));
    }
}

impl<const N: usize> Extend<char> for Intermediates<N> {
    #[inline]
    fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) {
        Extend::extend(self, iter.into_iter().filter_map(|c| c.as_ascii()));
    }
}

impl<'a, const N: usize> Extend<&'a str> for Intermediates<N> {
    #[inline]
    fn extend<I: IntoIterator<Item = &'a str>>(&mut self, iter: I) {
        Extend::extend(self, iter.into_iter().flat_map(|s| s.chars()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_str() {
        let intermediates: Intermediates = Intermediates::from_str("ab");
        dbg!(intermediates);
    }
}
