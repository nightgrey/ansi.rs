use crate::core::{ParametersAccumulator, Params};
use crate::parser::Action;
use crate::parser::skip::{skip_dcs_data, skip_ground, skip_osc_data};
use crate::{Param, State};
use maybe::Maybe;
use std::fmt::from_fn;
use tinyvec::{Array, ArrayVec};

pub trait Handler {
    fn print(&mut self, _bytes: &[u8]) {}

    fn control(&mut self, _byte: u8) {}

    fn esc(&mut self, _intermediates: &[u8], _final_byte: u8) {}

    fn csi(
        &mut self,
        _prefix: Option<char>,
        _params: Params,
        _intermediates: &[u8],
        _final_char: char,
    ) {
    }

    fn dcs(
        &mut self,
        _prefix: Option<char>,
        _params: Params,
        _intermediates: &[u8],
        _final_char: char,
    ) {
    }

    fn dcs_data(&mut self, _bytes: &[u8]) {}

    fn dcs_end(&mut self, _byte: u8) {}

    fn osc(&mut self) {}

    fn osc_data(&mut self, _bytes: &[u8]) {}

    fn osc_end(&mut self, _byte: u8) {}
}

#[derive(Debug, Default)]
pub struct Parser {
    pub state: State,
    pub prefix: Option<u8>,
    pub params: ParametersAccumulator,
    pub intermediates: ArrayVec<[u8; 2]>,
}

impl Parser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance(&mut self, handler: &mut dyn Handler, bytes: &[u8]) -> usize {
        // debug_advance(bytes);
        let mut i = 0;

        macro_rules! batch_and_then {
            ($batch:expr, $then:expr) => {{
                let len = $batch(&bytes[i..]);
                if len > 0 {
                    let start = i;
                    i += len;
                    $then(start);
                }

                if i >= bytes.len() {
                    break;
                }

                i += self.advance_byte(handler, bytes[i]);
            }};
        }

        while i < bytes.len() {
            match self.state {
                State::Ground => {
                    batch_and_then!(skip_ground, |start| handler.print(&bytes[start..i]))
                }
                State::OscData => {
                    batch_and_then!(skip_osc_data, |start| handler.osc_data(&bytes[start..i]));
                }
                State::DcsData => {
                    batch_and_then!(skip_dcs_data, |start| handler.dcs_data(&bytes[start..i]));
                }
                _ => i += self.advance_byte(handler, bytes[i]),
            }
        }
        i
    }

    pub fn clear(&mut self) {
        self.prefix = None;
        self.params.clear();
        self.intermediates.clear();
    }

    pub fn flush(&mut self) {
        self.state = State::Ground;
        self.clear();
    }

    // Private methods

    #[inline(always)]
    fn advance_byte(&mut self, handler: &mut dyn Handler, byte: u8) -> usize {
        self.transition(handler, byte);
        1
    }

    #[inline]
    fn transition(&mut self, handler: &mut dyn Handler, byte: u8) {
        let (next_state, action) = self.state.transition(byte);

        // debug_transition(
        //     byte,
        //     self.state,
        //     next_state,
        //     action,
        //     self.state.exit(),
        //     next_state.entry(),
        // );

        if self.state == next_state {
            self.action(handler, action, byte);
        } else {
            self.action(handler, self.state.exit(), byte);
            self.action(handler, action, byte);
            self.action(handler, next_state.entry(), byte);

            self.state = next_state;
        }
    }

    #[inline]
    fn action(&mut self, handler: &mut dyn Handler, action: Action, byte: u8) {
        match action {
            Action::None | Action::Ignore => {}

            Action::Clear => {
                self.clear();
            }
            Action::Print => {
                let bytes = &[byte];
                handler.print(bytes);
            }
            Action::Execute => {
                handler.control(byte);
            }
            Action::Collect => {
                self.intermediates.push(byte);
            }

            Action::Param => match byte {
                // Private markers + prefixes
                b' '..=b'/' | b'<'..=b'?' => {
                    debug_assert!(self.prefix.is_none());
                    self.prefix = Some(byte);
                }
                b'0'..=b'9' => self.params.digit(byte),
                b':' => self.params.split_sub(),
                b';' => self.params.split(),
                _ => {}
            },

            Action::EscDispatch => {
                handler.esc(self.intermediates.as_ref(), byte);
            }
            Action::CsiDispatch => {
                self.params.flush();
                handler.csi(
                    self.prefix.map(|b| b as char),
                    self.params.as_params(),
                    &self.intermediates,
                    byte as char,
                );
            }

            Action::Dcs => {
                self.params.flush();
                handler.dcs(
                    self.prefix.map(|b| b as char),
                    self.params.as_params(),
                    &self.intermediates,
                    byte as char,
                );
            }
            Action::DcsData => {
                let bytes = &[byte];
                handler.dcs_data(bytes);
            }
            Action::DcsEnd => {
                handler.dcs_end(byte);
            }

            Action::Osc => {
                handler.osc();
            }
            Action::OscData => {
                let bytes = &[byte];
                handler.osc_data(bytes);
            }
            Action::OscEnd => {
                handler.osc_end(byte);
            }

            _ => {}
        }
    }
}

