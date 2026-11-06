use std::str::FromStr;
use utils::bitflags;

bitflags!(
    /// Optional control sequences a terminal may or may not implement.
    ///
    /// Everything else this crate emits (CUP, CUU/CUD/CUF/CUB, EL, SGR, …)
    /// is core ECMA-48/VT100 and needs no gating; these are the sequences
    /// that actually differ across the terminals people run today.
    pub struct Capabilities: u16 {
        /// Vertical Position Absolute (`CSI Pn d`).
        const VPA = 0;
        /// Horizontal Position Absolute (`CSI Pn \``).
        const HPA = 1;
        /// Cursor Horizontal Forward Tab (`CSI Pn I`).
        const CHT = 2;
        /// Cursor Backward Tab (`CSI Pn Z`). VT100 has no backward tabs.
        const CBT = 3;
        /// Repeat Previous Character (`CSI Pn b`).
        const REP = 4;
        /// Erase Character (`CSI Pn X`).
        const ECH = 5;
        /// Insert Character (`CSI Pn @`).
        const ICH = 6;
        /// Scroll Down (`CSI Pn T`).
        const SD = 7;
        /// Scroll Up (`CSI Pn S`).
        const SU = 8;
        /// Delete Character (`CSI Pn P`).
        const DCH = 9;
    }
);

impl Capabilities {
    /// Capabilities detected from the `$TERM` environment variable.
    ///
    /// Deliberately shadows the [`Default`] impl (which is always
    /// [`Capabilities::None`]): calling `Capabilities::default()` infers
    /// the terminal, while `Default::default(&caps)` / `..Default::default()`
    /// give the empty set.
    pub fn env() -> Self {
        Self::from_term(&std::env::var("TERM").unwrap_or_default())
    }
    /// The static `$TERM` table, translated from charm cellbuf's
    /// `xtermCaps` (`screen.go`) — a coarse but safe first tier until live
    /// negotiation (DA1 & friends) exists. Matches on the first
    /// `-`-separated segment; unknown terminals get *no* optional
    /// capabilities.
    #[must_use]
    pub fn from_term(term: &str) -> Self {
        match term.split('-').next().unwrap_or_default() {
            "contour" | "foot" | "ghostty" | "kitty" | "rio" | "st" | "tmux" | "wezterm"
            | "xterm" => Self::All,
            // NOTE: alacritty added CHT support in 2024-12-28 #62d5b13.
            "alacritty" => Self::All.difference(Self::CHT),
            // https://www.gnu.org/software/screen/manual/screen.html#Control-Sequences-1
            "screen" => Self::All.difference(Self::REP),
            // https://man7.org/linux/man-pages/man4/console_codes.4.html
            "linux" => Self::VPA | Self::HPA | Self::ECH | Self::ICH | Self::DCH,
            _ => Self::None,
        }
    }
}
impl Default for Capabilities {
    fn default() -> Self {
        Self::env()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_term_matches_the_reference_table() {
        assert_eq!(Capabilities::from_term("xterm-256color"), Capabilities::All);
        assert_eq!(Capabilities::from_term("tmux-256color"), Capabilities::All);
        assert!(!Capabilities::from_term("alacritty").contains(Capabilities::CHT));
        assert!(Capabilities::from_term("alacritty").contains(Capabilities::REP));
        assert!(!Capabilities::from_term("screen-256color").contains(Capabilities::REP));
        let linux = Capabilities::from_term("linux");
        assert!(linux.contains(Capabilities::VPA | Capabilities::HPA));
        assert!(!linux.contains(Capabilities::CBT));
        assert_eq!(Capabilities::from_term("dumb"), Capabilities::None);
        assert_eq!(Capabilities::from_term(""), Capabilities::None);
    }
}
