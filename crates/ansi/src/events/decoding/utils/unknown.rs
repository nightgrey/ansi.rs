// ---- Unknown/ignored sequences ----------------------------------------------
//
// The reference decoder reports Unknown{Csi,Osc,Ss3,Dcs,Pm,Sos,Apc} events
// carrying the raw bytes. We have no Event variant for raw bytes (and mapping
// them onto `Event::Sequence(Sequence)` here would duplicate the parser), so
// unrecognized sequences are consumed and dropped. The per-introducer helpers
// are kept so the call sites stay diff-able against the reference.

use crate::events::Event;

pub fn unknown(b: &[u8]) -> Option<Event> {
    // @RESTORE(Event::Sequence?): report `b` instead of dropping it.
    let _ = b;
    None
}

pub use unknown as unknown_csi;
pub use unknown as unknown_ss3;
pub use unknown as unknown_osc;
pub use unknown as unknown_dcs;

/// A cancelled/aborted sequence (CAN/SUB, or a dangling ESC that isn't an
/// ST): its bytes are consumed, but it produces nothing meaningful.
pub fn ignored(b: &[u8]) -> Option<Event> {
    let _ = b;
    None
}
