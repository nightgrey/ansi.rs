//! The kosmos gallery: one flat example exercising the immediate-mode
//! surface — `Paint` and `Painter` — from laying down a rectangle to the
//! bytes on the wire.
//!
//! The retained-mode counterpart is `document.rs`.

use ansi::Color;
use geometry::Rect;
use kosmos::{App, AppOptions, Immediate, Painter, Surface};
use number::Max;
use std::io;
use std::io::stdout;
use std::thread::sleep;
use std::time::Duration;

fn main() -> io::Result<()> {
    let stdout = stdout();

    let mut app = App::new(Immediate(|ctx| {
        ctx.clip(Rect::bounds(0, 0, 20, 10))
            .background(Color::Red)
            .fill(Rect::MAX)?;

        Ok(())
    }), stdout, AppOptions::default())?;
    app.render()?;

    sleep(Duration::from_millis(1000));
    Ok(())
}