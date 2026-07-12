
#[macro_export]
macro_rules! params {
    // Emptyto_owned
    () => {
        {
            $crate::Parameters::empty()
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
            let mut params = $crate::Parameters::empty();
            $(
                params.push([$($elem),*]);
            )+
            params
        }
    );
}
