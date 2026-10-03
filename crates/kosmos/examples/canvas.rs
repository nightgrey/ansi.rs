//! The kosmos gallery: one flat example exercising the retained-mode
//! surface — `Document`, `Element`, `Stylize`, `Layers` — from building
//! the tree to the painted buffer.
//!
//! It paints into a `Buffer` and prints the human-oriented debug view
//! rather than driving `App`: the wire stage (presenter → encoder) is
//! covered by the SimTerm oracle, and the fullscreen `App` demo returns
//! with the paint-path fix (see ROADMAP.md, "known pre-existing
//! failures").

use ansi::{Color, ModeSetting};
use kosmos::{App, AppOptions};
use std::io;
use std::io::stdout;
use std::thread::sleep;
use std::time::Duration;
use geometry::Rect;
use terminal::ops::TerminalOps;
use terminal::SessionOptions;

fn main() -> io::Result<()> {
    let mut stdout = stdout();
    let size = stdout.size()?;
    let mut app = App::with_canvas(
        stdout,
        AppOptions::default()
            .session(SessionOptions::default()),
    )?;

    let mut ctx = app.ctx();

    ctx.background(Color::Red).fill(Rect::bounds(0, 0, 22, 10), ' ' );

    app.render()?;

    sleep(Duration::from_millis(1000));
    Ok(())
}
