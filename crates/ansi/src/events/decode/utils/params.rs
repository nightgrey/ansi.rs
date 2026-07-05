use derive_more::{Deref, DerefMut, Index, IndexMut};
use tinyvec::ArrayVec;

pub const MAX_PARAMS: usize = 32;

/// A CSI/DCS numeric parameter. `has_more` marks a parameter that is followed
/// by a `:` subparameter (mirrors the reference decoder's `HasMoreFlag`).
///
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    pub value: u16,
    pub none: bool,
    pub subs: bool,
}

impl Param {
    pub const NONE: Self = Self {
        value: 0,
        none: true,
        subs: false,
    };

    /// The parameter's value, or `default` if the parameter was omitted.
    pub fn get_or(self, default: i32) -> i32 {
        if self.none {
            default
        } else {
            self.value as i32
        }
    }
}
impl Default for Param {
    fn default() -> Self {
        Self::NONE
    }
}
pub type Parameters = ArrayVec<[Param; 32]>;

/// A borrowed slice of accumulated parameters.
#[derive(Debug, Clone, Copy)]
pub struct Params<'a>(pub &'a [Param]);

impl Params<'_> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The parameter at `i`, or `default` if it was omitted. `None` when `i`
    /// is out of range.
    pub fn param(&self, i: usize, default: i32) -> Option<i32> {
        self.0.get(i).map(|p| p.get_or(default))
    }
}
