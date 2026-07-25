use geometry::{Point, Rect};
use terminal::SessionOptions;
use geometry::Size;

enum Viewport {
    /// A fullscreen viewport.
    Fullscreen,
    /// A scrollable inline viewport.
    Inline(u16)
}

struct Options {
    viewport: Viewport,
    session: SessionOptions,
}

/// The last known state of the terminal.
struct LastState {
    viewport: Size,
    cursor: Point,
}

struct State {
    viewport: Size,
    content: Size,
    invalidated: bool,
}
