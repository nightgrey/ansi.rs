//! Regression tests: the grapheme arena must stay bounded across frames.
//!
//! Historically both write paths leaked until the 16 MiB cap panicked:
//! `Cells::write` arena-allocated every grapheme (even ASCII), and repaints
//! re-inserted extended clusters without interning.

use kosmos::*;

#[test]
fn paint_does_not_grow_the_arena_across_frames() {
    let mut document = Document::new();
    document.insert(Element::Span("emoji 👨‍👩‍👦 👩‍🔬 🏳️‍🌈 each frame"));
    document.compute_layout(Space::from(geometry::Size::new(80, 24)));

    let mut buffer = Buffer::new(80, 24);
    let mut arena = Graphemes::new();
    let mut occupied = Vec::new();
    for _ in 0..100 {
        buffer.clear();
        document
            .paint(&mut BufferDrawingContext::new(&mut buffer, &mut arena))
            .unwrap();
        occupied.push(arena.count_occupied());
    }
    assert!(occupied[0] > 0, "extended clusters are arena-stored");
    assert_eq!(
        occupied[0], occupied[99],
        "repainting identical content must not grow the arena: {occupied:?}"
    );
}

#[test]
fn ascii_writes_never_touch_the_arena() {
    let mut buffer = Buffer::new(80, 24);
    let mut arena = Graphemes::new();
    for _ in 0..100 {
        buffer.set_line((0u16, 0u16), "plain ascii text", None, &mut arena);
    }
    assert_eq!(arena.count_occupied(), 0);
    assert_eq!(arena.count_total(), 0);
}
