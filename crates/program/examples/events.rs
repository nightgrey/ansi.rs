//! The `ui/examples/events.rs` demo, rebuilt on `Program`: no stdin
//! thread, no frame cadence, no manual cleanup — events arrive through
//! the listener, frames render only when something changed, and the
//! session restores itself on exit (or panic).

use ansi::events::{Event, KeyKind};
use ansi::{Color, Key, Meta};
use program::{DocumentProgram, Flow};
use std::io;
use terminal::SessionOptions;
use ui::*;

fn main() -> io::Result<()> {
    let mut program = DocumentProgram::new(
        SessionOptions::default()
            .alternate_screen(true)
            .mouse_tracking(true)
            .focus_tracking(true)
            .bracketed_paste(true),
    )?;

    let document = program.runtime().document_mut();
    document.map(document.root_id(), |mut div| {
        div.flex()
            .flex_col()
            .items_center()
            .justify_center()
            .color(Color::White)
    });
    let text = document.insert(Element::Span("Waiting for input..."));

    program.run(|runtime, event| {
        if is_exit(&event) {
            return Flow::Quit;
        }
        runtime.document_mut().set(
            text,
            Element::Span(format!("{event:?}")).background(Color::Rgb(0, 0, 255)),
        );
        Flow::Draw
    })
}

/// Exit on Escape, Ctrl+C, or Ctrl+D.
fn is_exit(event: &Event) -> bool {
    match event {
        Event::Key(k) if k.kind == KeyKind::Down => match &k.code {
            Key::Escape => true,
            Key::Char('c') if k.meta.contains(Meta::Ctrl) => true,
            Key::Char('d') if k.meta.contains(Meta::Ctrl) => true,
            _ => false,
        },
        _ => false,
    }
}
