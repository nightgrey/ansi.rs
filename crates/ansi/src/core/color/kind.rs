use crate::Color;
use derive_more::{Deref, DerefMut, Display, From, Into};

const impl Color {
    pub fn background(self) -> Background {
        Background(self)
    }

    pub fn foreground(self) -> Foreground {
        Foreground(self)
    }

    pub fn underline(self) -> Underline {
        Underline(self)
    }
}

#[derive_const(Eq, Clone, PartialEq)]
#[derive(Copy, Default, Display, Hash, Deref, DerefMut, From, Into)]
#[repr(transparent)]
pub struct Background(pub Color);

#[derive_const(Eq, Clone, PartialEq)]
#[derive(Copy, Default, Display, Hash, Deref, DerefMut, From, Into)]
#[repr(transparent)]
pub struct Foreground(pub Color);

#[derive_const(Eq, Clone, PartialEq)]
#[derive(Copy, Default, Display, Hash, Deref, DerefMut, From, Into)]
#[repr(transparent)]
pub struct Underline(pub Color);
