//! Regression: buffers larger than 65,535 cells (u16 range) must work —
//! index math used to multiply `y * width` in u16 and wrap.

use geometry::{Point, Size};
use kosmos::*;

#[test]
fn buffers_larger_than_u16_cells() {
    // 500 × 200 = 100,000 cells > u16::MAX.
    let mut buffer = Buffer::new(500, 200);
    assert_eq!(buffer.len(), 100_000);

    let mut arena = Arena::new();
    // Writes in the region beyond cell index 65,535 must land correctly.
    buffer.set_line(199, "bottom row", None);
    buffer.set_grapheme((490u16, 150u16), Grapheme::inline('中'), None);
    assert_eq!(buffer[(0u16, 199u16)].as_cluster_or(" "), ("b"));
    assert_eq!(buffer[(490u16, 150u16)].as_cluster_or(" "), ("中"));
    // The drawing context takes the same index path.
    let mut surface = BufferSurface {
        buffer: &mut buffer,
        arena: &mut arena,
    };
    let mut ctx = PaintContext::new(&mut surface);
    (ctx).text(Point::new(3, 180), "deep write");
    assert_eq!(buffer[(3u16, 180u16)].as_cluster_or(" "), ("d"));

    // Content-preserving resize across the u16 boundary.
    buffer.resize(Size::new(400, 180));
    assert_eq!(buffer.len(), 72_000);
    assert_eq!(buffer[(3u16, 179u16)].as_cluster_or(" "), (" "));
}
