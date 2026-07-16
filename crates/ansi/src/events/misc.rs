use derive_more::From;

#[derive(Copy, Debug)]
#[derive(Clone, PartialEq, Eq, Default)]
/// A color scheme change event.
pub enum ColorScheme {
    #[default]
    Dark,
    Light,
}
