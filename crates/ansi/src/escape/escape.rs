use std::fmt::Display;

/// Something that can be written to a terminal as a control sequence.
///
/// Implemented by every escape type in this crate (cursor moves, SGR, …).
/// See also [`Write`] for the writer side.
pub const trait Escape {
    /// Escapes this value into `w` as its raw byte sequence.
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()>;
}
impl<E: Escape> Escape for &E {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(*self, w)
    }
}
/// A writer of [`Escape`]s, e.g. anything implementing [`std::io::Write`].
///
/// This is the writer half of [`Escape`]: `write_escape` converts an
/// [`Escape`] into bytes and writes them. Blanket-implemented over all
/// [`std::io::Write`] writers.
pub const trait Write {
    /// Writes the escaped byte sequence of `escape` to this writer.
    fn write_escape(&mut self, escape: impl Escape) -> std::io::Result<()>;
}

/// The [`fmt`](std::fmt) counterpart of [`Write`]: writes escaped control
/// sequences into a [`std::fmt::Write`] writer, e.g. via `write!`.
/// Blanket-implemented over all [`std::fmt::Write`] writers.
pub const trait Fmt {
    /// Writes the escaped byte sequence of `escape` to this writer.
    fn write_escape(&mut self, escape: impl Escape) -> std::fmt::Result;
}

impl Escape for &[u8] {
    #[inline]
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        w.write_all(self.as_ref())
    }
}

impl<W: std::io::Write> Write for W {
    #[inline]
    fn write_escape(&mut self, escape: impl Escape) -> std::io::Result<()> {
        escape.escape(self)
    }
}

impl<W: std::fmt::Write> Fmt for W {
    #[inline]
    fn write_escape(&mut self, escape: impl Escape) -> std::fmt::Result {
        use std::io::Cursor;

        // Create a shim which translates a `io::Write` to a `fmt::Write` and saves off
        // I/O errors, instead of discarding them.
        struct Adapter<'a, Inner: std::fmt::Write + 'a> {
            inner: &'a mut Inner,
            error: std::fmt::Result,
        }
        impl<Inner: std::fmt::Write> Write for Adapter<'_, Inner> {
            fn write_escape(&mut self, escape: impl Escape) -> std::io::Result<()> {
                let mut buf = Vec::<u8>::new();
                let mut cursor = Cursor::new(&mut buf);

                escape.escape(&mut cursor)?;

                unsafe {
                    self.inner
                        .write_str(&String::from_utf8_unchecked(buf))
                        .map_err(|_| std::io::Error::other("Failed to write string"))?;
                }
                Ok(())
            }
        }

        let mut adapter = Adapter {
            inner: self,
            error: Ok(()),
        };

        match Write::write_escape(&mut adapter, escape) {
            Ok(()) => Ok(()),
            Err(..) => {
                // Check whether the error came from the underlying `Write`.
                if adapter.error.is_err() {
                    adapter.error
                } else {
                    // This shouldn't happen: the underlying stream did not error,
                    // but somehow the formatter still errored?
                    panic!(
                        "a formatting trait implementation returned an error when the underlying stream did not"
                    );
                }
            }
        }
    }
}

/// Writes escaped content to a writer, handling multiple arguments with short-circuit error handling.
///
/// The writer must implement the crate's [`Write`](crate::Write) trait
/// (blanket-implemented over all [`std::io::Write`] writers). The macro
/// returns an [`std::io::Result`].
///
/// # Examples
///
/// ```
/// use ansi::{Escape, CursorUp, CursorDown, CursorForward};
///
/// fn main() -> std::io::Result<()> {
///     use ansi::escape;
///
///     let mut w = Vec::new();
///     escape!(&mut w, CursorUp(1), CursorDown(1), CursorForward(1))?;
///
///     assert_eq!(w, b"\x1B[A\x1B[B\x1B[C");
///     Ok(())
/// }
/// ```
///
/// # Arguments
///
/// * `$dst` - A mutable reference to any type implementing [`std::io::Write`]. The destination
///   where escaped content will be written.
/// * `$arg` - One or more expressions to be escaped and written. Each argument is
///   processed in order and must implement [`Escape`](crate::Escape).
///
/// # Returns
///
/// Returns `std::io::Result<()>` which is:
/// - `Ok(())` if all arguments were successfully written
/// - `Err(e)` if any write operation fails, with subsequent arguments not processed
///
/// # Performance Notes
///
/// - Arguments are evaluated left to right
/// - Processing stops immediately upon the first error (short-circuit evaluation)
/// - No intermediate allocations are required; output is written directly
#[macro_export]
macro_rules! escape {
    ($dst:expr, $arg: expr) => {
        $crate::Write::write_escape(std::io::Write::by_ref($dst), $arg)
    };
    ($dst:expr, $first: expr, $($args:expr),* $(,)?) => {{
        let mut result: std::io::Result<()> = $crate::Write::write_escape(std::io::Write::by_ref($dst), $first);
        $(
                if result.is_ok() {
                  result = $crate::Write::write_escape(std::io::Write::by_ref($dst), $args);
                }
        )*
        result
    }};
}
