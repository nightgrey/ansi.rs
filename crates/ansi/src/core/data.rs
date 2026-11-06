/// A heap-efficient byte buffer for data payloads (OSC/DCS strings, ...).
pub type DataString = compact_bytes::CompactBytes;
/// A borrowed view of a data payload.
pub type DataStr = [u8];
