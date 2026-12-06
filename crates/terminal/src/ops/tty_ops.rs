use std::io;
use std::io::ErrorKind;
use std::time::Duration;

use crate::events;
use ansi::{Parameterized, Prefix, Write};
use geometry::Point;
use utils::Timeout;

/// How long [`TtyOps::try_cursor_position`] waits for the terminal to answer.
pub const CURSOR_POSITION_TIMEOUT: Duration = Duration::from_millis(100);

/// Whether `event` is the terminal's answer to a cursor position request.
///
/// The DECXCPR reply is `CSI ? row ; column R`; a terminal that only implements
/// plain CPR answers `CSI row ; column R`. Both have exactly two parameters:
/// `CSI R` with none is the F3 key, and a longer sequence ending in `R` is some
/// other report, so neither is an answer.
fn is_cursor_position_report(event: &ansi::Event) -> bool {
    event.csi_sequence().is_some_and(|csi| {
        let prefix = csi.prefix;

        (prefix == Prefix::None || prefix == Prefix::QuestionMark)
            && (csi.params.len() == 2 || csi.params.len() == 3)
            && csi.intermediates.is_empty()
            && csi.final_char == 'R'
    })
}

/// Queries that need an answer from the terminal.
///
/// Blanket-implemented for every [`io::Write`], because a query is a write
/// followed by a read of the shared event queue.
///
/// The reply is read through the process-wide listener
/// ([`events`](crate::events::handler)), so a query shares the input queue with
/// the application: any event that arrives before the reply is left queued and
/// is returned by the next read. A query never blocks on the queue lock — if
/// another thread is reading, it reports "no answer" instead of deadlocking
/// against it.
pub trait TtyOps {
    /// Asks the terminal for the cursor position, waiting up to
    /// [`CURSOR_POSITION_TIMEOUT`].
    ///
    /// The reply is zero-based: `CSI 1;1R` (the top-left cell) is
    /// `Point::new(0, 0)`.
    ///
    /// # Errors
    ///
    /// Returns [`io::ErrorKind::TimedOut`] if the terminal did not answer in
    /// time, including when the event queue is busy in another thread.
    fn try_cursor_position(&mut self) -> io::Result<Point> {
        self.try_cursor_position_until(CURSOR_POSITION_TIMEOUT)
    }

    /// Asks the terminal for the cursor position, waiting at most `timeout`.
    ///
    /// Returns `None` when no reply arrived in time, or when the reply cannot
    /// be attributed to this query because the event queue is locked by
    /// another reader.
    ///
    /// The query is DECXCPR (`CSI ? 6 n`), whose reply (`CSI ? row ; col R`)
    /// stays unambiguous on the first row — a plain CPR (`CSI 1 ; <n> R`) is
    /// otherwise decoded as a modified F3 key. A terminal that answers with a
    /// plain CPR is accepted too, so long as the cursor is not near the
    /// top-left corner.
    fn try_cursor_position_until(&mut self, timeout: Duration) -> io::Result<Point>;
}

impl<W: io::Write> TtyOps for W {
    fn try_cursor_position_until(&mut self, timeout: Duration) -> io::Result<Point> {
        self.write_escape(ansi::ExtendedCursorPositionRequest)?;
        self.flush()?;

        // The clock starts once the request is on the wire, and the same budget
        // covers both waiting for the queue and waiting for the reply. The
        // reader never blocks on the lock: a reader on this very thread would
        // deadlock us, and a reader elsewhere owns whatever arrives anyway.
        let timeout = Timeout::new(timeout);

        if let Some(event) =
            events().poll(timeout.remaining_or_zero(), is_cursor_position_report)?
        {
            // The predicate above guarantees a CSI, but a reply that never made it
            // through must not panic here.
            let csi = event.csi_sequence().unwrap();

            // `CSI row ; column R`, one-based; a missing parameter means 1.
            let row = csi.params.get_or(0, 1);
            let column = csi.params.get_or(1, 1);

            Ok(Point::new(column.saturating_sub(1), row.saturating_sub(1)))
        } else {
            Err(ErrorKind::NotFound.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes `input` into the events the terminal would report for it.
    fn decode(input: &[u8]) -> Vec<ansi::Event> {
        let mut decoder = ansi::Decoder::new();
        decoder.push(input);

        decoder.drain().collect()
    }

    #[test]
    fn a_short_csi_sequence_ending_in_r_is_a_cursor_report() {
        // `CSI 24 ; 80 R` — the usual reply to `CSI 6 n`.
        let events = decode(b"\x1b[24;80R");

        assert_eq!(events.len(), 1);
        assert!(is_cursor_position_report(&events[0]));
    }

    /// The request is DECXCPR, whose own reply is the `?` form — the one the
    /// query actually receives from a terminal that supports it.
    #[test]
    fn a_private_csi_sequence_ending_in_r_is_a_cursor_report() {
        // `CSI ? 24 ; 80 R` — the reply to `CSI ? 6 n`.
        let events = decode(b"\x1b[?24;80R");

        assert_eq!(events.len(), 1);
        assert!(is_cursor_position_report(&events[0]));
    }

    /// `CSI R` without parameters is F3, not a cursor report with defaulted
    /// parameters — the parameter count is what tells them apart.
    #[test]
    fn the_f3_key_is_not_a_cursor_report() {
        let events = decode(b"\x1b[R");

        assert_eq!(events, [ansi::Event::Keydown(ansi::Key::F(3))]);
        assert!(!is_cursor_position_report(&events[0]));
    }

    #[test]
    fn other_sequences_are_not_cursor_reports() {
        // A device-attributes-style reply with too many parameters.
        let events = decode(b"\x1b[1;2;3R");
        assert_eq!(events.len(), 1);
        assert!(!is_cursor_position_report(&events[0]));

        // A different final byte.
        let events = decode(b"\x1b[24;80m");
        assert_eq!(events.len(), 1);
        assert!(!is_cursor_position_report(&events[0]));

        // A cursor report with intermediates is a different sequence.
        let events = decode(b"\x1b[24;80 R");
        assert_eq!(events.len(), 1);
        assert!(!is_cursor_position_report(&events[0]));
    }
}
