mod from_str;
mod param;
mod parameterized;
mod parameters;
mod parameters_accumulator;
mod parameters_array;
mod params;

pub use from_str::*;
pub use param::*;
pub use parameterized::*;
pub use parameters::*;
pub use parameters_accumulator::*;
pub use parameters_array::*;
pub use params::*;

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
