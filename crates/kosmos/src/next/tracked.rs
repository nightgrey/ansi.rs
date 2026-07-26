use utils::bitflags;

pub struct Tracked<T> { pub previous: T, pub current: T }

impl<T: Clone + PartialEq> Tracked<T> {
    pub fn get(&self) -> &T { &self.current }
    pub fn set(&mut self, value: T) -> bool {
        if self.current == value { return false }
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current = value;
        true
    }
    pub fn edit(&mut self) -> &mut T { &mut self.current }
    pub fn diff(&self) -> Diff {
        Diff::All
    }
    pub fn delta(&self) -> Option<(&T, &T)> { if self.diff().is_some() { Some((&self.previous, &self.current)) } else { None } }
    pub fn commit(&mut self) { self.previous = self.current.clone() }
}

bitflags! {
    pub struct Diff(u8) {
        Mode     = 1,
        Terminal = 2,
        Size     = 3,
        Origin   = 4,
        Scroll   = 5,
        Content  = 6,
    }
}
