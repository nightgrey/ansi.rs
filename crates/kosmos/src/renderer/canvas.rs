use crate::{Arena, Buffer};
use crate::{
    RenderCtx, RenderError, RenderSource, Source, Spacing, Surface,
};
use geometry::{Bounded, Size};
use std::ops::{Deref, DerefMut};
use derive_more::{Deref, DerefMut, Index, IndexMut};

#[derive(Deref, DerefMut, Index, IndexMut)]
pub struct Canvas {
    #[deref]
    #[deref_mut]
    #[index]
    #[index_mut]
    buffer: Buffer,
    arena: Arena,
}
impl Canvas {
    pub fn new(width: u16, height: u16) -> Self {
        Canvas {
            buffer: Buffer::new(width, height),
            arena: Arena::new()
        }
    }
}

impl RenderSource for Canvas {
    fn measure(&mut self, space: Spacing) -> Result<Size, RenderError> {
        Ok(self.buffer.size())
    }

    fn render(&mut self, ctx: &mut RenderCtx<'_>) -> Result<(), RenderError> {
        ctx.back().clone_from(&self.buffer);
        ctx.arena().clone_from(&self.arena);
        Ok(())
    }
}
