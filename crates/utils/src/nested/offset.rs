/// The integer type a nested collection stores its `starts` offsets in.
///
/// `usize` is the default; narrower types shrink the `starts` array for
/// storage whose value count is statically bounded (e.g. ANSI parameters
/// cap at 32 values, so `u8`/`u16` offsets suffice — at a quarter of the
/// memory).
///
/// Choose an offset type that can hold the storage's maximum *value count*:
/// [`from_usize`](Self::from_usize) debug-asserts on overflow (growth past
/// the offset domain is a bug in the storage's capacity bounds, not a
/// runtime condition).
pub trait Offset: Copy + Default + PartialEq + PartialOrd + core::fmt::Debug {
    fn from_usize(n: usize) -> Self;
    fn to_usize(self) -> usize;
}

macro_rules! impl_offset {
    ($($t:ty),*) => {$(
        impl Offset for $t {
            #[inline]
            fn from_usize(n: usize) -> Self {
                debug_assert!(
                    <$t>::try_from(n).is_ok(),
                    concat!("offset ", stringify!($t), " overflow: {}"),
                    n
                );
                n as $t
            }

            #[inline]
            fn to_usize(self) -> usize {
                self as usize
            }
        }
    )*};
}

impl_offset!(u8, u16, u32, usize);
