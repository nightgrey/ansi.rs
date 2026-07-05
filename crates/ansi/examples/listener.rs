//! Prints every decoded [`Event`] until `q` or Ctrl+C. Drive it from a
//! terminal (arrow keys, resize the window) to watch the decoder work.

use ansi::events::{Event, KeyKind, Listener};
use ansi::{Code, Meta};
use std::io;

fn main() -> io::Result<()> {
    let mut listener = Listener::new()?;
    println!("listening — press q or Ctrl+C to quit\r");

    loop {
        let event = listener.read()?;
        println!("{event:?}");

        if let Event::Key(k) = &event
            && k.kind == KeyKind::Down
            && matches!(
                (&k.code, k.meta),
                (Code::Char('q'), Meta::None) | (Code::Char('c'), Meta::Ctrl)
            )
        {
            return Ok(());
        }
    }
}
