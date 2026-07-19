//! Enters a session, prints its size, exits — cleanly, or via panic when
//! `SESSION_PANIC=1` (to watch the panic hook restore the terminal).

use std::io::{self, Write};
use ansi::{Event, Key, KeyEvent, KeyEventKind, Meta};
use terminal::{Events, Session, SessionOptions};

fn main() -> io::Result<()> {
    let mut terminal = Session::try_new(
        SessionOptions::default()
    )?;

    let size = terminal.size()?;
    write!(terminal, "session up: {}x{}\r\n", size.width, size.height)?;

    terminal.flush()?;

    let mut listener = Events::new()?;

    let mut quit = false;
    while !quit {
        if let Ok(event) = listener.read() {
            match event {
                Event::Key(event) => {
                    if event.key == Key::Char('q') {
                        quit = true;
                        dbg!("quit");
                    }
                },
                _ => {}

            }
            dbg!("event");
        } else {
            dbg!("no event");
        }
    }


    if std::env::var_os("SESSION_PANIC").is_some() {
        panic!("boom — the hook should restore the screen before this prints");
    }
    Ok(())
}
