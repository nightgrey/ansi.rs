//! Enters a session, prints its size, waits for `q`, exits — cleanly, or via
//! panic when `SESSION_PANIC=1` (to watch the panic hook restore the terminal).

use ansi::{Event, Key};
use std::io::{self, Write, stdout};
use terminal::{FdOps, events, poll, wait};
use terminal::{Session, SessionOptions};

fn main() -> io::Result<()> {
    let mut terminal = Session::try_new(SessionOptions::default())?;

    let size = terminal.try_size()?;
    terminal.write(format!("xxx\nsession up: {}x{}\r\n", size.width, size.height).as_bytes())?;
    terminal.flush()?;

    // Blocking wait: the thread sleeps until `q`, so an idle terminal costs
    // nothing. `try_read` in a loop, by contrast, would spin.
    wait(
        None,
        |event| matches!(event, Event::Key(key) if key.key == Key::Char('q')),
    )?;

    if std::env::var_os("SESSION_PANIC").is_some() {
        panic!("boom — the hook should restore the screen before this prints");
    }
    Ok(())
}
