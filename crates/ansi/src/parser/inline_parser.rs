use std::marker::Destruct;
use std::num::NonZero;
use crate::parser::{Action, State};

pub struct InlineParser<'a> {
    pub state: State,
    pub bytes: &'a [u8],
    pub i: usize,
}

impl<'a> InlineParser<'a> {
    /// Creates a new parser from a string slice.
    pub fn new(input: &'a [u8]) -> Self {
        Self {
            state: State::Ground,
            bytes: input,
            i: 0,
        }
    }

    pub fn with(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub fn remaining(&self) -> &[u8] {
        &self.bytes[self.i..]
    }

    pub fn clear(&mut self) {
        self.i = 0;
        self.state = State::Ground;
    }
}

#[derive(Debug)]
pub struct Next<'a> {
    pub state: State,
    pub action: Action,
    pub byte: u8,
    pub i: usize,
    pub bytes: &'a [u8],
}

impl<'a> Iterator for InlineParser<'a> {
    type Item = Next<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.i >= self.bytes.len() {
            return None;
        }

        let byte = self.bytes[self.i];
        let (next_state, next_action) = self.state.transition(byte);
        let context = Next {
            state: next_state,
            action: next_action,
            byte,
            i: self.i,
            bytes: self.bytes,
        };
        self.i += 1;
        self.state = next_state;
        Some(context)
    }

    fn count(self) -> usize
    where
        Self: Sized + Destruct,
        Self::Item: Destruct,
    {
        self.bytes.len() - self.i
    }

    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        if self.i + n <= self.bytes.len() {
            self.i += n;
            Ok(())
        } else {
            Err(NonZero::new(n).unwrap())
        }
    }
}

#[test]
fn qwe() {
    let iter = InlineParser::new(b"abc");
        for context in iter {

    }

}