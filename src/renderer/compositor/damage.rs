use derive_more::{Deref, DerefMut};
use geometry::{Bounded, Size};
use utils::ranged_bitmap::SmallBitmapVec;

#[derive(Clone, Debug, Deref, DerefMut)]
pub struct Damage {
    #[deref]
    #[deref_mut]
    inner: SmallBitmapVec<64>,
    size: Size,
}

impl Damage {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            inner: SmallBitmapVec::with_capacity((width * height) as usize),
            size: Size::new(width, height),
        }
    }

    pub fn resize(&mut self, size: Size) {
        if self.size == size {
            return;
        }

        let previous = self.size;

        if previous.height < size.height {
            self.size = size;
            self.inner.resize((size.area()));
        } else if previous.height > size.height {
            self.inner.resize((size.area()));
            self.inner.set(..);
        }
    }
}

#[test]
fn qwe() {
    let mut d = Damage::new(5, 5);
    d.set(15);
    d.s(2);

    dbg!(d.inner.iter().collect::<Vec<_>>());
}
