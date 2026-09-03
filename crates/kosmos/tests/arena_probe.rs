// //! Regression tests: the grapheme arena must stay bounded across frames.
// //!
// //! Historically both write paths leaked until the 16 MiB cap panicked:
// //! `Cells::write` arena-allocated every grapheme (even ASCII), and repaints
// //! re-inserted extended clusters without interning.
// 
// use geometry::{Bounded, Size};
// use kosmos::*;
// use vt_push_parser::ascii::AsciiControl::Si;
// 
// // Text painting is stubbed out while the text engine is out of the tree
// // (`layout/measure/inline.rs` deleted, `Document::paint_runs` commented, the
// // paragraph measure hard-coded to 0). Nothing reaches the arena, so this
// // asserts on an empty one. Restore with the text engine.
// #[ignore = "text rendering is out of the tree; see the text-engine follow-up"]
// #[test]
// fn paint_does_not_grow_the_arena_across_frames() {
//     let mut document = Document::new();
//     document.insert(Element::span("emoji 👨‍👩‍👦 👩‍🔬 🏳️‍🌈 each frame"));
//     document.measure(Spacing::new(Space::Value(80), Space::Value(24)));
// 
//     let mut buffer = Buffer::new(80, 24);
//     let mut arena = Arena::new();
//     let mut occupied = Vec::new();
//     for _ in 0..100 {
//         buffer.clear();
//         document
//             .paint(&mut Painter::new(&mut BufferSurface {
//                 buffer: &mut buffer,
//                 arena: &mut arena,
//             }))
//             .unwrap();
//         occupied.push(arena.count());
//     }
//     assert!(occupied[0] > 0, "extended clusters are arena-stored");
//     assert_eq!(
//         occupied[0], occupied[99],
//         "repainting identical content must not grow the arena: {occupied:?}"
//     );
// }
// 
// #[test]
// fn single_scalar_writes_never_touch_the_arena() {
//     // Stronger than the ASCII case this started as: the payload holds a
//     // *scalar*, so anything one `char` wide stays inline — CJK and lone emoji
//     // included. Only multi-scalar clusters can reach the arena at all.
//     let mut buffer = Buffer::new(80, 24);
//     let mut arena = Arena::new();
//     for _ in 0..100 {
//         buffer.set_line(
//             0,
//             Graphemes::extended("plain ascii text 中文 🎉", &mut arena),
//             None,
//         );
//     }
//     assert!(arena.is_empty());
//     assert_eq!(arena.count(), 0);
// }
