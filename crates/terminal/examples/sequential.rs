//! Opens and drops two sessions back to back in one process, to check that
//! the second session's setup isn't clobbered by a delayed/duplicate
//! cleanup of the first (the bug this file exists to catch).

use std::io::{self, stdout, LineWriter, Write};
use std::thread::sleep;
use std::time::Duration;
use ansi::ModeSetting;
use terminal::{tty, Session, SessionOptions};

fn main() -> io::Result<()> {

    {
        let mut s1 = Session::try_new(SessionOptions::default().mouse_tracking(ModeSetting::Set))?;
        writeln!(s1, "session 1 start")?;
        writeln!(s1, "...")?;
        writeln!(s1, "session 1 end")?;
        sleep(Duration::from_millis(1000));
    }

    let mut s2 = Session::try_new(SessionOptions::default().mouse_tracking(ModeSetting::Set))?;
    writeln!(s2, "session 2 start")?;
    writeln!(s2, "session 2 end")?;
    sleep(Duration::from_millis(1000));
    Ok(())
}
