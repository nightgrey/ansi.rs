//! The next-generation frame pipeline.
//!
//! > **Mode is policy. Geometry is the solved result.**
//!
//! ```text
//! Program ──► Renderer ──► Presenter ──► Encoder ──► tty
//! control     compose       diff         bytes
//! ```
//!
//! Each stage reads the same solved [`Geometry`], passed by reference every
//! frame, and keeps only its own belief about the terminal. `Screen` is
//! branched on in exactly two places, both named: [`Geometry::solve`] /
//! [`Geometry::space`] for layout, and [`Anchor`] for addressing.
//!
//! See `README.md` for the design record.
//!
//! Reachable as `kosmos::next::*` while it is built out; the crate root still
//! re-exports the current pipeline.

mod common;
mod draw;
mod encoder;
mod error;
mod geometry;
mod layer;
mod presenter;
mod program;
mod renderer;
mod tracked;

pub use common::*;
pub use draw::*;
pub use encoder::*;
pub use error::*;
pub use geometry::*;
pub use layer::*;
pub use presenter::*;
pub use program::*;
pub use renderer::*;
pub use tracked::*;

#[cfg(test)]
mod tests {
    use ::geometry::Size;

    use super::*;
    use crate::{Document, Element};

    fn program(width: u16, height: u16) -> Program<Document<'static>, Vec<u8>> {
        let mut program = Program::new(Document::new(), Vec::new());
        program.resize(Size::new(width, height));
        program
    }

    fn frame(program: &mut Program<Document<'static>, Vec<u8>>) -> String {
        program.encoder.out.clear();
        program.frame().unwrap();
        String::from_utf8(program.encoder.out.clone()).unwrap()
    }

    #[test]
    fn a_fullscreen_frame_paints_the_document_and_the_next_one_is_silent() {
        let mut program = program(20, 4);
        program.renderer.layers[0]
            .content
            .insert(Element::Span("hello"));

        let first = frame(&mut program);
        assert!(first.contains("hello"), "{first:?}");
        assert!(first.contains("\x1b["), "addressed absolutely: {first:?}");

        // Nothing changed: the front buffer models the screen, the diff is
        // empty, and the pen belief survives the frame boundary.
        assert_eq!(frame(&mut program), "", "a clean frame costs no bytes");
    }

    #[test]
    fn only_the_changed_cells_are_redrawn() {
        let mut program = program(20, 4);
        let body = program.renderer.layers[0]
            .content
            .insert(Element::Span("hello"));
        frame(&mut program);

        program.renderer.layers[0]
            .content
            .set(body, Element::Span("hellX"));
        let second = frame(&mut program);
        assert!(second.contains('X'), "{second:?}");
        assert!(
            !second.contains("hell"),
            "the prefix is untouched: {second:?}"
        );
    }

    #[test]
    fn a_resize_repaints_in_full() {
        let mut program = program(20, 4);
        program.renderer.layers[0]
            .content
            .insert(Element::Span("hello"));
        frame(&mut program);

        program.resize(Size::new(30, 6));
        let resized = frame(&mut program);
        // The screen model is dropped on an extent change: everything the
        // frame covers is re-stated, because nothing about the terminal's
        // contents can be believed through a reflow.
        assert!(resized.contains("hello"), "{resized:?}");
        assert_eq!(program.renderer.back().width(), 30);
    }

    #[test]
    fn an_inline_viewport_follows_its_content() {
        let mut program = Program::inline(Document::new(), Vec::new(), 5);
        program.resize(Size::new(20, 10));
        let body = program.renderer.layers[0]
            .content
            .insert(Element::Span("one\ntwo"));

        frame(&mut program);
        assert_eq!(
            program.geometry.size(),
            Size::new(20, 2),
            "two hard-broken lines shrink-wrap to two rows"
        );

        program.renderer.layers[0]
            .content
            .set(body, Element::Span("one\ntwo\nthree\nfour\nfive\nsix"));
        frame(&mut program);
        assert_eq!(
            program.geometry.size(),
            Size::new(20, 5),
            "capped by the mode, not by the content"
        );
    }

    #[test]
    fn layers_composite_in_z_order() {
        let mut base = Document::new();
        base.insert(Element::Span("aaaa"));
        let mut overlay = Document::new();
        overlay.insert(Element::Span("bb"));

        let renderer = Renderer::with_layers(vec![
            Layer::new(base).with_z(0),
            Layer::new(overlay)
                .with_z(1)
                .with_sizing(Sizing::Fixed(::geometry::Bounds::new(
                    ::geometry::Point::new(1, 0),
                    Size::new(2, 1),
                ))),
        ]);
        let mut program = Program::with_renderer(renderer, Vec::new());
        program.resize(Size::new(8, 2));
        program.frame().unwrap();

        let row: String = program
            .renderer
            .front()
            .get_row(0)
            .iter()
            .map(|cell| cell.as_str(&program.arena).to_string())
            .collect();
        assert_eq!(row.trim_end(), "abba", "the overlay wins where it covers");
    }

    #[test]
    fn an_invisible_layer_paints_nothing() {
        let mut document = Document::new();
        document.insert(Element::Span("hidden"));
        let mut program = Program::new(document, Vec::new());
        program.renderer.layers[0].visible = false;
        program.resize(Size::new(20, 2));

        assert_eq!(frame(&mut program), "");
    }
}
