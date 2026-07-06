//! Opens and drops two sessions back to back in one process, to check that
//! the second session's setup isn't clobbered by a delayed/duplicate
//! cleanup of the first (the bug this file exists to catch).

use std::io::{self, Write};
use terminal::{SessionOptions, TerminalSession};

fn main() -> io::Result<()> {
    {
        let mut t = TerminalSession::new(SessionOptions::default().mouse_tracking(true))?;
        write!(t, "one\r\n")?;
        t.flush()?;
    }
    let mut t = TerminalSession::new(SessionOptions::default().focus_tracking(true))?;
    write!(t, "two\r\n")?;
    t.flush()?;
    Ok(())
}
