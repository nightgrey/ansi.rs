//! The kosmos gallery: one flat example exercising the retained-mode
//! surface — `Document`, `Element`, `Stylize`, `Layers` — from building
//! the tree to the painted buffer.
//!
//! It paints into a `Buffer` and prints the human-oriented debug view
//! rather than driving `App`: the wire stage (presenter → encoder) is
//! covered by the SimTerm oracle, and the fullscreen `App` demo returns
//! with the paint-path fix (see ROADMAP.md, "known pre-existing
//! failures").

use std::io;
use std::io::stdout;
use std::thread::sleep;
use std::time::Duration;
use ansi::{escape, Color, Write};
use geometry::{Bounded, Rect, Size};
use kosmos::{RenderSource, Arena, Border, Document, Element, Layer, Space, Spacing, Stylize, Encoder, Renderer, Canvas, BufferPainter, BufferSurface, FrameContext, Geometry, Mode, App, AppOptions};
use tree::At;

fn main() -> io::Result<()> {

    let mut stdout = stdout();
    escape!(&mut stdout, ansi::Mode::AlternateScreen.set(), ansi::Mode::TextCursor.reset())?;
    let mut app = App::new(Document::new(), stdout.lock(), AppOptions::new().mode(Mode::Fullscreen).size(Size::new(80, 24)))?;

    let mut document = app.source_mut();

    // Three strata over one tree: the modal is the *first* child inserted
    // and still paints last; a z:20 badge cuts through the z:10 modal.
    let modal_layer = document.push_layer(Layer::new().z(10));
    let badge_layer = document.push_layer(Layer::new().z(20));

    let root = document.root_id();
    let panel = document.insert_at(
        Element::div()
            .w(40)
            .h(8)
            .p(1)
            .border(Border::Rounded)
            .flex_col()
            .gap(1),
        At::Child(root),
    );
    document.insert_at(
        Element::span("kosmos gallery").bold().fg(Color::Green),
        At::Child(panel),
    );
    document.insert_at(Element::div().w(38).h(1).bg(Color::Blue), At::Child(panel));
    document.insert_at(
        Element::span("a Document tree, laid out by taffy, painted into a Buffer").italic(),
        At::Child(panel),
    );

    let modal = document.insert_at(
        Element::div()
            .absolute()
            .top(5)
            .left(12)
            .w(20)
            .h(3)
            .border(Border::Solid)
            .bg(Color::Red),
        At::Child(root),
    );
    document.insert_at(Element::span("a modal").fg(Color::White), At::Child(modal));
    document.assign(modal, modal_layer);

    let badge = document.insert_at(
        Element::div()
            .absolute()
            .top(4)
            .left(16)
            .w(12)
            .h(1)
            .bg(Color::Yellow),
        At::Child(root),
    );
    document.insert_at(
        Element::span("z: 20").fg(Color::Black).bold(),
        At::Child(badge),
    );
    document.assign(badge, badge_layer);
    app.resize(Size::new(80, 24));

    app.measure()?;
    app.frame()?;

    sleep(Duration::from_millis(1000));
    Ok(())
}
