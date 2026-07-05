use ansi::{Color, EraseDisplay, Home, Mode, Reset, Style, escape};
use geometry::Rect;
use std::io::{self};
use ui::*;

fn main() -> io::Result<()> {
    let mut stdout = io::stdout();
    escape!(
        &mut stdout,
        Reset(Mode::TextCursorEnable),
        EraseDisplay,
        Home
    )?;

    let mut runtime = CanvasRuntime::new(55, 20, &mut stdout);
    let mut context = runtime
        .context()
        .style(Layout::new().background(Color::BrightBlack))
        .rect(Rect::new(0, 0, 20, 20))?
        .style(Layout::new().bold())
        .text((10, 10), "Hello World!");

    runtime.render()?;

    Ok(())
}
