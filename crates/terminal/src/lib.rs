//! Low-level control of the controlling terminal.
//!
//! The crate is organised around three concerns:
//!
//! - **Session setup** — [`Session`] puts the terminal into the right state
//!   (raw mode, alternate screen, cursor and reporting modes) and restores the
//!   previous state on drop, on an explicit [`Session::teardown`], or on panic.
//! - **Direct I/O** — [`tty`] hands out a lockable, unbuffered handle to the
//!   controlling terminal; [`tty_raw`] returns an owned handle that needs no
//!   locking.
//! - **Input** — [`EventListener`] decodes terminal bytes and `SIGWINCH` into
//!   [`ansi::Event`]s; [`events`] exposes a single process-wide listener.
//!   [`Capabilities`] reports which features the current terminal supports.
//!
//! # Example
//!
//! ```no_run
//! use std::io::Write;
//! use terminal::{Session, SessionOptions};
//!
//! # fn main() -> std::io::Result<()> {
//! let mut session = Session::try_new(SessionOptions::default())?;
//! let size = session.size()?;
//! write!(session, "terminal is {}x{}\r\n", size.width, size.height)?;
//! session.flush()?;
//! # Ok(())
//! # }
//! ```

#![feature(read_buf)]
#![feature(can_vector)]
#![feature(core_io_borrowed_buf)]
#![feature(reentrant_lock)]
#![feature(write_all_vectored)]

pub mod events;
pub mod ops;

mod capabilities;
mod event_listener;
mod session;
mod teardown;
mod tty;

pub use capabilities::*;
pub use event_listener::*;
pub use session::*;
pub use teardown::*;
pub use tty::*;
