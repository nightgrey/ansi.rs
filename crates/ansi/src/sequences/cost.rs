use super::{SetCursorStyle, CursorPosition, CursorBackward, CursorDown, CursorForward, CursorUp, CursorHorizontalAbsolute, HorizontalPositionAbsolute, VerticalPositionAbsolute, Home, EraseLineToEnd, EraseLineToStart, EraseCharacter, InsertCharacter, DeleteCharacter, Repeat, ReverseIndex};

/// Byte-length calculation for escape sequences.
///
/// This is the static dual of `Escape`—`cost()` must return the exact
/// number of bytes that `escape()` would write.
pub trait CostModel {
    fn cost(&self) -> usize;
}

pub struct Cost<T: CostModel>(pub T);

impl<T: CostModel + Copy + PartialEq> PartialEq for Cost<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        if self.0 == other.0 {
            return true;
        }

        self.0.cost() == other.0.cost()
    }
}

impl<T: CostModel> CostModel for Cost<T> {
    #[inline]
    fn cost(&self) -> usize {
        self.0.cost()
    }
}

impl CostModel for u8 {
    #[inline]
    fn cost(&self) -> usize {
        match self {
            0..10 => 1,
            10..100 => 2,
            _ => 3,
        }
    }
}
impl CostModel for u16 {
    #[inline]
    fn cost(&self) -> usize {
        let mut v = *self;

        if v == 0 {
            return 1;
        }
        let mut count = 0;
        while v > 0 {
            count += 1;
            v /= 10;
        }
        count
    }
}

/// Cost of a CSI sequence that moves the cursor relative to its current position.
#[inline(always)]
fn relative_cursor_cost(n: u16) -> usize {
    match n {
        0 => 0,
        1 => 3,
        // CSI Pn X — the parameter is written verbatim (no 1-based shift).
        n => 2 + n.cost() + 1,
    }
}

impl CostModel for SetCursorStyle {
    fn cost(&self) -> usize {
        2 + 1 + 1 + 1
    }
}

impl CostModel for CursorPosition {
    fn cost(&self) -> usize {
        // CSI Pl ; Pc H  →  \x1B [ digits ; digits H
        2 + (self.0 + 1).cost() + 1 + (self.1 + 1).cost() + 1
    }
}

impl CostModel for CursorBackward {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.value())
    }
}

impl CostModel for CursorDown {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.value())
    }
}

impl CostModel for CursorForward {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.value())
    }
}

impl CostModel for CursorUp {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.value())
    }
}

impl CostModel for CursorHorizontalAbsolute {
    fn cost(&self) -> usize {
        3 + (self.0.saturating_add(1)).cost()
    }
}

impl CostModel for HorizontalPositionAbsolute {
    fn cost(&self) -> usize {
        // \x1B [ digits `
        2 + (self.0 + 1).cost() + 1
    }
}

impl CostModel for VerticalPositionAbsolute {
    fn cost(&self) -> usize {
        // \x1B [ digits d
        2 + (self.0 + 1).cost() + 1
    }
}

impl CostModel for Home {
    fn cost(&self) -> usize {
        3 // \x1B [ H
    }
}

impl CostModel for EraseLineToEnd {
    fn cost(&self) -> usize {
        3 // \x1B [ K
    }
}

impl CostModel for EraseLineToStart {
    fn cost(&self) -> usize {
        4 // \x1B [ 1 K
    }
}

impl CostModel for EraseCharacter {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            // \x1B [ digits X — the count is written verbatim, even for 1
            n => 2 + (n as u16).cost() + 1,
        }
    }
}

impl CostModel for InsertCharacter {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            // \x1B [ digits @ — the count is written verbatim, even for 1
            n => 2 + (n as u16).cost() + 1,
        }
    }
}

impl CostModel for DeleteCharacter {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            // \x1B [ digits P — the count is written verbatim, even for 1
            n => 2 + (n as u16).cost() + 1,
        }
    }
}

impl CostModel for Repeat {
    fn cost(&self) -> usize {
        // \x1B [ digits b — the count is written verbatim
        2 + (self.0 as u16).cost() + 1
    }
}

impl CostModel for ReverseIndex {
    fn cost(&self) -> usize {
        2 // \x1B M
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escape::{Escape, Fmt, Write};

    macro_rules! assert_cost {
        (@$sequence:expr) => {
            let actual = $sequence.cost();
            let expected = {
                let mut str = String::new();
                str.write_escape($sequence).and_then(|_| Ok(str.len())).unwrap()
            };
            let label = $sequence;
            assert_eq!(actual, expected, "Cost of {label:?} expected to be {expected}, but was {actual}");
        };
        ($sequences:expr) => {
            for seq in $sequences {
                assert_cost!(@seq);
            }
        };
    }

    // Representative parameter values covering edge cases:
    // 0 (n=0 no-op), 1 (short form), 9 (1 digit), 10 (2 digits), 100 (3 digits)
    const PARAMS: &[u16] = &[0, 1, 2, 5, 9, 10, 42, 99, 100, 999];

    #[test]
    fn cursor_position_cost() {
        assert_cost!(
            PARAMS
                .iter()
                .flat_map(|&r| PARAMS.iter().map(move |&c| CursorPosition(r, c)))
        );
    }

    #[test]
    fn cursor_up_cost() {
        assert_cost!(PARAMS.iter().map(|&n| CursorUp(n)));
    }

    #[test]
    fn cursor_down_cost() {
        assert_cost!(PARAMS.iter().map(|&n| CursorDown(n)));
    }

    #[test]
    fn cursor_forward_cost() {
        assert_cost!(PARAMS.iter().map(|&n| CursorForward(n)));
    }

    #[test]
    fn cursor_backward_cost() {
        assert_cost!(PARAMS.iter().map(|&n| CursorBackward(n)));
    }

    #[test]
    fn vertical_position_absolute_cost() {
        assert_cost!(PARAMS.iter().map(|&n| VerticalPositionAbsolute(n)));
    }

    #[test]
    fn horizontal_position_absolute_cost() {
        assert_cost!(PARAMS.iter().map(|&n| HorizontalPositionAbsolute(n)));
    }

    #[test]
    fn home_cost() {
        assert_cost!(@Home);
    }

    #[test]
    fn reverse_index_cost() {
        assert_cost!(@ReverseIndex);
    }

    #[test]
    fn erase_line_to_end_cost() {
        assert_cost!(@EraseLineToEnd);
    }

    #[test]
    fn erase_line_to_start_cost() {
        assert_cost!(@EraseLineToStart);
    }

    #[test]
    fn erase_character_cost() {
        assert_cost!(PARAMS.iter().map(|&n| EraseCharacter(n as usize)));
    }

    #[test]
    fn insert_character_cost() {
        assert_cost!(PARAMS.iter().map(|&n| InsertCharacter(n as usize)));
    }

    #[test]
    fn delete_character_cost() {
        assert_cost!(PARAMS.iter().map(|&n| DeleteCharacter(n as usize)));
    }

    #[test]
    fn repeat_cost() {
        assert_cost!(PARAMS.iter().map(|&n| Repeat(n as usize)));
    }

    #[test]
    fn set_cursor_style_cost() {
        assert_cost!([
            SetCursorStyle::Default,
            SetCursorStyle::BlinkBlock,
            SetCursorStyle::SteadyBlock,
            SetCursorStyle::BlinkUnderline,
            SetCursorStyle::SteadyUnderline,
        ]);
    }
}
