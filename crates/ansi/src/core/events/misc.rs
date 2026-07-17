use derive_more::From;
use utils::bitflags;

#[derive(Copy, Debug, Clone, PartialEq, Eq, Default)]
/// A color scheme change event.
pub enum ColorScheme {
    #[default]
    Dark,
    Light,
}

bitflags!(pub struct Meta(u16) {
    Shift = 0,
    Ctrl = 1,
    Alt = 2,
    Super = 3,
    Hyper = 4,
    Meta = 5,
    CapsLock = 6,
    NumLock = 7,
    ScrollLock = 8,
    Keypad = 9,
});
