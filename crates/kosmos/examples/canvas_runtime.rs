use ansi::{Color, EraseDisplay, Home, Mode, ResetMode, St, Style, escape};
use geometry::Rect;
use kosmos::*;
use std::io::{self};

fn main() -> io::Result<()> {
    let mut stdout = io::stdout();
    escape!(&mut stdout, ResetMode(Mode::TextCursor), EraseDisplay, Home)?;

    let mut runtime = CanvasRuntime::new(55, 20, &mut stdout);
    let mut context = runtime
        .context()
        .background(Color::BrightBlack)
        .rect(Rect::new(0, 0, 20, 20))?
        .bold()
        .text((10, 10), "Hello World!");

    runtime.render()?;

    Ok(())
}
