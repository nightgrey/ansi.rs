

#[derive(Debug, Clone)]
#[derive_const(PartialEq, Eq)]
/// A color scheme change event.
pub enum ColorScheme {
    Dark,
    Light,
}
