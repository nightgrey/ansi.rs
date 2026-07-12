//! Eyeball the `Buffer::debug()` view: `cargo run -p ui --example debug_view`

use ansi::styled::Styled;
use ansi::{Attribute, Color, Style};
use kosmos::{Buffer, Cell};

fn main() {
    let title = Style {
        attributes: Attribute::Bold | Attribute::Italic,
        foreground: Color::Red,
        background: Color::Rgb(255, 255, 255),
    };
    let accent = Style {
        attributes: Attribute::None,
        foreground: Color::None,
        background: Color::Blue,
    };

    let mut rows: Vec<Vec<Cell>> = Vec::new();
    // row 0: styled title text
    rows.push(
        "Hello World"
            .chars()
            .map(|c| Cell::new(c).replaced(title))
            .collect(),
    );
    // row 1: an x, then a styled blank span
    let mut row1 = vec![Cell::new('x')];
    row1.extend(vec![Cell::EMPTY.replaced(accent); 6]);
    row1.extend(vec![Cell::EMPTY; 4]);
    rows.push(row1);
    // rows 2..=4: blank
    rows.extend((0..3).map(|_| vec![Cell::EMPTY; 11]));
    // row 5: wide graphemes + a rule
    let mut row5 = vec![
        Cell::new('世'),
        Cell::CONTINUATION,
        Cell::new('界'),
        Cell::CONTINUATION,
    ];
    row5.extend("─".repeat(7).chars().map(|c| Cell::new(c)));
    rows.push(row5);

    let buffer = Buffer::from_grid(rows);
    println!("{}", buffer.debug());
}
