//! The `ui/examples/events.rs` demo, rebuilt on `Program`: no stdin
//! thread, no frame cadence, no manual cleanup — events arrive through
//! the listener, frames render only when something changed, and the
//! session restores itself on exit (or panic).

use crate::DocumentProgram;
use ansi::events::{Event, KeyEventKind};
use ansi::{Color, Key, Meta};
use kosmos::*;
use std::io;
use terminal::SessionOptions;

fn main() -> io::Result<()> {
    let mut program = DocumentProgram::new(
        SessionOptions::default()
            .alternate_screen(true)
            .mouse_tracking(true)
            .focus_tracking(true)
            .bracketed_paste(true),
    )?;

    let document = program.runtime().document_mut();

    document.map(document.root(), |e| e.background(Color::Rgb(0, 0, 255)).flex_direction(FlexDirection::Column));
    let text = document.insert(Element::Span("Waiting for input..."));

    program.run(|runtime, event| {
        if is_exit(&event) {
            return Tick::Quit;
        }

        runtime.document_mut().set(
            text,
            Element::Span(format!("{event:?}")).background(Color::Rgb(0, 0, 255)),
        );
        Tick::Draw
    })
}

/// Exit on Escape, Ctrl+C, or Ctrl+D.
fn is_exit(event: &Event) -> bool {
    match event {
        Event::Key(k) if k.kind == KeyEventKind::Down => match &k.key {
            Key::Escape => true,
            Key::Char('c') if k.meta.contains(Meta::Ctrl) => true,
            Key::Char('d') if k.meta.contains(Meta::Ctrl) => true,
            _ => false,
        },
        _ => false,
    }
}
