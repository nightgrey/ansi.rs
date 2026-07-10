/// Creates a [`NestedVec`](crate::NestedVec) from its arguments.
///
/// - `nested![]` — empty.
/// - `nested![1, 2, 3]` — each literal becomes its own single-element group.
/// - `nested![[1, 2], [3]]` — each bracketed list becomes one group.
#[macro_export]
macro_rules! nested {
    // Empty
    () => {
        $crate::NestedConstructor::new()
    };
    // [_]
    ($($elem:literal),+ $(,)?) => (
        $crate::NestedVec::from_values([$($elem),*])
    );
    // [[_]]
    ($([$($elem:literal),* $(,)?]),+ $(,)?) => (
        {
            let mut nested = $crate::NestedConstructor::new();
            $(
            $crate::NestedPush::push(&mut nested, [$($elem),*]);
            )+
            nested
        }
    );
}
