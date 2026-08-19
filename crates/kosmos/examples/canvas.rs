use ansi::Mode::TextCursor;
use ansi::{Color, EraseDisplay, Event, Key, Meta, ResetMode, escape};
use geometry::{Bounded, Size};
use kosmos::next::CanvasApp;
use kosmos::next::{App, AppOptions, Canvas};
use kosmos::*;
use std::io::{self, BufWriter, stdout};
use std::thread::sleep;
use std::time::Duration;
use terminal::SessionOptions;
use terminal::ops::TerminalOps;
use tree::At;
/*
fn  input() -> io::Result<()> {
    let mut program = App::new(Document);

    let document = program.runtime().document_mut();
    document.map_style(document.root_id(), |style| style.color(Color::White));
    document.insert(
        Element::Span("── inline demo — type · enter submits · esc quits ──")
            .color(Color::BrightBlack),
    );
    let body = document.insert(Element::Span("▌").color(Color::BrightBlue));

    let mut line = String::new();
    program.run(|runtime, event| {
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

    Ok(())
}

fn document() -> io::Result<()> {
    // let mut stdout = io::stdout();
    // escape!(&mut stdout, ResetMode(Mode::TextCursor))?;
    //
    // let mut engine = DocumentRuntime::new(55, 20, &mut stdout);
    // let document = engine.document_mut();
    //
    // // Two strata above the base. Everything unassigned stays in
    // // `Layers::base()`, which is `z: 0`.
    // let overlay = document.push_layer(Layer::new().with_z(10));
    // let badge = document.push_layer(Layer::new().with_z(20));
    //
    // document.map(document.root_id(), |div| {
    //     div.flex()
    //         .flex_col()
    //         .items_center()
    //         .justify_center()
    //         .background(Color::Rgb(0, 0, 255))
    //         .border(Border::Solid)
    //         .color(Color::White)
    // });
    //
    // // ── overlay (z 10) ───────────────────────────────────────────────────
    // // First in the tree, last but one to paint.
    // let modal = document.insert(
    //     Element::Div()
    //         .absolute()
    //         .top(4)
    //         .left(8)
    //         .w(38)
    //         .h(9)
    //         .flex()
    //         .flex_col()
    //         .items_center()
    //         .justify_center()
    //         .background(Color::Rgb(40, 0, 60))
    //         .border(Border::Rounded)
    //         .color(Color::White),
    // );
    // document.assign(modal, overlay);
    //
    // // Assignment is inherited, so the modal's contents come along without
    // // being tagged themselves.
    // document.insert_at(
    //     Element::Span("Overlay").bold().color(Color::Yellow),
    //     At::Child(modal),
    // );
    // document.insert_at(
    //     Element::Span("inserted first, painted over").mt(1),
    //     At::Child(modal),
    // );
    //
    // // ── badge (z 20) ─────────────────────────────────────────────────────
    // // A separate stratum, so it lands on top of the overlay even though it is
    // // a sibling of the base content rather than a child of the modal. It is
    // // placed over the modal's top-right corner so the win is visible.
    // let badge_box = document.insert(
    //     Element::Span(" z: 20 ")
    //         .absolute()
    //         .top(4)
    //         .left(38)
    //         .background(Color::Rgb(200, 40, 40))
    //         .color(Color::White)
    //         .bold(),
    // );
    // document.assign(badge_box, badge);
    //
    // // ── base (z 0) ───────────────────────────────────────────────────────
    // // Last in the tree, still painted first — the overlays cover it.
    // document.insert(Element::Span("~ 肏 ~").bold());
    //
    // document.insert(
    //     Element::Span("Mystical")
    //         .m(4)
    //         .color(Color::Red)
    //         .border(Border::Solid)
    //         .py(1)
    //         .bold(),
    // );
    //
    // document.insert(Element::Span("Debug"));
    //
    // engine.render()?;
    //
    Ok(())
}

fn paragraph() -> io::Result<()> {
     let mut stdout = io::stdout();
     escape!(&mut stdout, EraseDisplay, ResetMode(TextCursor))?;

     let mut engine = DocumentRuntime::new(44, 18, &mut stdout);
     let document = engine.document_mut();
     let root = document.root_mut().px(1).py(2).color(Color::White);

     // Mixed-style runs wrap as one flowing text, not as separate boxes.
     let flowing = document.insert(Element::Paragraph().border(Border::Solid).py(1));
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
*/
fn main() -> io::Result<()> {
    let mut out = stdout();
    //
    // escape!(&mut out, ansi::Mode::TextCursor.reset(), ansi::EraseDisplay)?;
    // let mut app = App::new_with_out(Canvas::new(20, 20), BufWriter::new(out), AppOptions::default().size(Size::new(20, 20)));
    //
    //
    // dbg!(app.renderer.measure(Spacing::default()));
    // let mut canvas = app.renderer.source_mut();
    // // // A canvas records a display list; the renderer rasterizes it into the back
    // // // buffer and the presenter diffs from there. Drawing uses the same context
    // // // API as painting straight into a buffer — only the destination differs.
    // // canvas.draw(|ctx| {
    // //     ctx.background(Color::Red)
    // //         .color(Color::Green)
    // //         .border(Border::Solid)
    // //         .rect(None)?
    // //         .color(Color::BrightWhite)
    // //         .text((1, 1), &format!("{:?}", Size::new(20, 20)))?;
    // //     Ok(())
    // // })?;
    // //
    // // app.frame().unwrap();
    //
    // sleep(Duration::from_millis(5000));
    // escape!(
    //     &mut stdout(),
    //     ansi::CursorPosition(0, 0),
    //     ansi::EraseDisplayToEnd
    // )?;
    Ok(())
}
