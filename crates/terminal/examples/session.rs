//! Enters a session, prints its size, exits — cleanly, or via panic when
//! `SESSION_PANIC=1` (to watch the panic hook restore the terminal).

use std::io::{self, Write};
use terminal::Terminal;

fn main() -> io::Result<()> {
    let mut terminal = Terminal::options()
        .mouse(true)
        .focus(true)
        .bracketed_paste(true)
        .enter()?;

    let size = terminal.size()?;
    write!(terminal, "session up: {}x{}\r\n", size.width, size.height)?;
    terminal.flush()?;

    if std::env::var_os("SESSION_PANIC").is_some() {
        panic!("boom — the hook should restore the screen before this prints");
    }
    Ok(())
}
