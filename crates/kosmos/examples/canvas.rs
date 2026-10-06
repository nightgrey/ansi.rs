//! The kosmos gallery: one flat example exercising the immediate-mode
//! surface — `Paint` and `Painter` — from laying down a rectangle to the
//! bytes on the wire.
//!
//! The retained-mode counterpart is `document.rs`.

use ansi::Color;
use geometry::Rect;
use kosmos::{App, AppOptions, Paint, Painter, Surface};
use number::Max;
use std::io;
use std::io::stdout;
use std::thread::sleep;
use std::time::Duration;

fn main() -> io::Result<()> {
    let stdout = stdout();

    let content = Paint(|ctx: &mut Painter<&mut Surface<'_>>| {
        ctx.clip(Rect::bounds(0, 0, 20, 10))
            .background(Color::Red)
            .fill(Rect::MAX)?;

        Ok(())
    });

    let mut app = App::new(content, stdout, AppOptions::default())?;
    app.render()?;

    sleep(Duration::from_millis(1000));
    Ok(())
}