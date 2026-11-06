//! The kosmos gallery: one flat example exercising the immediate-mode
//! surface — `Paint` and `Painter` — from laying down a rectangle to the
//! bytes on the wire.
//!
//! The retained-mode counterpart is `document.rs`.

use ansi::{Attribute, Color, Key, KeyEventKind, Meta, PartialStyled};
use geometry::{Point, Rect};
use kosmos::{App, AppOptions, Immediate, ViewportMode, mono::*};
use std::io;
use terminal::{find, tty};

fn main() -> io::Result<()> {
    let stdout = tty();

    let mut app = App::new(
        Immediate(|ctx| {
            VStack::new([Styled::new(Padding::new("Hello").with(1))
                .background(Color::Black)
                .foreground(Color::White)])
            .with([Styled::new(()).background(Color::White)])
            .render(ctx)
        }),
        stdout,
        AppOptions::new().viewport(ViewportMode::Inline(None)),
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
