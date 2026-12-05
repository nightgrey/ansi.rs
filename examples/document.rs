//! The kosmos gallery: one flat example exercising the retained-mode
//! surface — `Document`, `Element`, `Stylize`, `Layers` — from building
//! the tree to the bytes on the wire, driven by `App`.
//!
//! The immediate-mode counterpart is `canvas.rs`.

use ansi::{Color, Key, KeyEventKind, Meta};
use main::{
    BorderStyle, Compositor, CompositorError, CompositorOptions, Document, Element, Layer,
    LayoutStyled,
};
use std::io;
use std::io::stdout;
use std::process::exit;
use terminal::events;
use tree::At;

fn main() -> io::Result<()> {
    let mut stdout = stdout();
    let mut app = Compositor::new(stdout.lock(), CompositorOptions::default())?;

    let mut document = Document::new();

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
            .border(BorderStyle::Rounded)
            .flex_col()
            .gap(1),
        At::Child(root),
    );
    document.insert_at(
        Element::span("kosmos gallery")
            .bold()
            .foreground(Color::Green),
        At::Child(panel),
    );
    document.insert_at(
        Element::div().w(38).h(1).background(Color::Blue),
        At::Child(panel),
    );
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
            .border(BorderStyle::Solid)
            .background(Color::Red),
        At::Child(root),
    );
    document.insert_at(
        Element::span("a modal").foreground(Color::White),
        At::Child(modal),
    );
    document.assign(modal, modal_layer);

    let badge = document.insert_at(
        Element::div()
            .absolute()
            .top(4)
            .left(16)
            .w(12)
            .h(1)
            .background(Color::Yellow),
        At::Child(root),
    );
    document.insert_at(
        Element::span("z: 20").foreground(Color::Black).bold(),
        At::Child(badge),
    );
    document.assign(badge, badge_layer);
    app.try_draw(|mut frame| -> Result<_, CompositorError> {
        // document.paint_into(frame.surface())
        todo!()
    })?;

    wait_for_ctrl_c()
}

/// Blocks until Ctrl+C, ignoring every other event.
fn wait_for_ctrl_c() -> io::Result<()> {
    // A blocking wait, for the same reason as in `immediate.rs`: polling
    // `try_read` in a loop would spin, and a timed `find` would wake up with
    // nothing to do.

    loop {
        if let Some(event) = events().poll(None, |event| {
            event.key().is_some_and(|key| {
                key.kind == KeyEventKind::Down
                    && key.key == Key::Char('c')
                    && key.meta.contains(Meta::Ctrl)
            })
        })? {
            exit(0);
        }
    }
    Ok(())
}
