//! Low-level control of the controlling terminal.
//!
//! The crate is organised around four concerns:
//!
//! | Concern | Entry point |
//! |---|---|
//! | **session setup** | [`Session`] — raw mode, alternate screen and reporting modes, restored on drop, on [`Session`] teardown or from the panic hook |
//! | **direct I/O** | [`tty`] — a cheap, lockable handle to the terminal; [`tty_raw`] — an owned handle with no locking; [`fd_ops`] — termios and terminal queries |
//! | **input** | [`events`] — the process-wide [`EventReader`] and the read functions built on it; [`EventListener`] — an owned queue |
//! | **capabilities** | [`Capabilities`] — which features the current terminal supports |
//!
//! A program normally uses one [`Session`] and one [`EventReader`]: the session
//! owns output and terminal state, the reader owns input. They deliberately do
//! not share a handle, so a keystroke and a frame never race for the same
//! descriptor.
//!
//! # Example
//!
//! ```no_run
//! use std::io::Write;
//! use terminal::{Session, SessionOptions, events};
//!
//! # fn main() -> std::io::Result<()> {
//! let mut session = Session::try_new(SessionOptions::default())?;
//! let size = session.try_size()?;
//! write!(session, "terminal is {}x{}\r\n", size.width, size.height)?;
//! session.flush()?;
//!
//! let events = events();
//! // `None` waits without a deadline; `find` returns the first event that
//! // satisfies the predicate and leaves the others queued.
//! events.find(None, |event| {
//!     matches!(event, ansi::Event::Key(key) if key.key == ansi::Key::Char('q'))
//! })?;
//! # Ok(())
//! # }
//! ```
//!
//! # Errors
//!
//! Every fallible operation returns [`std::io::Error`] rather than a crate error
//! type: the failures are syscalls, terminal timeouts and busy resources, and
//! they map onto [`std::io::ErrorKind`] without loss. A cursor query that gets
//! no answer is [`std::io::ErrorKind::TimedOut`]; a second [`Session`] is
//! [`std::io::ErrorKind::ResourceBusy`].

#![feature(ascii_char)]
#![feature(bstr)]
#![feature(const_convert)]
#![feature(const_range)]
#![feature(const_range_bounds)]
#![feature(const_trait_impl)]
#![feature(const_destruct)]
#![feature(generic_const_exprs)]
#![feature(iter_intersperse)]
#![feature(const_ops)]
#![feature(formatting_options)]
#![feature(const_index)]
#![feature(derive_const)]
#![feature(const_clone)]
#![feature(const_default)]
#![feature(const_cmp)]
#![feature(extend_one)]
#![feature(ascii_char_variants)]
#![feature(step_trait)]
#![feature(range_into_bounds)]
#![feature(const_slice_make_iter)]
#![feature(iter_advance_by)]
#![feature(const_iter)]
#![feature(const_result_trait_fn)]
#![feature(const_try)]
#![feature(const_option_ops)]
#![feature(str_internals)]
#![feature(const_closures)]
#![feature(const_array)]
#![feature(array_try_from_fn)]
#![feature(const_result_unwrap_unchecked)]
#![feature(const_heap)]
#![feature(macro_metavar_expr)]
#![feature(try_trait_v2)]
#![feature(try_blocks)]
#![feature(is_ascii_octdigit)]
#![feature(iter_collect_into)]
#![feature(reentrant_lock)]
#![feature(core_io_borrowed_buf)]
#![feature(read_buf)]
#![feature(write_all_vectored)]
#![feature(can_vector)]
#![feature(once_cell_try)]
#![feature(deque_extend_front)]

mod capabilities;
mod events;
mod ops;
pub mod pty;
mod session;
mod teardown;
mod tty;

pub use capabilities::*;
pub use events::*;
pub use ops::*;
pub use session::*;
pub use tty::*;
