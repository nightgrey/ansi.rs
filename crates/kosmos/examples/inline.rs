//! Inline mode: the UI renders at the prompt instead of the alternate
//! screen, its height follows the content, and everything survives in the
//! scrollback — submitted lines land *above* the live region via
//! `insert_above`, and on exit the shell resumes on a fresh line below.
//!
//! Type to grow the region (text wraps), Backspace to shrink it, Enter to
//! submit the line into the history above, Escape/Ctrl+C to quit.

use crate::DocumentProgram;
use ansi::events::{Event, KeyEventKind};
use ansi::{Color, Key, Meta, escape};
use kosmos::*;
use std::io;
use terminal::tty;

fn main() -> io::Result<()> {
    let mut tty = tty().lock();
    escape!(&mut tty, ansi::EraseDisplayToEnd, ansi::Home)?;
    let mut program = DocumentProgram::inline()?;

    let document = program.runtime().document_mut();
    document.map_layout(document.root(), |layout| layout.color(Color::White));
    document.insert(
        Element::Span("── inline demo — type · enter submits · esc quits ──")
            .color(Color::BrightBlack),
    );
    let body = document.insert(Element::Span("▌").color(Color::BrightBlue));

    let mut line = String::new();
    program.run(|runtime, event| {
        escape!(&mut tty, ansi::EraseLineToStart).unwrap();

        let Event::Key(k) = &event else {
            return Tick::Continue;
        };
        if k.kind != KeyEventKind::Down {
            return Tick::Continue;
        }
        match &k.key {
            Key::Escape => return Tick::Quit,
            Key::Char('c' | 'd') if k.meta.contains(Meta::Ctrl) => return Tick::Quit,
            Key::Char(c) => line.push(*c),
            Key::Space => line.push(' '),
            Key::Backspace => {
                line.pop();
            }
            Key::Enter => {
                if !line.is_empty() {
                    runtime.insert_above(&format!("· {line}"));
                    line.clear();
                }
            }
            _ => return Tick::Continue,
        }
        runtime
            .document_mut()
            .map(body, |e| e.text(format!("{line}▌")));
        Tick::Draw
    })
}
