use ansi::{Color, EraseDisplay, Home, Mode, ResetMode, St, Style, escape};
use geometry::Rect;
use kosmos::*;
use std::io::{self, stdout, Write   };

fn main() -> io::Result<()> {
    let mut stdout = stdout();
    escape!(&mut stdout, ResetMode(Mode::TextCursor), EraseDisplay, Home)?;

    let mut runtime = CanvasRuntime::new(55, 20, &mut stdout);
    let mut context = runtime.context()
        .background(Color::BrightBlack)
        .rect(Rect::bounds(0, 0, 20, 20))?
        .bold()
        .line((10, 10), "Hello World!")?;

    runtime.render()?;

    Ok(())
}
