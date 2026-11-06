pub use slotmap::Key as SlotmapId;
use slotmap::KeyData;
use std::fmt::Debug;

/// Creates a new node-identifier type that implements [`Id`].
///
/// The generated struct is a thin wrapper around a [`slotmap`] key, inheriting
/// its O(1) lookup, ABA-safe versioning, and compact representation.
///
/// # Examples
///
/// ```rust
/// use tree::{id, Id};
///
/// id!(WidgetId);
///
/// let id: WidgetId = 3_usize.into();
/// assert_eq!(id.index(), 3);
/// ```
#[macro_export]
macro_rules! id {
    ( $(#[$outer:meta])* $name:ident) => {
        use $crate::{Id as _, SlotmapId as _};

        slotmap::new_key_type! {
            $(#[$outer])*
            pub struct $name;
        }

        impl $crate::Id for $name { }
        impl From<usize> for $name {
            fn from(value: usize) -> Self {
                Self::new(value as u64)
            }
        }

        impl From<u64> for $name {
            fn from(value: u64) -> Self {
                Self::new(value)
            }
        }
        impl Into<u64> for $name {
            fn into(self) -> u64 {
                self.data().as_ffi() as u64
            }
        }
        impl Into<usize> for $name {
            fn into(self) -> usize {
                // The slot index *only*. `as_ffi` packs the version into the
                // high 32 bits, so returning it whole would break the
                // `from(i).into() == i` round-trip that the index-keyed
                // consumers ([`Partition`], [`Buckets`]) rely on — and their
                // first `resize` on a version-1 key would ask for four
                // billion slots.
                (self.data().as_ffi() & 0xffff_ffff) as usize
            }
        }
    };
}

/// A node identifier with `Option`-like semantics.
///
/// Every [`Id`] is either *some* (points to a valid slot) or *none* (the null
/// sentinel). The trait layers `Option`-like combinators — [`maybe`](Id::maybe),
/// [`index`](Id::index), etc. — directly onto the key so you can work with
/// structural pointers without constantly wrapping them in `Option`.
///
/// You rarely need to implement this trait by hand; use the [`id!`] macro
/// instead.
pub trait Id: slotmap::Key + From<KeyData> + From<usize> + Into<usize> {
    /// Creates a new ID from a raw value.
    fn new(value: u64) -> Self {
        Self::from(KeyData::from_ffi(value))
    }

    /// Returns the null (absent) sentinel for this key type.
    #[inline]
    #[must_use]
    fn none() -> Self {
        Self::null()
    }

    /// Returns `true` if this id is the null sentinel.
    #[inline]
    fn is_none(self) -> bool {
        self.is_null()
    }

    fn maybe(self) -> Option<Self> {
        if self.is_none() { None } else { Some(self) }
    }

    fn index(self) -> usize {
        Self::into(self)
    }
}
// A general-purpose default id type for trees that don't need a custom key.
id!(DefaultId);
