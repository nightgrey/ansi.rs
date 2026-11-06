use crate::Escape;
use std::io::Write;
use utils::bitflags;

bitflags! {
    /// [Kitty keyboard protocol flags](https://sw.kovidgoyal.net/kitty/keyboard-protocol/#progressive-enhancement)
    ///
    /// These flags enable richer terminal keyboard input by requesting
    /// structured escape sequences instead of legacy control codes. Flags
    /// can be combined bitwise to enable multiple enhancements
    /// simultaneously.
    pub struct Kitty: u32 {
        /// [Disambiguate escape codes](https://sw.kovidgoyal.net/kitty/keyboard-protocol/#disambiguate-escape-codes)
        ///
        /// When active, distinguishes Esc key from escape sequences,
        /// and Alt+[ from CSI codes. Makes Ctrl+C a CSI sequence
        /// instead of SIGINT (except Enter/Tab/Backspace remain legacy
        /// for shell usability).
        const EscapeCodes = 0;

        /// [Report event types](https://sw.kovidgoyal.net/kitty/keyboard-protocol/#report-event-types)
        ///
        /// Emit separate events for key press, repeat, and release.
        /// Default mode only reports press (treating repeat as press).
        const EventTypes = 1;

        /// [Report alternate keys](https://sw.kovidgoyal.net/kitty/keyboard-protocol/#report-alternate-keys)
        ///
        /// Include alternate key values in escape codes to aid shortcut
        /// matching. Only affects keys already represented as escape
        /// codes due to other flags.
        const AlternateKeys = 2;

        /// [Report all keys as escape codes](https://sw.kovidgoyal.net/kitty/keyboard-protocol/#report-all-keys-as-escape-codes)
        ///
        /// Text-producing keys (e.g., plain 'a') become CSI sequences
        /// instead of raw text. Enables press/repeat/release for text
        /// keys and reports modifier key events. Implicitly
        /// disambiguates all keys. Enter/Tab/Backspace now also become
        /// escape codes (unlike with disambiguation alone).
        const AllKeysAsEscapeCodes = 3;

        /// [Report associated text](https://sw.kovidgoyal.net/kitty/keyboard-protocol/#report-associated-text)
        ///
        /// Embeds generated text as code points inside CSI u sequences.
        /// Only meaningful when combined with
        /// [`Self::AllKeysAsEscapeCodes`].
        /// Allows receiving both structured key events and their
        /// textual output.
        const AssociatedText = 4;
    }
}
const impl Default for Kitty {
    #[inline]
    fn default() -> Self {
        Self::None
    }
}
impl Kitty {
    /// Pushes these flags onto the terminal's protocol stack
    /// (CSI **>** *Ps* **u**).
    pub const fn push(self) -> KittyKeyboardProtocol {
        KittyKeyboardProtocol::Push(self)
    }

    /// The terminal-to-host report of the currently enabled flags
    /// (CSI **?** *Ps* **u**).
    pub const fn report(self) -> KittyKeyboardProtocol {
        KittyKeyboardProtocol::Report(self)
    }
}

impl Escape for Kitty {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        write!(w, "{}", self.into_inner())
    }
}

/// [Kitty Keyboard Protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/)
///
/// A protocol for richer, easier to parse terminal keyboard input by
/// requesting structured instead of legacy control codes.
pub enum KittyKeyboardProtocol {
    /// Push Kitty Keyboard Protocol enhancements
    ///
    /// This enables the given enhancements of the Kitty Keyboard Protocol.
    ///
    /// ## Format
    ///
    /// **CSI** **>** *Ps* **u**
    ///
    /// ## Parameters
    /// - `Ps` is [`Kitty`]
    ///
    /// ## Description
    ///
    /// - Terminals must maintain separate stacks for the main and alternate screens.
    /// - If a pop request is received that empties the stack, all flags are reset.
    /// - If a push request is received and the stack is full, the oldest entry from the stack must be evicted.
    Push(Kitty),
    /// Pop Kitty Keyboard Protocol enhancements
    ///
    /// This control pops the given enhancements of the Kitty Keyboard Protocol.
    ///
    /// ## Format
    ///
    /// **CSI** **<** *Ps* **u**
    ///
    /// ## Parameters
    ///
    /// - `Ps` is the amount of enhancements to pop
    ///
    /// ## Description
    ///
    /// - Terminals must maintain separate stacks for the main and alternate screens.
    /// - If a pop request is received that empties the stack, all flags are reset.
    /// - If a push request is received and the stack is full, the oldest entry from the stack must be evicted.
    Pop(Kitty),
    /// Request Kitty Keyboard Protocol flags
    ///
    /// This control requests the currently enabled kitty keyboard protocol flags.
    ///
    /// ## Format
    ///
    /// **CSI** **?** **u**
    Request,
    /// Report Kitty Keyboard Protocol flags
    ///
    /// This control reports the currently enabled of the Kitty Keyboard Protocol  enhancements.
    ///
    /// ## Format
    ///
    /// **CSI** **?** *Ps* **u**
    ///
    /// ## Parameters
    /// - `Ps` is [`Kitty`]
    Report(Kitty),
}

impl Escape for KittyKeyboardProtocol {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        match self {
            Self::Push(flag) => write!(w, "\x1b[>{}u", flag.into_inner()),
            Self::Pop(n) => {
                let n = n.count();
                
                if n > 1 {
                    write!(w, "\x1b[<{}u", n)
                } else {
                    write!(w, "\x1b[<u")
                }
            }
            Self::Request => write!(w, "\x1b[?u"),
            Self::Report(flag) => write!(w, "\x1b[?{}u", flag.into_inner()),
        }
    }
}
