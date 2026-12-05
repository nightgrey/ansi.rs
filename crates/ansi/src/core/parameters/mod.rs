mod accumulating;
mod from_str;
mod param;
mod parameterized;
mod parameters;
mod parameters_array;
mod params;

pub use accumulating::*;
pub use from_str::*;
pub use param::*;
pub use parameterized::*;
pub use parameters::*;
pub use parameters_array::*;
pub use params::*;

#[macro_export]
macro_rules! params {
    // Empty
    () => {
        {
            $crate::Parameters::new()
        }
    };
    // [_]
    ($($elem:literal),+ $(,)?) => (
        {
            $crate::Parameters::from_iter([$($elem),*])
        }
    );
    // [[_]]
    ($([$($elem:literal),* $(,)?]),+ $(,)?) => (
        {
            let mut params = $crate::Parameters::new();
            $(
                params.push_group([$($elem),*]);
            )+
            params
        }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The decoder's stack-allocated parameter storage lives in its hot path;
    /// the narrow `u16`-wide [`Param`] and `u8` group starts are what keep it
    /// small — `usize` starts alone were 264 of the former 336 bytes.
    #[test]
    fn parameters_array_stays_compact() {
        assert_eq!(size_of::<Param>(), 2, "Param is a NonZeroU16 in disguise");
        assert!(
            size_of::<ParametersArray>() <= 136,
            "ParametersArray grew: {} bytes",
            size_of::<ParametersArray>()
        );
    }
}