pub mod debug {
    use super::*;
    // ANSI color codes
    const BOLD: &str = "\x1b[1m";

    const FG_GREY: &str = "\x1b[38;2;150;150;150m";
    const BLUE: &str = "\x1b[34m";
    const GREEN: &str = "\x1b[32m";
    const YELLOW: &str = "\x1b[33m";
    const MAGENTA: &str = "\x1b[35m";
    const RESET: &str = "\x1b[0m";

    pub fn fmt_byte(byte: u8) -> String {
        format!("{YELLOW}[0x{byte:02X}]{RESET}")
    }
    pub fn debug_advance(bytes: &[u8]) {
        eprintln!("\n{GREEN}{s:?}{RESET} ", s = String::from_utf8_lossy(bytes));
    }

    pub fn transition(
        byte: u8,
        from: State,
        to: State,
        action: Action,
        exit: Action,
        entry: Action,
    ) {
        eprintln!(
            "{}",
            from_fn(|f| {
                // Byte
                write!(f, "{}", fmt_byte(byte))?;

                if from == to {
                    write!(f, " {BOLD}{BLUE}..{RESET}")?;

                    if action.is_some() {
                        write!(f, " {MAGENTA}@ {action}{RESET}")?;
                    }
                } else {
                    // State
                    write!(f, " {BOLD}{BLUE} {to}{RESET}")?;

                    if action.is_some() {
                        write!(f, " {MAGENTA}@ {action}{RESET}")?;
                    }

                    if entry.is_some() || exit.is_some() {
                        write!(f, " {FG_GREY}+ ")?;

                        if entry.is_some() && exit.is_some() {
                            write!(f, "{entry}..{exit}")?;
                        } else if entry.is_some() {
                            write!(f, "{entry}..")?;
                        } else if exit.is_some() {
                            write!(f, "..{exit}")?;
                        } else {
                            write!(f, "..")?;
                        }

                        write!(f, "{RESET}")?;
                    }
                }
                Ok(())
            })
        );
    }

    pub fn debug_print(bytes: &[u8], len: usize) {
        eprintln!(
            "{}",
            from_fn(|f| {
                let byte = bytes[0];
                write!(f, "{}", fmt_byte(byte))?;

                // Byte
                write!(
                    f,
                    " {BOLD}{BLUE}{RESET}{:?} ",
                    String::from_utf8_lossy(&bytes[..len]),
                )?;

                write!(f, "{MAGENTA}@ [..{len}]{RESET}")
            })
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ascii;

    use crate::core::{CsiSequence, DcsSequence, Parameterized};
    use crate::{EscSequence, OscSequence, SequenceLike};
    use crate::{Final, Fmt, Inter, Intermediates, Param, Parameters, Params, Prefix, St};
    use derive_more::{Deref, DerefMut};
    use maybe::Maybe;
    use std::fmt::{Debug, Display};
    use std::ops::Range;
    use utils::EscapeAnsi;

    #[derive(Clone, PartialEq, Eq)]
    pub enum Record {
        Print(Vec<u8>),
        Execute(u8),
        Esc(EscSequence),
        Csi(CsiSequence),
        Dcs(DcsSequence),
        Osc(OscSequence),
    }

    impl std::fmt::Debug for Record {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Record::Print(b) => write!(f, "Print({})", String::from_utf8_lossy(b)),
                Record::Execute(b) => write!(f, "Execute({})", (*b as char).escape_default()),
                Record::Esc(s) => {
                    let mut string = String::new();
                    string.write_escape(s)?;

                    f.debug_tuple("Esc")
                        .field(&EscapeAnsi(string.as_bytes()))
                        .finish()
                }
                Record::Csi(s) => {
                    let mut string = String::new();
                    string.write_escape(s)?;

                    f.debug_tuple("Csi")
                        .field(&EscapeAnsi(string.as_bytes()))
                        .finish()
                }
                Record::Dcs(s) => {
                    let mut string = String::new();
                    string.write_escape(s)?;

                    f.debug_tuple("Dcs")
                        .field(&EscapeAnsi(string.as_bytes()))
                        .finish()
                }
                Record::Osc(s) => {
                    let mut string = String::new();
                    string.write_escape(s)?;

                    f.debug_tuple("Osc")
                        .field(&EscapeAnsi(string.as_bytes()))
                        .finish()
                }
            }
        }
    }
    #[derive(Default, DerefMut, Deref, PartialEq)]
    pub struct Recorder {
        records: Vec<Record>,
    }
    impl Recorder {
        pub fn new() -> Self {
            Recorder::default()
        }

