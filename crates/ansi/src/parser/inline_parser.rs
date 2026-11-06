use std::ops::{ControlFlow, Index};
use std::sync::Arc;
use derive_more::{Deref, DerefMut, Index};
use super::skip::*;
use crate::parser::{Action, State};

#[derive(Clone, Debug, Index)]
pub struct InlineParser<'a> {
    pub state: State,
    #[index]
    pub bytes: &'a [u8],
    pub pos: usize,
}

impl<'a> InlineParser<'a> {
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


    /// Skips ground data and returns the number of bytes advanced.
    ///
    /// Sets the current position to the end of the skipped data.
    fn skip_ground(&mut self) -> usize {
        let len = skip_ground(&self.bytes[self.pos..]);

        if len > 0 {
            self.pos = (self.pos + len).min(self.bytes.len());
        }

        len
    }

    /// Skips DCS data and returns the number of bytes advanced.
    fn skip_dcs_data(&mut self) -> usize {
        let len = skip_dcs_data(&self.bytes[self.pos..]);

        if len > 0 {
            self.pos = (self.pos + len).min(self.bytes.len());
        }

        len
    }

    /// Skips OSC data and returns the number of bytes advanced.
    fn skip_osc_data(&mut self) -> usize {
        let len = skip_osc_data(&self.bytes[self.pos..]);

        if len > 0 {
            self.pos = (self.pos + len).min(self.bytes.len());
        }

        len
    }
}

impl<'a> Iterator for InlineParser<'a> {
    type Item = Transition;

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

        Some(Transition {
            byte,
            prev: prev_state,
            next: next_state,
            action,
        })
    }
}

/// One state-machine transition produced by [`InlineParser`].
#[derive(Clone, Debug)]
pub struct Transition {
    pub byte: u8,
    pub action: Action,
    pub next: State,
    pub prev: State,
}

impl Transition {
    pub fn exit(&self) -> Action {
        self.prev.exit()
    }
    pub fn entry(&self) -> Action {
        self.next.entry()
    }
}
