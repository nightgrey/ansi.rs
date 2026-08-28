use crate::{Arena, Buffer, BufferSurface, CommandSurface, Document, Element, Encoder, FrameContext, Geometry, Length, Mode, Painter, RenderSource, Renderer, Stylize};
use ::geometry::{Bounded, Size};
use ansi::{Color, Styled as _};
use derive_more::{Deref, DerefMut};
use std::io::Cursor;
use vt_push_parser::ascii::AsciiControl::Si;
use tree::At;
use utils::Delta;
use crate::CommandDrawingContext;

/// Drives a real [`Renderer`] over a `Cursor<Vec<u8>>`, so a test can assert on
/// the bytes a frame actually costs.
#[derive(Debug, Deref, DerefMut)]
pub(crate) struct RenderHarness<D: RenderSource> {
    #[deref]
    #[deref_mut]
    renderer: Renderer<D, Cursor<Vec<u8>>>,
    graphemes: Arena,
    geometry: Delta<Geometry>,
}

impl<D: RenderSource> RenderHarness<D> {
    fn new(source: D, size: Size) -> Self {
        let geometry = Geometry::new(size, Mode::Fullscreen);
        Self {
            renderer: Renderer::new(source, Cursor::new(Vec::new())).resized(geometry.size()),
            graphemes: Arena::new(),
            geometry: Delta::new(geometry),
        }
    }

    pub fn back(&self) -> &Buffer {
        self.renderer.back()
    }

    pub fn resize(&mut self, size: Size) {
        self.geometry.resize(size);
    }

    pub fn render(&mut self) {
        self.renderer
            .render(&mut FrameContext::new(
                &mut self.geometry,
                &mut self.graphemes,
            ))
            .expect("frame failed");
        self.geometry.commit();
    }

    pub fn render_and_take_last(&mut self) -> String {
        self.render();
        self.take_last()
    }

    pub fn take_last(&mut self) -> String {
        self.renderer.take_last()
    }

    /// How many cells of the frame just composed were actually painted.
    ///
    /// Reads `front`, not `back`: `render` ends with the swap, so once it
    /// returns the frame that was just drawn is the one the terminal is
    /// believed to be showing. Background is the probe rather than text
    /// because the text engine is out of the tree.
    fn painted(&self) -> usize {
        self.renderer
            .front()
            .as_slice()
            .iter()
            .filter(|cell| cell.as_style().background != Color::None)
            .count()
    }
}

impl<'a> RenderHarness<Document<'a>> {
    fn document(size: Size) -> Self {
        Self::new(Document::new(), size)
    }

    /// `Renderer` owns the source, so tests reach the tree through here rather
    /// than keeping a second handle to it.
    fn document_mut(&mut self) -> &mut Document<'a> {
        self.renderer.source_mut()
    }
}

/// A sized `Div` with a background: the simplest thing that paints, and the
/// only kind available while text is stubbed out.
fn filled(width: u16, height: u16) -> Element<'static> {
    Element::div()
        .size(Length::Value(width), Length::Value(height))
        .bg(Color::Red)
}

#[test]
fn a_painted_frame_reaches_the_back_buffer() {
    // The pipeline used to discard the display list entirely and diff a back
    // buffer nothing composed into, so every frame was empty by construction.
    let mut harness = RenderHarness::document(Size::new(20, 4));
    harness.document_mut().insert(filled(4, 2));

    harness.render();

    assert_eq!(harness.painted(), 8, "a 4x2 filled block, in cells");
}

#[test]
fn a_clean_frame_costs_nothing() {
    let mut harness = RenderHarness::document(Size::new(20, 4));
    harness.document_mut().insert(filled(4, 2));

    let first = harness.render_and_take_last();
    assert!(!first.is_empty(), "the first frame paints: {first:?}");
    assert!(first.contains("\x1b["), "addressed absolutely: {first:?}");

    // Nothing changed: the front buffer models the screen, the diff is empty,
    // and the pen belief survives the frame boundary.
    let second = harness.render_and_take_last();
    assert_eq!(second, "", "a clean frame costs no bytes");
}

#[test]
fn a_resize_repaints_in_full() {
    let mut harness = RenderHarness::document(Size::new(20, 4));
    harness.document_mut().insert(filled(4, 2));
    harness.render();
    harness.take_last();

    harness.resize(Size::new(30, 6));
    let resized = harness.render_and_take_last();

    // The screen model is dropped on an extent change: nothing about the
    // terminal's contents can be believed through a reflow.
    assert!(!resized.is_empty(), "{resized:?}");
    assert_eq!(harness.back().width(), 30);
}

#[test]
fn a_shrinking_element_leaves_no_tail() {
    // The compose target holds the frame from *two* frames ago, because the
    // swap alternates between the pair. Without the clear before painting, the
    // part of the old frame this one no longer covers survives.
    let mut harness = RenderHarness::document(Size::new(20, 4));
    let block = harness.document_mut().insert(filled(8, 1));
    harness.render();
    harness.render();

    harness.document_mut().set(block, filled(2, 1));
    harness.render();

    assert_eq!(
        harness.painted(),
        2,
        "the old six cells must not survive the shrink"
    );
}

/// The two paint paths must not drift.
///
/// `Document::paint_into` drives one walk against any [`DrawingContext`]. This
/// runs it twice — once writing cells directly, once recording a display list
/// that is then rasterized — and requires the results to be identical. It is
/// the cheap standing check that the recorder and the buffer context agree
/// about clipping, style and geometry, and it needs no text engine to be
/// useful.
#[test]
fn recording_and_direct_painting_agree() {
    use crate::{Border, BufferDrawingContext, Space, Spacing};
    let size = Size::new(24, 16);
    let mut document = Document::new();
    let panel = document.insert(
        Element::div()
            .size(Length::Value(12u16), Length::Value(5u16))
            .bg(Color::Blue)
            .border(Border::Rounded),
    );
    document.insert_at(
        Element::div()
            .size(Length::Value(4u16), Length::Value(2u16))
            .bg(Color::Green),
        At::Child(panel),
    );
    document
        .measure(Spacing::from(size))
        .unwrap();

    let mut arena = Arena::new();
    let mut output = Cursor::new(Vec::new());
    let (mut direct, mut translated) = (Buffer::bounds(size), Buffer::bounds(size));
    let mut commands = Vec::new();

    let mut buffer_surface = BufferSurface::new(&mut direct, &mut arena);

    document
        .paint(&mut Painter::new(&mut buffer_surface)).unwrap();

    let mut command_surface = CommandSurface::new(&mut commands, &mut arena);
    document
        .paint(&mut Painter::new(&mut command_surface)).unwrap();


    let mut encoder = Encoder::new(&mut output);
    dbg!(&command_surface.commands);

    encoder
        .encode(
            &commands,
            &mut FrameContext::new(
                &mut Delta::from(Geometry::new(size, Mode::Fullscreen)),
                &mut arena,
            ),
        )
        .unwrap();



    assert!(
        direct
            .as_slice()
            .iter()
            .any(|cell| cell.as_style().background != Color::None),
        "the fixture must actually paint something"
    );
    assert_eq!(
        direct.as_slice(),
        translated.as_slice(),
        "the recorder and the buffer context disagree"
    );
}
