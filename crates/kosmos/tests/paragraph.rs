//! End-to-end: a document with paragraphs is laid out and painted into a
//! buffer, and the painted lines land exactly where the measured layout
//! says they do — wrapping, alignment, hard breaks, and wide graphemes.

use geometry::Bounded;
use kosmos::*;
use tree::At;

struct Painted {
    buffer: Buffer,
    arena: Arena,
}

impl Painted {
    /// Resolves through the arena, so extended clusters come back as text
    /// rather than as a fallback glyph.
    fn cell(&self, x: u16, y: u16) -> Cluster<'_> {
        let cell = self
            .buffer
            .get_row(y)
            .get(x as usize)
            .copied()
            .expect("cell in range");
        self.arena.get_or(cell.grapheme(), " ")
    }

    /// The row's text, trimmed on the right. Continuation cells of wide
    /// graphemes resolve to spaces, so only use this on narrow-only rows.
    fn row(&self, y: u16) -> String {
        let mut text = String::new();
        for x in 0..self.buffer.get_row(y).len() as u16 {
            text.push_str(&self.cell(x, y));
        }
        text.trim_end().to_string()
    }
}

fn paint(document: &mut Document, width: u16, height: u16) -> Painted {
    let mut buffer = Buffer::new(width, height);
    let mut arena = Arena::new();

    let mut surface = BufferSurface {
        buffer: &mut buffer,
        arena: &mut arena,
    };
    let mut ctx = PaintContext::new(&mut surface);
    document.paint(&mut ctx).unwrap();

    Painted { buffer, arena }
}

#[ignore = "text rendering is out of the tree; see the text-engine follow-up"]
#[test]
fn paragraph_wraps_multiple_styled_runs_as_one_text() {
    let mut document = Document::new();

    let paragraph = document.insert(Element::paragraph());
    document.insert_at(Element::span("Hello "), At::Child(paragraph));
    document.insert_at(Element::span("wide 肏!").bold(), At::Child(paragraph));

    document
        .measure(Spacing::new(Space::Value(6), Space::Value(10)))
        .unwrap();

    // "Hello wide 肏!" at width 6: "Hello " / "wide " / "肏!".
    let computed = document.layout(paragraph).unwrap();
    assert_eq!(computed.content_bounds().height(), 3);

    let painted = paint(&mut document, 6, 10);
    assert_eq!(painted.row(0), "Hello");
    assert_eq!(painted.row(1), "wide");
    assert_eq!(painted.cell(0, 2), "肏");
    assert_eq!(painted.cell(2, 2), "!");
}

#[ignore = "text rendering is out of the tree; see the text-engine follow-up"]
#[test]
fn text_center_offsets_each_line() {
    let mut document = Document::new();

    let paragraph = document.insert(Element::paragraph().text_center());
    document.insert_at(Element::span("ab\nwide"), At::Child(paragraph));

    document
        .measure(Spacing::new(Space::Value(8), Space::Value(4)))
        .unwrap();

    let painted = paint(&mut document, 8, 4);
    // Line widths 2 and 4 in a content box of 8: offsets 3 and 2.
    assert_eq!(painted.row(0), "   ab");
    assert_eq!(painted.row(1), "  wide");
}

#[ignore = "text rendering is out of the tree; see the text-engine follow-up"]
#[test]
fn bare_span_honors_newlines_and_wraps() {
    let mut document = Document::new();

    document.insert(Element::span("one\ntwo three"));
    document
        .measure(Spacing::new(Space::Value(6), Space::Value(6)))
        .unwrap();

    let painted = paint(&mut document, 6, 6);
    assert_eq!(painted.row(0), "one");
    assert_eq!(painted.row(1), "two");
    assert_eq!(painted.row(2), "three");
}

#[ignore = "text rendering is out of the tree; see the text-engine follow-up"]
#[test]
fn paragraph_children_have_no_boxes_of_their_own() {
    let mut document = Document::new();

    let paragraph = document.insert(Element::paragraph());
    let span = document.insert_at(Element::span("Hello"), At::Child(paragraph));

    document
        .measure(Spacing::new(Space::Value(10), Space::Value(4)))
        .unwrap();

    let computed = document.layout(span).unwrap();
    assert_eq!(computed.content_bounds().size(), geometry::Size::new(0, 0));
}
