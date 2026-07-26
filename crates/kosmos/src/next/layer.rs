use geometry::Bounds;
use tree::id;
use crate::{Buffer, Space};
use crate::next::Canvas;

id!(pub struct LayerId);

pub struct Layer<R: Canvas> {
    id: LayerId,
    space: Space,
    z: i16,
    is_visible: bool,
    blend: Blend,
    content: R,
    buffer: Buffer,
}


enum Blend {
    Normal,
}
