use std::borrow::{Borrow, BorrowMut};
use derive_more::{Deref, DerefMut};
use std::ops::{Index, IndexMut};
use std::slice::SliceIndex;
use utils::{NestedIndex, NestedIndexMut};
use crate::models::parameters::param::Param;
#[derive(PartialEq, Eq, Deref, DerefMut)]
#[repr(transparent)]
struct Group([Param]);

const impl Group {
    pub fn new(values: &[Param]) -> &Self {
        unsafe { &*(values as *const [Param] as *const Self) }
    }

    pub fn as_values(&self) -> &[u16] {
        unsafe { &*(&self.0 as *const [Param] as *const [u16]) }
    }

    pub fn as_values_mut(&mut self) -> &mut [u16] {
        unsafe { &mut *(&mut self.0 as *mut [Param] as *mut [u16]) }
    }

    pub fn as_params(&self) -> &[Param] {
        &self.0
    }

    pub fn as_params_mut(&mut self) -> &mut [Param] {
        &mut self.0
    }
}

const impl<I> Index<I> for &mut Group where I: [const] SliceIndex<[u16]> {
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        self.as_values().index(index)
    }
}
const impl<I> IndexMut<I> for &mut Group where I: [const] SliceIndex<[u16]> {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        self.as_values_mut().index_mut(index)
    }
}

const impl AsRef<[u16]> for &mut Group {
    #[inline]
    fn as_ref(&self) -> &[u16] {
        self.as_values()
    }
}
const impl AsMut<[u16]> for &mut Group {
    #[inline]
    fn as_mut(&mut self) -> &mut [u16] {
        self.as_values_mut()
    }
}

const impl Borrow<[u16]> for &mut Group {
    #[inline]
    fn borrow(&self) -> &[u16] {
        self.as_values()
    }
}

const impl BorrowMut<[u16]> for &mut Group {
    #[inline]
    fn borrow_mut(&mut self) -> &mut [u16] {
        self.as_values_mut()
    }
}
