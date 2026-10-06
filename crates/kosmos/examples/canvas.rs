//! The kosmos gallery: one flat example exercising the retained-mode
//! surface — `Document`, `Element`, `Stylize`, `Layers` — from building
//! the tree to the painted buffer.
//!
//! It paints into a `Buffer` and prints the human-oriented debug view
//! rather than driving `App`: the wire stage (presenter → encoder) is
//! covered by the SimTerm oracle, and the fullscreen `App` demo returns
//! with the paint-path fix (see ROADMAP.md, "known pre-existing
//! failures").

use ansi::Color;
use geometry::Rect;
use kosmos::{App, AppOptions};
use std::io;
use std::io::stdout;
use std::thread::sleep;
use std::time::Duration;
use number::Max;
use terminal::SessionOptions;

fn main() -> io::Result<()> {
    let mut stdout = stdout();
    let mut app = App::new((),
        stdout,
        AppOptions::default(),
    )?;

    let mut ctx = app.ctx();
    ctx.with(|inner| {
        inner.clip(Rect::bounds(0, 0, 20, 10)).background(Color::Red).fill(Rect::MAX)?;

        Ok(())
    }).unwrap();

    app.render()?;

    sleep(Duration::from_millis(1000));
    Ok(())
}
