//! The `ui/examples/events.rs` demo, rebuilt on `Program`: no stdin
//! thread, no frame cadence, no manual cleanup — events arrive through
//! the listener, frames render only when something changed, and the
//! session restores itself on exit (or panic).

use crate::DocumentProgram;
use ansi::events::{Event, KeyEventKind};
use ansi::{Color, Key, KeyEvent, Kitty, KittyKeyboardProtocol, Meta, ModeSetting};
use kosmos::*;
use std::io;
use itertools::Itertools;
use terminal::{SessionOptions, };

fn main() -> io::Result<()> {
    let mut program = DocumentProgram::inline(
        SessionOptions::default()
            .kitty(Kitty::All)
            .mouse_tracking(ModeSetting::Set)
            .focus_tracking(ModeSetting::Set)
            .bracketed_paste(ModeSetting::Set),
    )?;

    let document = program.runtime().document_mut();

    document.map(document.root_id(), |e| e.background(Color::Rgb(0, 0, 255)).flex_direction(FlexDirection::Column));
    let text = document.insert(Element::Span(format!("Waiting for input... {:?}", Kitty::All)));
    let mut events = Vec::new();

    program.run(|runtime, event| {


        if is_exit(&event) {
            return Tick::Quit;
        }
        if let Event::Key(event) = &event && event.is_down() && event.key == Key::Space {
            events.clear();

        } else {
            events.push(event);
        }


        runtime.document_mut().set(
            text,
            Element::Span(events.iter().map(|e| format!("{e:?}")).intersperse("\n".to_string()).collect::<String>()).background(Color::Rgb(0, 0, 255)),
        );



        Tick::Draw
    })
}

/// Exit on Escape, Ctrl+C, or Ctrl+D.
fn is_exit(event: &Event) -> bool {

    if let Event::Key(event) = event && event.is_down() {
        if event.key == Key::Escape {
            return true;
        }

        if event.meta.contains(Meta::Ctrl) && (event.key == Key::Char('c') || event.key == Key::Char('d')) {
            return true;
        }
    }

    false
}
