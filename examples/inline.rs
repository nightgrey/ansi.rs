//! The kosmos gallery: one flat example exercising the immediate-mode
//! surface — `Paint` and `Painter` — from laying down a rectangle to the
//! bytes on the wire.
//!
//! The retained-mode counterpart is `document.rs`.

use ansi::{Color, Key, KeyEventKind, Meta, PartialStyled};
use kosmos::{mono::*, Compositor, CompositorOptions, Painter, ViewportMode, CompositorError};
use std::io;
use std::process::exit;
use terminal::{events, tty};

fn main() -> io::Result<()> {
    let stdout = tty();

    let mut app = Compositor::new(
        stdout,
        CompositorOptions::new().viewport(ViewportMode::Inline(None)),
    )?;

    let mono = VStack::new([Styled::new(Padding::new("Hello").with(1))
        .background(Color::Black)
        .foreground(Color::White)])
    .with([Styled::new(()).background(Color::White)]);
    // app.try_draw(|mut frame| mono.paint(&mut Painter::new(frame.surface())))?;
    app.try_draw(|mut frame| -> Result<_, CompositorError> {
        // mono.paint(&mut Painter::new(frame.surface()))
        todo!()
    })?;
    wait_for_ctrl_c()
}

fn wait_for_ctrl_c() -> io::Result<()> {
    // `None` waits without a deadline: the thread sleeps until the matching
    // event arrives, so an idle terminal costs no CPU and no wake-ups.
    // A dead input source reports an error here instead of spinning.
    loop {
        if let Some(_) = events().poll(None, |event| {
            event.key().is_some_and(|key| {
                key.kind == KeyEventKind::Down
                    && key.key == Key::Char('c')
                    && key.meta.contains(Meta::Ctrl)
            })
        })? {
            exit(0);
        }
    }

    Ok(())
}
