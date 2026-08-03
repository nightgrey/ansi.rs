use ansi::Style;
use derive_more::{Deref, DerefMut};
use thiserror::Error;
use geometry::Point;
use crate::DrawingContextError;

#[derive(Debug, Error)]
pub enum Error {
    /// A layer's `paint` failed.
    #[error(transparent)]
    Draw(#[from] DrawingContextError),

    /// The encoder could not reach the terminal.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// What we believe the terminal's cursor currently is.
///
/// `point: None` means *unknown* — the belief was invalidated (a resize, a
/// mode switch, the first frame) and the next move must address absolutely
/// rather than plan relative to a stale position.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
pub struct CursorState {
    #[deref]
    #[deref_mut]
    pub point: Option<Point>,
    pub style: Style,
}

impl CursorState {
    pub fn move_to(&mut self, to: Point) {
        self.point = Some(to);
    }

    /// Forgets the position *and* the pen. Everything must be re-stated.
    pub fn clear(&mut self) {
        self.point = None;
        self.style = Style::None;
    }
}

/// Layout policy. The only thing [`Geometry`](super::Geometry) branches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The viewport is the terminal.
    #[default]
    Fullscreen,
    /// A region at the prompt whose height follows the content.
    ///
    /// This is a **cap**, not a height — the solved height is
    /// `content.min(max).min(terminal)`.
    Inline { max: u16 },
}

impl Mode {
    #[inline]
    pub const fn is_inline(self) -> bool {
        matches!(self, Self::Inline { .. })
    }

    #[inline]
    pub const fn is_fullscreen(self) -> bool {
        matches!(self, Self::Fullscreen)
    }
}

/// How the encoder turns viewport coordinates into terminal addresses.
///
/// This is the second — and only other — place `Policy` is consulted (see
/// README §9). Named rather than an `if mode == Inline` scattered through
/// the emit path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// Viewport coordinates *are* screen coordinates.
    #[default]
    Absolute,
    /// Viewport coordinates are relative to a known screen origin.
    Origin(Point),
}

impl Anchor {
    /// Lifts a viewport-local point into screen coordinates.
    #[must_use]
    pub fn resolve(self, point: Point) -> Point {
        match self {
            Self::Absolute => point,
            Self::Origin(origin) => Point::new(
                origin.x.saturating_add(point.x),
                origin.y.saturating_add(point.y),
            ),
        }
    }
}
