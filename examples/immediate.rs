//! The kosmos gallery: one flat example exercising the immediate-mode
//! surface — `Paint` and `Painter` — from laying down a rectangle to the
//! bytes on the wire.
//!
//! The retained-mode counterpart is `document.rs`.

use ansi::{Color, Key, KeyEventKind, Meta};
use geometry::Rect;
use kosmos::{App, AppOptions, Immediate, ViewportMode};
use number::Max;
use std::io;
use std::io::stdout;
use terminal::find;

fn main() -> io::Result<()> {
    let stdout = stdout();

    let mut app = App::new(
        Immediate(|ctx| {
            ctx.clip(Rect::new(0, 0, 20, 10))
                .background(Color::Red)
                .fill(Rect::MAX)?;

            Ok(())
        }),
        stdout,
        AppOptions::empty().viewport(ViewportMode::Inline(None)),
    )?;
    app.render()?;

    wait_for_ctrl_c()
}

/// Blocks until Ctrl+C, ignoring every other event.
fn wait_for_ctrl_c() -> io::Result<()> {
    // `None` waits without a deadline: the thread sleeps until the matching
    // event arrives, so an idle terminal costs no CPU and no wake-ups.
    // A dead input source reports an error here instead of spinning.
    find(None, |event| {
        event.key().is_some_and(|key| {
            key.kind == KeyEventKind::Down
                && key.key == Key::Char('c')
                && key.meta.contains(Meta::Ctrl)
        })
    })?;

    Ok(())
}
