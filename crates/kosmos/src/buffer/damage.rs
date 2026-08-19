use geometry::{Outer, Point, Rect};
use std::ops::{Range, RangeFull};
use utils::ranged_bitmap::BitmapVec;

#[derive(Clone, Debug)]
pub struct Damage {
    inner: BitmapVec,
    width: u16,
    height: u16,
}

impl Damage {
    /// Create a new tracking buffer of the given size with every row dirty.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            inner: BitmapVec::with_capacity((width * height) as usize),
        }
    }

    /// Resize the buffer. Marks every row dirty since width changes shift
    /// existing cells.
    pub fn resize(&mut self, width: u16, height: u16) {
        let previous_height = self.height;
        if self.width == width && self.height == height {
            return;
        }

        if previous_height < height {
            self.width = width;
            self.height = height;
            self.inner.resize((width * height) as usize);
        } else if previous_height > height {
            self.inner.resize((width * height) as usize);
            self.inner.set(..);
        }
    }

    pub fn iter(&self) -> utils::ranged_bitmap::Iter<'_> {
        self.inner.iter()
    }
}

trait DamageIndex<T> {
    fn mark(&mut self, value: T);
    fn unmark(&mut self, value: T);
}

impl DamageIndex<i32> for Damage {
    fn mark(&mut self, value: i32) {
        self.inner.set(value as usize);
    }
    fn unmark(&mut self, value: i32) {
        self.inner.unset(value as usize);
    }
}
impl DamageIndex<usize> for Damage {
    fn mark(&mut self, value: usize) {
        self.inner.set(value);
    }
    fn unmark(&mut self, value: usize) {
        self.inner.unset(value);
    }
}
impl DamageIndex<u16> for Damage {
    fn mark(&mut self, value: u16) {
        self.inner.set(value as usize);
    }
    fn unmark(&mut self, value: u16) {
        self.inner.unset(value as usize);
    }
}

impl DamageIndex<(Range<u16>, u16)> for Damage {
    fn mark(&mut self, span: (Range<u16>, u16)) {
        let (x, y) = span;
        let start = (y) * self.width + (x.start);
        let end = (y) * self.width + (x.end);

        self.inner.set(start as usize..end as usize);
    }
    fn unmark(&mut self, span: (Range<u16>, u16)) {
        let (x, y) = span;

        let start = (y) * self.width + (x.start);
        let end = (y) * self.width + (x.end);

        self.inner.unset(start as usize..end as usize)
    }
}

impl DamageIndex<Rect> for Damage {
    fn mark(&mut self, value: Rect) {
        let x = value.range_x();
        let y = value.range_y();
        for i in y {
            self.mark((x.start..x.end, i));
        }
    }
    fn unmark(&mut self, value: Rect) {
        let (left, right) = (value.left(), value.right());
        debug_assert!(right <= left);

        for y in value.top()..value.bottom() {
            self.mark((left..right, y));
        }
    }
}

impl DamageIndex<Point> for Damage {
    fn mark(&mut self, value: Point) {
        self.inner.set((value.y * self.width + value.x) as usize);
    }
    fn unmark(&mut self, value: Point) {
        self.inner.unset((value.y * self.width + value.x) as usize);
    }
}

impl DamageIndex<Range<usize>> for Damage {
    fn mark(&mut self, value: Range<usize>) {
        self.inner.set(value);
    }

    fn unmark(&mut self, value: Range<usize>) {
        self.inner.unset(value);
    }
}

impl DamageIndex<RangeFull> for Damage {
    fn mark(&mut self, _value: RangeFull) {
        self.inner.set(..);
    }
    fn unmark(&mut self, _value: RangeFull) {
        self.inner.clear();
    }
}

#[test]
fn qwe() {
    let mut d = Damage::new(5, 5);
    d.mark(15);
    d.mark(2);

    dbg!(d.inner.iter().collect::<Vec<_>>());
}
