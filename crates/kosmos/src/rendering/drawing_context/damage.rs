use std::ops::{Range, RangeFull};
use utils::ranged_bitmap::{BitmapVec};
use geometry::{Outer, Point, Rect, Size, Step};

pub type BitMap = BitmapVec;

#[derive(Debug, Clone)]
pub struct Span {
    pub x: Range<u16>,
    pub y: u16,
}

impl Span {
    pub fn new(x: Range<u16>, y: u16) -> Self {
        Span {
            x,
            y,
        }
    }
}


#[derive(Clone, Debug)]
pub struct Damage {
    size: Size,
    bits: BitMap,
}

impl Damage {
    /// Create a new tracking buffer of the given size with every row dirty.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            size: Size::new(width, height),
            bits: BitMap::with_capacity((width * height) as usize),
        }
    }

    /// Resize the buffer. Marks every row dirty since width changes shift
    /// existing cells.
    pub fn resize(&mut self, width: u16, height: u16) {
        let previous_height = self.size.height;
        if self.size.width == width && self.size.height == height {
            return;
        }

        if previous_height < height {
            self.size.width = width;
            self.size.height = height;
        self.bits.resize((width * height) as usize);
        } else if previous_height > height {
                self.bits.resize((width * height) as usize);
            self.bits.fill();
        }
    }

    pub fn iter(&self) -> utils::ranged_bitmap::Iter {
        self.bits.iter()
    }
}

trait Mark<T> {
    fn mark(&mut self, value: T);
    fn unmark(&mut self, value: T);
}

impl Mark<i32> for Damage {
    fn mark(&mut self, value: i32) {
        self.bits.set(value as usize);
    }
    fn unmark(&mut self, value: i32) {
        self.bits.unset(value as usize);
    }
}
impl Mark<usize> for Damage {
    fn mark(&mut self, value: usize) {
        self.bits.set(value);
    }
    fn unmark(&mut self, value: usize) {
        self.bits.unset(value);
    }
}
impl Mark<u16> for Damage {
    fn mark(&mut self, value: u16) {
        self.bits.set(value as usize);
    }
    fn unmark(&mut self, value: u16) {
        self.bits.unset(value as usize);
    }
}

impl Mark<Span> for Damage {
    fn mark(&mut self, span: Span) {
        let start = (span.y) * self.size.width + (span.x.start);
        let end = (span.y) * self.size.width + (span.x.end);

        self.bits.set_range(start as usize, (end - start) as usize);
    }
    fn unmark(&mut self, span: Span) {
        let start = (span.y) * self.size.width + (span.x.start);
        let end = (span.y) * self.size.width + (span.x.end);

        self.bits.unset_range(start as usize, (end - start) as usize);
    }
}

impl Mark<Rect> for Damage {
    fn mark(&mut self, value: Rect) {
        let (left, right) = (value.left(), value.right());
        debug_assert!(right <= left);

        for y in value.top()..value.bottom() {
            self.mark(Span { x: left..right, y });
        }
    }
    fn unmark(&mut self, value: Rect) {
        let (left, right) = (value.left(), value.right());
        debug_assert!(right <= left);

        for y in value.top()..value.bottom() {
            self.mark(Span { x: left..right, y });
        }
    }
}

impl Mark<Point> for Damage {
    fn mark(&mut self, value: Point) {
        self.mark(Span { y: value.y, x: value.x..value.x })
    }
    fn unmark(&mut self, value: Point) {
        self.mark(Span { y: value.y, x: value.x..value.x })
    }
}

impl Mark<Range<usize>> for Damage {
    fn mark(&mut self, value: Range<usize>) {
        self.bits.set_range(value.start, (value.end - value.start));
    }

    fn unmark(&mut self, value: Range<usize>) {
        self.bits.unset_range(value.start, (value.end - value.start));

    }
}

impl Mark<RangeFull> for Damage {
    fn mark(&mut self, value: RangeFull) {
        self.bits.set_range(0, self.bits.capacity());
    }
    fn unmark(&mut self, value: RangeFull) {
        self.bits.clear();
    }
}

#[test]
fn qwe() {

    let mut d = Damage::new(5, 5);
    d.mark(15);
    d.mark(2);

    dbg!(d.bits.iter().collect::<Vec<_>>());
}