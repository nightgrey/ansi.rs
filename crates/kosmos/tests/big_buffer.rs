//! Regression: buffers larger than 65,535 cells (u16 range) must work —
//! index math used to multiply `y * width` in u16 and wrap.

use geometry::Point;
use kosmos::*;

#[test]
fn buffers_larger_than_u16_cells() {
    // 500 × 200 = 100,000 cells > u16::MAX.
    let mut buffer = Buffer::new(500, 200);
    assert_eq!(buffer.len(), 100_000);

    let mut arena = Graphemes::new();
    // Writes in the region beyond cell index 65,535 must land correctly.
    buffer.set_line((0u16, 199u16), "bottom row", None, &mut arena);
    buffer.set_grapheme((490u16, 150u16), Grapheme::new('中'), None);
    assert_eq!(buffer[(0u16, 199u16)].as_str(&arena), "b");
    assert_eq!(buffer[(490u16, 150u16)].as_str(&arena), "中");

    // The drawing context takes the same index path.
    let mut ctx = BufferDrawingContext::new(&mut buffer, &mut arena);
    ctx.line(Point::new(3, 180), "deep write").unwrap();
    drop(ctx);
    assert_eq!(buffer[(3u16, 180u16)].as_str(&arena), "d");

    // Content-preserving resize across the u16 boundary.
    buffer.resize(400, 180);
    assert_eq!(buffer.len(), 72_000);
    assert_eq!(buffer[(3u16, 179u16)].as_str(&arena), " ");
}
