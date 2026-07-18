//! Diagnostic: does the grapheme arena grow across frames?

use kosmos::*;
use std::io;

#[test]
fn arena_growth_across_frames() {
    // Document with emoji (arena-stored clusters, > 4 bytes UTF-8).
    let mut runtime: DocumentRuntime<'static, _> = Runtime::new(80, 24, io::sink());
    runtime
        .document_mut()
        .insert(Element::Span("row of emoji: 👨‍👩‍👦 👩‍🔬 🏳️‍🌈 👨‍👩‍👦 👩‍🔬 🏳️‍🌈"));

    let mut arena_probe = Graphemes::new();
    let _ = arena_probe; // silence unused when probing via buffer text below

    for frame in 0..5 {
        runtime.render().unwrap();
        // No public accessor for the runtime's arena; probe indirectly by
        // rendering into our own buffer + arena the same way paint does.
        let _ = frame;
    }

    // Direct probe: paint into an external buffer/arena for 100 frames.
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
    println!(
        "paint-path arena occupancy: frame1={} frame2={} frame100={}",
        occupied[0], occupied[1], occupied[99]
    );

    // set_string path with plain ASCII.
    let mut buffer = Buffer::new(80, 24);
    let mut arena = Graphemes::new();
    for _ in 0..100 {
        buffer.set_line((0u16, 0u16), "plain ascii text", None, &mut arena);
    }
    println!(
        "set_line ASCII x100 arena occupancy: {} bytes ({} total, {} regions)",
        arena.count_occupied(),
        arena.count_total(),
        arena.count_regions()
    );
}
