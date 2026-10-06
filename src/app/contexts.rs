use crate::{Diff, Screen};
use std::ops::Deref;
use utils::Delta;

#[derive(Debug)]
pub struct ScreenContext<'a> {
    screen: &'a Screen,
    diff: Diff,
}
impl<'a> ScreenContext<'a> {
    pub fn new(screen: &'a Delta<Screen>) -> Self {
        Self {
            screen,
            diff: screen.diff(),
        }
    }

    pub fn is_invalid(&self) -> bool {
        self.diff.intersects(Diff::Mode | Diff::Size)
    }

    pub fn diff(&self, diff: Diff) -> bool {
        self.diff.intersects(diff)
    }
}

impl Deref for ScreenContext<'_> {
    type Target = Screen;
    fn deref(&self) -> &Self::Target {
        self.screen
    }
}

impl<'a> From<&'a Screen> for ScreenContext<'a> {
    fn from(value: &'a Screen) -> Self {
        Self {
            screen: value,
            diff: Diff::None,
        }
    }
}
impl<'a> From<&'a Delta<Screen>> for ScreenContext<'a> {
    fn from(value: &'a Delta<Screen>) -> Self {
        Self {
            screen: value,
            diff: value.diff(),
        }
    }
}
impl<'a> From<&'a mut Delta<Screen>> for ScreenContext<'a> {
    fn from(value: &'a mut Delta<Screen>) -> Self {
        Self {
            screen: value,
            diff: value.diff(),
        }
    }
}
