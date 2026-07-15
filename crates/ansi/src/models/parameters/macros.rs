#[macro_export]
macro_rules! params {
    // Emptyto_owned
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
