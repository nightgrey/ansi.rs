use crate::parser::{Action, State};
use std::marker::Destruct;
use std::num::NonZero;

pub struct InlineParser<'a> {
    pub state: State,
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

    pub fn clear(&mut self) {
        self.pos = 0;
        self.state = State::Ground;
    }
}

#[derive(Debug)]
pub struct Transition<'a> {
    pub state: State,
    pub action: Action,
    pub bytes: &'a [u8],
    pub pos: usize,
}
impl<'a> Transition<'a> {
    pub fn byte(&self) -> u8 {
        self.bytes[self.pos]
    }
}
impl<'a> Iterator for InlineParser<'a> {
    type Item = Transition<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.bytes.len() {
            return None;
        }

        let byte = self.bytes[self.pos];
        let (next_state, next_action) = self.state.transition(byte);
        let context = Transition {
            state: next_state,
            action: next_action,

            bytes: self.bytes,
            pos: self.pos,
        };
        self.pos += 1;
        self.state = next_state;
        Some(context)
    }


    fn count(self) -> usize
    where
        Self: Sized + Destruct,
        Self::Item: Destruct,
    {
        self.bytes.len() - self.pos
    }

    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        let next_pos = self.pos + n;
        let len = self.bytes.len();
        if next_pos <= len {
            self.pos = next_pos;
            Ok(())
        } else {
            Err(unsafe { NonZero::new_unchecked(len - self.pos) })
        }
    }
}

#[test]
fn qwe() {
    let iter = InlineParser::new(b"abc");
    for context in iter {}
}
