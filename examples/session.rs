//! Enters a session, prints its size, waits for `q`, exits — cleanly, or via
//! panic when `SESSION_PANIC=1` (to watch the panic hook restore the terminal).

use ansi::{Event, Key};
use std::io::{self, Write};
use terminal::FdOps;
use terminal::events;
use terminal::{Session, SessionOptions};

fn main() -> io::Result<()> {
    let mut terminal = Session::try_new(SessionOptions::default())?;

    let size = terminal.try_size()?;
    write!(terminal, "session up: {}x{}\r\n", size.width, size.height)?;

    terminal.flush()?;

    let events = events();
    // Blocking wait: the thread sleeps until `q`, so an idle terminal costs
    // nothing. `try_read` in a loop, by contrast, would spin.
    events.find(
        None,
        |event| matches!(event, Event::Key(key) if key.key == Key::Char('q')),
    )?;

    if std::env::var_os("SESSION_PANIC").is_some() {
        panic!("boom — the hook should restore the screen before this prints");
    }
    Ok(())
}
