//! Opens and drops two sessions back to back in one process, to check that
//! the second session's setup isn't clobbered by a delayed/duplicate
//! cleanup of the first (the bug this file exists to catch).

use std::io::{self, Write};
use std::thread::sleep;
use std::time::Duration;
use terminal::{tty, Session, SessionOptions};

fn main() -> io::Result<()> {
    let mut tty = tty().lock();

    {
        let mut s1 = Session::try_new(SessionOptions::default().mouse_tracking(true))?;
        write!(tty, "session 1 start\n")?;
        write!(tty, "...\n")?;

        write!(tty, "session 1 end\n")?;
        sleep(Duration::from_millis(1000));
        tty.flush()?;
    }

    let mut s2 = Session::try_new(SessionOptions::default().mouse_tracking(true))?;
    write!(tty, "session 2 start\r\n")?;
    tty.flush()?;
    write!(tty, "session 2 end\r\n")?;
    sleep(Duration::from_millis(1000));
    tty.flush()?;
    Ok(())
}
