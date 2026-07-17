use super::skip::*;
use crate::parser::{Action, State};
use derive_more::{Deref, DerefMut};
use maybe::Maybe;
use std::marker::Destruct;
use std::num::NonZero;

#[derive(Clone, Debug)]
pub struct InlineParser<'a> {
    pub state: State,
    pub bytes: &'a [u8],
    pub len: usize,
}

impl<'a> InlineParser<'a> {
    /// Creates a new parser from a string slice.
    pub fn new(input: &'a [u8]) -> Self {
        Self {
            state: State::Ground,
            bytes: input,
            len: 0,
        }
    }

    pub fn with(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub fn iter(&mut self) -> &mut Self {
        self.into_iter()
    }

    pub fn groundless(self) -> GroundlessInlineParser<'a> {
        GroundlessInlineParser { inner: self }.into_iter()
    }

    /// Skips ground data and returns the number of bytes advanced.
    ///
    /// Sets the current position to the end of the skipped data.
    fn skip_ground(&mut self) -> usize {
        let len = skip_ground(&self.bytes[self.len..]);

        if len > 0 {
            self.len = (self.len + len).min(self.bytes.len());
        }

        len
    }

    /// Skips DCS data and returns the number of bytes advanced.
    fn skip_dcs_data(&mut self) -> usize {
        let len = skip_dcs_data(&self.bytes[self.len..]);

        if len > 0 {
            self.len = (self.len + len).min(self.bytes.len());
        }

        len
    }

    /// Skips OSC data and returns the number of bytes advanced.
    fn skip_osc_data(&mut self) -> usize {
        let len = skip_osc_data(&self.bytes[self.len..]);

        if len > 0 {
            self.len = (self.len + len).min(self.bytes.len());
        }

        len
    }

    pub fn remaining(&self) -> &[u8] {
        &self.bytes[self.len..]
    }

    pub fn is_done(&self) -> bool {
        self.len >= self.bytes.len()
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.state = State::Ground;
    }
}

/// One state-machine transition produced by [`InlineParser`].
///
/// Carries the previous and next state (for detecting entry/exit), the
/// byte-level action, and the entry/exit lifecycle actions — so consumers
/// that drive the state machine directly (without the [`Handler`](crate::parser::Handler)
/// trait) can fire `on_entry`/`on_exit` actions like `Clear`.
#[derive(Debug, PartialEq)]
pub struct Transition<'a> {
    /// State *before* this byte was consumed.
    pub prev: State,
    /// State *after* this byte was consumed.
    pub state: State,
    /// Byte-level action (the transition's effect).
    pub action: Action,
    pub bytes: &'a [u8],
    pub len: usize,
}

impl<'a> Transition<'a> {
    /// The byte that caused this transition.
    pub fn byte(&self) -> u8 {
        self.bytes[self.len]
    }

    pub fn exit(&self) -> Action {
        self.prev.exit()
    }

    pub fn entry(&self) -> Action {
        self.state.entry()
    }
}

impl Maybe for Transition<'_> {
    #[allow(non_upper_case_globals)]
    const None: Self = Transition {
        prev: State::Ground,
        state: State::Ground,
        action: Action::None,
        bytes: &[],
        len: 0,
    };

    fn is_none(&self) -> bool {
        self.prev == self.state
    }
}
impl<'a> Iterator for InlineParser<'a> {
    type Item = Transition<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.len >= self.bytes.len() {
            return None;
        }

        let (next_state, action) = self.state.transition(self.bytes[self.len]);
        let transition = Transition {
            prev: self.state,
            state: next_state,
            action,
            bytes: self.bytes,
            len: self.len,
        };
        self.len += 1;
        self.state = next_state;
        Some(transition)
    }

    fn count(self) -> usize
    where
        Self: Sized + Destruct,
        Self::Item: Destruct,
    {
        self.bytes.len() - self.len
    }

    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        let next_pos = self.len + n;
        let len = self.bytes.len();
        if next_pos <= len {
            self.len = next_pos;
            Ok(())
        } else {
            Err(unsafe { NonZero::new_unchecked(len - self.len) })
        }
    }
}

#[derive(Clone, Debug, Deref, DerefMut)]
pub struct GroundlessInlineParser<'a> {
    #[deref]
    #[deref_mut]
    inner: InlineParser<'a>,
}

impl<'a> GroundlessInlineParser<'a> {
    /// Creates a new parser from a string slice.
    pub fn new(input: &'a [u8]) -> Self {
        Self {
            inner: InlineParser::new(input),
        }
    }

    pub fn iter(&mut self) -> &mut Self {
        self.into_iter()
    }
}

impl<'a> Iterator for GroundlessInlineParser<'a> {
    type Item = Transition<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.inner.state == State::Ground {
            self.inner.skip_ground();
        }

        self.inner.next()
    }
}

#[derive(Clone, Debug)]
pub struct Step {
    pub byte: u8,
    pub action: Action,
    pub state: State,
    pub prev_state: State,
}

impl Step {
    pub fn exit(&self) -> Action {
        self.prev_state.exit()
    }
    pub fn entry(&self) -> Action {
        self.state.entry()
    }
}

#[derive(Clone, Debug)]
pub struct TinyParser<'a> {
    pub state: State,
    pub bytes: &'a [u8],
    pub pos: usize,
}
impl<'a> TinyParser<'a> {
    /// Creates a new parser from a string slice.
    pub fn new(input: &'a [u8]) -> Self {
        Self {
            state: State::Ground,
            bytes: input,
            pos: 0,
        }
    }

    pub fn with(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub fn iter(&mut self) -> &mut Self {
        self.into_iter()
    }

    pub fn remaining(&self) -> &[u8] {
        &self.bytes[self.pos..]
    }

    pub fn is_done(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    pub fn clear(&mut self) {
        self.pos = 0;
        self.state = State::Ground;
    }
}

impl<'a> Iterator for TinyParser<'a> {
    type Item = Step;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.bytes.len() {
            return None;
        }
        
        let prev_state = self.state;
        let byte = self.bytes[self.pos];

        let (next_state, action) = self.state.transition(byte);
        // Update parser state *after* capturing the “before” values
        self.state = next_state;
        self.pos += 1;

        Some(Step {
            byte,
            prev_state,
            state: next_state,
            action,
        })
    }
}