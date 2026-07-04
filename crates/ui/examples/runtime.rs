use ansi::{Color, Mode, escape, Reset};
use std::io::{self};
use ui::*;

fn main() -> io::Result<()> {
    let mut stdout = io::stdout();
    escape!(&mut stdout, Reset(Mode::TextCursorEnable));

    let mut engine = Runtime::new(55, 20, &mut stdout);
    let document = engine.document_mut();
    document.set_root(
        Element::Div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .background(Color::Rgb(0, 0, 255))
            .border(Border::Solid)
            .color(Color::White),
    );

    document.insert(Element::Span("~ 肏 ~").bold());

    document.insert(
        Element::Span("Mystical")
            .margin((4, 4))
            .color(Color::Red)
            .border(Border::Solid)
            .padding((0, 1))
            .bold(),
    );

    let debug = document.insert(Element::Span("Debug"));

    engine.render()?;

    Ok(())
}