        pub fn record(bytes: impl AsRef<[u8]>) -> Recorder {
            let mut recorder = Recorder::new();
            Parser::new().advance(&mut recorder, bytes.as_ref());
            recorder
        }
    }
    impl Handler for Recorder {
        fn print(&mut self, bytes: &[u8]) {
            self.push(Record::Print(bytes.to_vec()));
        }
        fn control(&mut self, byte: u8) {
            self.push(Record::Execute(byte));
        }

        fn esc(&mut self, intermediates: &[u8], final_byte: u8) {
            self.push(Record::Esc(EscSequence {
                intermediates: Intermediates::new(intermediates),
                final_char: Final::new(final_byte),
            }));
        }
        fn csi(
            &mut self,
            prefix: Option<char>,
            params: Params,
            intermediates: &[u8],
            final_char: char,
        ) {
            dbg!(prefix, final_char);
            self.push(Record::Csi(CsiSequence {
                prefix: Prefix::new(prefix),
                params: params.to_parameters(),
                intermediates: Intermediates::from_iter(intermediates),
                final_char: Final::new(final_char),
            }));
        }
        fn dcs(
            &mut self,
            _prefix: Option<char>,
            _params: Params,
            _intermediates: &[u8],
            _final_char: char,
        ) {
            self.push(Record::Dcs(DcsSequence {
                prefix: Prefix::None,
                params: _params.to_parameters(),
                intermediates: Intermediates::new(_intermediates),
                final_char: St::new(_final_char),
                data: Default::default(),
            }));
        }
        fn dcs_data(&mut self, bytes: &[u8]) {
            if let Some(Record::Dcs(dcs)) = self.last_mut() {
                dcs.data.extend_from_slice(bytes);
            } else {
                panic!("Expected Dcs before DcsData");
            }
        }
        fn dcs_end(&mut self, byte: u8) {
            if let Some(Record::Dcs(dcs)) = self.last_mut() {
                dcs.final_char = St::new(byte);
            } else {
                panic!("Expected Dcs before DcsEnd");
            }
        }
        fn osc(&mut self) {
            self.push(Record::Osc(OscSequence::new()));
        }
        fn osc_data(&mut self, bytes: &[u8]) {
            if let Some(Record::Osc(osc)) = self.last_mut() {
                osc.data.extend_from_slice(bytes);
            } else {
                panic!("Expected Osc before OscData");
            }
        }
        fn osc_end(&mut self, byte: u8) {
            if let Some(Record::Osc(osc)) = self.last_mut() {
                osc.final_char = Final::new(byte);
            } else {
                panic!("Expected Osc before OscEnd");
            }
        }
    }
    impl Debug for Recorder {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_list().entries(&self.records).finish()
        }
    }
    impl PartialEq<Vec<Record>> for Recorder {
        fn eq(&self, other: &Vec<Record>) -> bool {
            &self.records == other
        }
    }
    impl PartialEq<[Record]> for Recorder {
        fn eq(&self, other: &[Record]) -> bool {
            self.records == other
        }
    }
    impl<const N: usize> PartialEq<[Record; N]> for Recorder {
        fn eq(&self, other: &[Record; N]) -> bool {
            self.records == other
        }
    }

    #[macro_export]
    macro_rules! records {
        ($bytes:expr) => {{
            let mut recorder = Recorder::new();
            let mut parser = Utf8Parser::advanced(&mut recorder, $bytes.as_ref());

            recorder
        }};
    }

    #[macro_export]
    macro_rules! assert_parser {
    // array form
    ($bytes:expr, [ $($record:expr),* $(,)? ]) => { assert_eq!(Recorder::record($bytes), vec![$($record),*]) };
    // single form
    ($bytes:expr, $record:expr) => { assert_eq!(Recorder::record($bytes), vec![$record]) };
}

    // ---- OSC ------------------------------------------------------------
    mod osc {
        use super::*;
        use crate::{DataString, assert_parser};
        use vte::{Params, Perform};

        /// vte: `parse_osc`. Payload is emitted as a single verbatim run (no
        /// `;`-splitting into params).
        #[test]
        fn parse_osc() {
            assert_eq!(
                Recorder::record(b"\x1b]2;jwilm@jwilm-desk: ~/code/alacritty\x07"),
                vec![Record::Osc(
                    OscSequence::new()
                        .with_intermediates([(']')])
                        .with_data(b"2;jwilm@jwilm-desk: ~/code/alacritty")
                        .with_final_char((0x07))
                ),],
            );
        }

        /// vte: `parse_empty_osc`.
        #[test]
        fn parse_empty_osc() {
            assert_eq!(
                Recorder::record(b"\x1b]\x07"),
                [Record::Osc(OscSequence::new().with_final_char((0x07))),],
            );
        }

        /// vte: `osc_bell_terminated`.
        #[test]
        fn osc_bell_terminated() {
            assert_eq!(
                Recorder::record(b"\x1b]11;ff/00/ff\x07"),
                vec![Record::Osc(
                    OscSequence::new()
                        .with_intermediates([(']')])
                        .with_data(b"11;ff/00/ff")
                        .with_final_char((0x07))
                ),],
            );
        }

        /// vte: `osc_c0_st_terminated`. ST (`ESC \`) closes the OSC (with the
        /// ESC as the terminating byte) and then dispatches as its own `Esc`.
        #[test]
        fn osc_c0_st_terminated() {
            assert_eq!(
                Recorder::record(b"\x1b]11;ff/00/ff\x1b\\"),
                vec![
                    Record::Osc(
                        OscSequence::new()
                            .with_intermediates([(']')])
                            .with_data(b"11;ff/00/ff")
                            .with_final_char((0x1b))
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates([('\\')])
                            .with_final_char(('\\'))
                    ),
                ],
            );
        }
        #[test]
        fn parse_osc_with_utf8_arguments() {
            assert_eq!(
                Recorder::record(&[
                    b'\r', // OSC
                    0x1B, 0x5D, 0x32, 0x3B, 0x65, 0x63, 0x68, 0x6F, 0x20, 0x27, 0xC2, 0xAF, 0x5C,
                    0x5F, 0x28, 0xE3, 0x83, 0x84, 0x29, 0x5F, 0x2F, 0xC2, 0xAF, 0x27, 0x20, 0x26,
                    0x26, 0x20, 0x73, 0x6C, 0x65, 0x65, 0x70, 0x20, 0x31, 0x07
                ]),
                vec![
                    Record::Execute(b'\r'),
                    Record::Osc(
                        OscSequence::new()
                            .with_data(&[
                                0x32, 0x3B, 0x65, 0x63, 0x68, 0x6F, 0x20, 0x27, 0xC2, 0xAF, 0x5C,
                                0x5F, 0x28, 0xE3, 0x83, 0x84, 0x29, 0x5F, 0x2F, 0xC2, 0xAF, 0x27,
                                0x20, 0x26, 0x26, 0x20, 0x73, 0x6C, 0x65, 0x65, 0x70, 0x20, 0x31
                            ])
                            .with_final_char((0x07))
                    ),
                ],
            );
        }

        #[test]
        fn osc_containing_string_terminator() {
            const INPUT: &[u8] = b"\x1b]2;\xe6\x9c\xab\x1b\\";

            assert_parser!(
                INPUT,
                [
                    Record::Osc(
                        OscSequence::new()
                            .with_data(b"2;\xe6\x9c\xab")
                            .with_intermediates([(']')])
                            .with_final_char((0x1b))
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates([('\\')])
                            .with_final_char(('\\'))
                    ),
                ]
            );
        }

        /// vte: `parse_osc_max_params`. This parser has no param cap because it
        /// never splits OSC on `;` — the separators survive verbatim in the
        /// payload run.
        #[test]
        fn osc_semicolons_are_verbatim() {
            assert_eq!(
                Recorder::record(b"\x1b];;;;;;;;;;;;;;;;;\x1b\\"),
                vec![
                    Record::Osc(
                        OscSequence::new()
                            .with_intermediates([(']')])
                            .with_final_char((0x1b))
                            .with_data(b";;;;;;;;;;;;;;;;;")
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates([('\\')])
                            .with_final_char((b'\\'))
                    ),
                ],
            );
        }

        /// vte: `exceed_max_buffer_size`. There is no fixed OSC buffer here, so
        /// arbitrarily large payloads round-trip without truncation.
        #[test]
        fn large_osc_payload_is_not_truncated() {
            const NUM_BYTES: usize = 4096;

            let data = b"52;"
                .into_iter()
                .chain(std::iter::repeat(&b'a').take(NUM_BYTES))
                .copied();
            let mut input = Vec::from(b"\x1b]".as_slice());
            input.extend(data.clone());
            input.push(0x07);

            let events = Recorder::record(&input);
            dbg!(match &events[0] {
                Record::Osc(s) => str::from_utf8(&s.data).unwrap(),
                _ => panic!("expected an Osc dispatch"),
            });

            assert_eq!(
                events,
                vec![Record::Osc(
                    OscSequence::new()
                        .with_intermediates([(']')])
                        .with_data(data.collect::<Vec<_>>().as_slice())
                        .with_final_char((0x07))
                ),]
            );
        }
    }

    // ---- CSI ------------------------------------------------------------
    mod csi {
        use super::*;
        use crate::core::{ParameterizedMut, SequenceLike};
        use crate::params;

        /// vte: `parse_csi_params_trailing_semicolon` — but unlike vte, a
        /// trailing `;` yields an *omitted* param, not an implicit `0`
        /// (`CSI 4 ; m` round-trips byte-for-byte).
        #[test]
        fn trailing_semicolon() {
            assert_eq!(
                Recorder::record(b"\x1b[4;m"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_params([[Param::Some(4)], [Param::None]])
                        .with_final_char('m')
                )],
            );
        }

        /// vte: `parse_csi_params_leading_semicolon` — the leading `;` is an
        /// *omitted* param (see `trailing_semicolon`).
        #[test]
        fn leading_semicolon() {
            assert_eq!(
                Recorder::record(b"\x1b[;4m"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_params([[Param::None], [Param::Some(4)]])
                        .with_final_char('m')
                )],
            );
        }

        /// vte: `parse_long_csi_param`. `i64::MAX + 1` saturates at `u16::MAX`.
        #[test]
        fn long_param_saturates() {
            assert_eq!(
                Recorder::record(b"\x1b[9223372036854775808m"),
                [Record::Csi(
                    CsiSequence::new().with_param([65535]).with_final_char('m')
                )],
            );
        }

        /// vte: `csi_reset`. An embedded ESC abandons the in-flight CSI and
        /// starts a fresh one.
        #[test]
        fn reset_on_embedded_esc() {
            assert_eq!(
                Recorder::record(b"\x1b[3;1\x1b[?1049h"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_param([1049])
                        .with_prefix('?')
                        .with_final_char('h')
                )],
            );
        }

        /// vte: `csi_subparameters`.
        #[test]
        fn subparameters() {
            assert_eq!(
                Recorder::record(b"\x1b[38:2:255:0:255;1m"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_param([38, 2, 255, 0, 255])
                        .with_param([1])
                        .with_final_char('m')
                )],
            );
        }

        /// vte: `parse_csi_params_ignore_long_params`. There is no `ignore`
        /// flag; an over-long param list still dispatches once, with the
        /// trailing params dropped at capacity (32).
        #[test]
        fn overflow_dispatches_capped() {
            let mut input = Vec::from(b"\x1b[".as_slice());
            for _ in 0..100 {
                input.extend_from_slice(b"1;");
            }
            input.push(b'm');

            let events = Recorder::record(&input);

            dbg!(&events);
            assert_eq!(events.len(), 1);
            match &events[0] {
                Record::Csi(s) => {
                    assert_eq!(s.final_char, b'm');
                    assert!(s.intermediates.is_empty());
                    assert_eq!(s.params.len(), s.params.capacity());
                }
                other => panic!("expected a single Csi dispatch, got {other:?}"),
            }
        }

        /// Params exactly at capacity dispatch losslessly.
        #[test]
        fn params_within_capacity() {
            assert_eq!(
                Recorder::record(b"\x1b[1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16m"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_params([
                            [1],
                            [2],
                            [3],
                            [4],
                            [5],
                            [6],
                            [7],
                            [8],
                            [9],
                            [10],
                            [11],
                            [12],
                            [13],
                            [14],
                            [15],
                            [16]
                        ])
                        .with_final_char('m')
                )],
            );
        }

        /// vte: `params_buffer_filled_with_subparam`. A leading `:` sends CSI
        /// straight to the ignore state, so nothing is dispatched (this parser
        /// has no dispatch-with-ignore path).
        #[test]
        fn leading_colon_is_ignored() {
            assert_eq!(Recorder::record(b"\x1b[::::::::x"), vec![]);
        }

        /// vte: `advance_csi_param`, `0x7F => ()`. DEL inside a param is
        /// dropped; the sequence still dispatches.
        #[test]
        fn del_inside_param_is_ignored() {
            assert_eq!(
                Recorder::record(b"\x1b[1;2\x7fm"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_params([[1], [2]])
                        .with_final_char('m')
                )],
            );
        }

        /// A private-marker CSI (`CSI ? 25 h`).
        #[test]
        fn private_marker() {
            assert_eq!(
                Recorder::record(b"\x1b[?25h"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_prefix('?')
                        .with_params([[25]])
                        .with_final_char('h')
                )],
            );
        }

        /// An intermediate byte in a CSI (`CSI 2 SP q`).
        #[test]
        fn intermediate() {
            assert_eq!(
                Recorder::record(b"\x1b[2 q"),
                [Record::Csi(
                    CsiSequence::new()
                        .with_params([[2]])
                        .with_intermediates([(' ')])
                        .with_final_char('q')
                )],
            );
        }
    }

    // ---- ESC ------------------------------------------------------------
    mod esc {
        use super::*;
        use crate::params;

        /// vte: `esc_reset`. An in-flight CSI is abandoned by ESC, and the
        /// following ESC-with-intermediate dispatches cleanly.
        #[test]
        fn reset() {
            assert_eq!(
                Recorder::record(b"\x1b[3;1\x1b(A"),
                [Record::Esc(
                    EscSequence::new()
                        .with_intermediates([('(')])
                        .with_final_char('A')
                )],
            );
        }

        /// vte: `esc_reset_intermediates`. Intermediates from a completed CSI
        /// do not leak into the following ESC.
        #[test]
        fn reset_intermediates() {
            assert_eq!(
                Recorder::record(b"\x1b[?2004l\x1b#8"),
                vec![
                    Record::Csi(
                        CsiSequence::new()
                            .with_prefix('?')
                            .with_params([[2004]])
                            .with_final_char('l')
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates([('#')])
                            .with_final_char('8')
                    ),
                ],
            );
        }
    }

    // ---- DCS ------------------------------------------------------------
    mod dcs {
        use super::*;
        use crate::params;

        /// vte: `parse_dcs`. `vte`'s per-byte `put` becomes a single batched
        /// `DcsData` run; ST is reported as `DcsEnd` + a following `Esc`.
        /// (C1 ST `0x9C` is 7-bit-only here, so the ST is spelled `ESC \`.)
        #[test]
        fn parse_dcs() {
            assert_eq!(
                Recorder::record(b"\x1bP0;1|17/ab\x1b\\"),
                vec![
                    Record::Dcs(
                        DcsSequence::new()
                            .with_params([[0], [1]])
                            .with_intermediates([('|')])
                            .with_final_char(0x1b)
                            .with_data(b"17/ab")
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates(['\\'])
                            .with_final_char('\\')
                    ),
                ],
            );
        }

        /// vte: `dcs_reset`. An in-flight CSI is abandoned, then a DCS with an
        /// intermediate runs to completion.
        #[test]
        fn reset() {
            assert_eq!(
                Recorder::record(b"\x1b[3;1\x1bP1$tx\x1b\\"),
                vec![
                    Record::Dcs(
                        DcsSequence::new()
                            .with_params([[1]])
                            .with_intermediates([('$')])
                            .with_final_char(0x1b)
                            .with_data(b"x")
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates([('\\')])
                            .with_final_char('\\')
                    ),
                ],
            );
        }

        /// vte: `intermediate_reset_on_dcs_exit`. The DCS intermediate (`=`)
        /// does not leak into the trailing ESC.
        #[test]
        fn intermediate_reset_on_exit() {
            assert_eq!(
                Recorder::record(b"\x1bP=1sZZZ\x1b+\x5c"),
                vec![
                    Record::Dcs(
                        DcsSequence::new()
                            .with_params([[1]])
                            .with_intermediates([('=')])
                            .with_final_char(0x1b)
                            .with_data(b"ZZZ")
                    ),
                    Record::Esc(
                        EscSequence::new()
                            .with_intermediates([('+')])
                            .with_final_char('\\')
                    ),
                ],
            );
        }
    }

    // ---- Controls -------------------------------------------------------
    mod controls {
        use super::*;

        /// vte: `execute_anywhere`. CAN (`0x18`) and SUB (`0x1A`) execute from
        /// any state.
        #[test]
        fn execute_anywhere() {
            assert_eq!(
                Recorder::record(b"\x18\x1a"),
                [Record::Execute(0x18), Record::Execute(0x1a)],
            );
        }

        /// vte: `c1s` (C0 portion). C0 controls execute; surrounding text
        /// prints.
        #[test]
        fn c0_controls_execute() {
            assert_eq!(
                Recorder::record(b"\x00\x1fa"),
                vec![
                    Record::Execute(0x00),
                    Record::Execute(0x1f),
                    Record::Print(b"a".to_vec()),
                ],
            );
        }

        /// vte: `c1s` (C1 portion) — divergence. This is a 7-bit parser: a raw
        /// C1 byte (`0x9B`, "8-bit CSI") is not a control here, it is folded
        /// into the surrounding printable run.
        #[test]
        fn raw_c1_bytes_are_printed() {
            let mut parser = Parser::new();
            let mut recorder = Recorder::new();
            parser.advance(&mut recorder, &[b'x', 0x9b, b'1', b'm']);
            assert_eq!(recorder, [Record::Print(b"x\x9b1m".to_vec())]);
        }
    }

    // ---- "Unicode" --------------------------------------------
    mod unicode {
        use super::*;
        use crate::assert_parser;

        #[test]
        fn unicode() {
            const INPUT: &[u8] =
                b"\xF0\x9F\x8E\x89_\xF0\x9F\xA6\x80\xF0\x9F\xA6\x80_\xF0\x9F\x8E\x89";

            assert_parser!(INPUT, [Record::Print(INPUT.to_vec()),]);
        }

        #[test]
        fn invalid_utf8() {
            const INPUT: &[u8] = b"a\xEF\xBCb";

            assert_parser!(INPUT, [Record::Print(INPUT.to_vec()),]);
        }

        #[test]
        fn partial_utf8() {
            const INPUT: &[u8] = b"\xF0\x9F\x9A\x80";

            assert_parser!(INPUT, [Record::Print(INPUT.to_vec()),]);
        }

        #[test]
        fn partial_utf8_separating_utf8() {
            // This is different from the `partial_utf8` test since it has a multi-byte UTF8
            // character after the partial UTF8 state, causing a partial byte to be present
            // in the `partial_utf8` buffer after the 2-byte codepoint.

            // "ĸ🎉"
            const INPUT: &[u8] = b"\xC4\xB8\xF0\x9F\x8E\x89";

            let mut recorder = Recorder::default();
            let mut parser = Parser::new();

            parser.advance(&mut recorder, &INPUT[..1]);
            parser.advance(&mut recorder, &INPUT[1..]);

            assert_eq!(
                recorder,
                [
                    Record::Print(INPUT[..1].to_vec()),
                    Record::Print(INPUT[1..].to_vec())
                ]
            );
        }
    }
}
