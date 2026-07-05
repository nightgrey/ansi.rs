use ansi::events::Event;
use ansi::events::KeyKind;
use ansi::{Code, Color, EraseDisplay, Events, Meta, Mode, Reset, escape};
use std::io::{self, Read};
use std::sync::mpsc;
use std::thread;
use std::thread::sleep;
use std::time::Duration;
use ui::*;

fn main() -> io::Result<()> {
    let mut stdout = &mut io::stdout();

    // Hide the cursor while the demo runs; the cleanup block restores it.
    escape!(&mut stdout, Reset(Mode::TextCursorEnable), EraseDisplay)?;

    let mut engine = DocumentRuntime::new(55, 20, stdout);

    let mut e = &mut engine;

    let mut text_id = e
        .document_mut()
        .insert(Element::Span("Waiting for input..."));
    // Pump stdin on a background thread so the render loop can keep its
    // 30fps cadence without blocking on a read. Each chunk of raw input
    // bytes is forwarded to the main loop, where `Decoded` turns them
    // into `Event`s.
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut stdin = io::stdin();
        let mut buf = [0u8; 1024];
        loop {
            match stdin.read(&mut buf) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break; // main loop exited
                    }
                }
                Err(_) => break,
            }
        }
    });

    let mut input = Vec::new();
    loop {
        // Drain whatever input has arrived since the last frame.
        while let Ok(chunk) = rx.try_recv() {
            input.extend_from_slice(&chunk);
        }

        if !input.is_empty() {
            for event in Events::new(&input) {
                e.document_mut().set(
                    text_id,
                    Element::Span(format!("{:?}", event)).background(Color::Rgb(0, 0, 255)),
                );
                if is_exit(&event) {
                    break;
                }
            }
        }

        e.render()?;
        sleep(Duration::from_millis(33));
    }

    Ok(())
}

/// Exit the demo on Escape, Ctrl+C, or Ctrl+D.
fn is_exit(event: &Event) -> bool {
    match event {
        Event::Key(k) if k.kind == KeyKind::Down => match &k.code {
            Code::Escape => true,
            Code::Char('c') if k.meta.contains(Meta::Ctrl) => true,
            Code::Char('d') if k.meta.contains(Meta::Ctrl) => true,
            _ => false,
        },
        _ => false,
    }
}
