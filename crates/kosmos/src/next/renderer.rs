use std::io::Write;
use ansi::Capabilities;
use crate::{Buffer, DoubleBuffer};
use crate::next::{Canvas, CursorState, Geometry, Layer, Tracked};

pub struct Renderer<C: Canvas> {
    geometry: Geometry,       // mirrors Program's, pushed down
    layers: Vec<Layer<C>>,
    back: DoubleBuffer,
}

pub struct Presenter {
    geometry: Geometry,
    front: Buffer,
    cursor: Tracked<CursorState>,
    damage: DamageSet,
}

pub struct Encoder<W: Write> {
    out: W,
    geometry: Geometry,
    caps: Capabilities,
    cursor: CursorState,
}