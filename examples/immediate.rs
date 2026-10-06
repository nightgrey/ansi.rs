//! The kosmos gallery: one flat example exercising the immediate-mode
//! surface — `Paint` and `Painter` — from laying down a rectangle to the
//! bytes on the wire.
//!
//! The retained-mode counterpart is `document.rs`.

use ansi::{Color, Event, Key, KeyEventKind, Meta};
use geometry::Rect;
use kosmos::{App, AppOptions, Immediate, Painter, Surface};
use number::Max;
use std::io;
use std::io::stdout;
use terminal::events::event;

fn main() -> io::Result<()> {
    let stdout = stdout();

    let mut app = App::new(Immediate(|ctx| {
        ctx.clip(Rect::bounds(0, 0, 20, 10))
            .background(Color::Red)
            .fill(Rect::MAX)?;

        Ok(())
    }), stdout, AppOptions::default())?;
    app.render()?;

    wait_for_ctrl_c()
}

/// Blocks until Ctrl+C, ignoring every other event.
fn wait_for_ctrl_c() -> io::Result<()> {
    loop {
        if let Event::Key(key) = event()?
            && key.kind == KeyEventKind::Down
            && key.key == Key::Char('c')
            && key.meta.contains(Meta::Ctrl)
        {
            return Ok(());
        }
    }
}
