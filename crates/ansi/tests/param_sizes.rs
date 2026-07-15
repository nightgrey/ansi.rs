use ansi::{Param, ParametersArray};

/// The decoder's stack-allocated parameter storage lives in its hot path;
/// the `u16` offset narrowing is what keeps it small (`usize` starts alone
/// were 264 of the former 336 bytes).
#[test]
fn parameters_array_stays_compact() {
    assert_eq!(size_of::<Param>(), 2, "Param is a NonZeroU16 in disguise");
    assert!(
        size_of::<ParametersArray>() <= 136,
        "ParametersArray grew: {} bytes",
        size_of::<ParametersArray>()
    );
}
