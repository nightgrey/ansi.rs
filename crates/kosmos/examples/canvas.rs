//! The kosmos gallery: one flat example exercising the retained-mode
//! surface — `Document`, `Element`, `Stylize`, `Layers` — from building
//! the tree to the painted buffer.
//!
//! It paints into a `Buffer` and prints the human-oriented debug view
//! rather than driving `App`: the wire stage (presenter → encoder) is
//! covered by the SimTerm oracle, and the fullscreen `App` demo returns
//! with the paint-path fix (see ROADMAP.md, "known pre-existing
//! failures").

use ansi::{escape, Color, ModeSetting, Style, Write, Styled};
use geometry::{Bounded, Rect, Size};
use kosmos::{App, AppOptions, Arena, Border, BufferSurface, Canvas, Document, Element, Encoder, ScreenContext, Screen, Layer, Mode, RenderSource, Renderer, Space, Spacing, Stylize, Buffer, Cell};
use std::io;
use std::io::stdout;
use std::thread::sleep;
use std::time::Duration;
use terminal::ops::TerminalOps;
use terminal::SessionOptions;
use tree::At;

fn main() -> io::Result<()> {
    let mut stdout = stdout();
    let size = stdout.size()?;
    let mut canvas = Canvas::new(size.width, size.height);
    let mut app = App::new(
        canvas,
        stdout,
        AppOptions::default()
            .session(SessionOptions::default().alternate_screen(ModeSetting::Reset)),
    )?;

    let source = app.source_mut();


    app.render()?;

    sleep(Duration::from_millis(1000));
    Ok(())
}
