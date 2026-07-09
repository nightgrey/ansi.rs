//! Paragraphs: styled spans flowing as one wrapped, aligned text.
//!
//! ```sh
//! cargo run -p ui --example paragraph
//! ```

use ansi::{Color, Mode, Reset, escape, EraseDisplay, Home, EraseDisplayToEnd, EraseLineToStart};
use std::io::{self};
use ansi::Mode::TextCursor;
use tree::At;
use ui::*;

fn main() -> io::Result<()> {
    let mut stdout = io::stdout();
    escape!(&mut stdout, EraseDisplay, Reset(TextCursor))?;

    let mut engine = DocumentRuntime::new(44, 18, &mut stdout);
    let document = engine.document_mut();
    document.map_root(|root| {
        root.padding((1, 2)).color(Color::White)
    });

    // Mixed-style runs wrap as one flowing text, not as separate boxes.
    let flowing = document.insert(Element::Paragraph().border(Border::Solid).padding((0, 1)));
    document.insert_at(
        Element::Span("The quick brown fox jumps over "),
        At::Child(flowing),
    );
    document.insert_at(
        Element::Span("the lazy dog").bold().color(Color::Red),
        At::Child(flowing),
    );
    document.insert_at(
        Element::Span(" — and 肏肏肏 wide graphemes wrap without splitting."),
        At::Child(flowing),
    );

    // Alignment is per line, against the content box.
    let centered = document.insert(Element::Paragraph().text_center().color(Color::BrightBlack));
    document.insert_at(
        Element::Span("centered\nover two lines"),
        At::Child(centered),
    );

    let right = document.insert(Element::Paragraph().text_right());
    document.insert_at(Element::Span("flush "), At::Child(right));
    document.insert_at(
        Element::Span("right").underline().color(Color::Cyan),
        At::Child(right),
    );

    engine.render()?;

    Ok(())
}
