//! Prints every decoded [`Event`] until `q` or Ctrl+C. Drive it from a
//! terminal (arrow keys, resize the window) to watch the decoder work.

use ansi::events::{Event, EventListener, KeyEventKind};
use ansi::{Key, Meta};
use std::io;

fn main() -> io::Result<()> {
    let mut listener = EventListener::new()?;
    println!("listening — press q or Ctrl+C to quit\r");

    loop {
        let event = listener.read()?;
        println!("{event:?}");

        if let Event::Key(k) = &event
            && k.kind == KeyEventKind::Down
            && matches!(
                (&k.code, k.meta),
                (Key::Char('q'), Meta::None) | (Key::Char('c'), Meta::Ctrl)
            )
        {
            return Ok(());
        }
    }
}
