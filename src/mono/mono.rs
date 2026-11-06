use crate::{BufferSurface, Painter, PainterError};
use geometry::Size;

/// A node in the immediate-mode layout tree.
///
/// A [`Mono`] is measured once against the space its parent offers, then
/// painted into whatever clip the painter holds. Nodes are plain values
/// ([`Text`](super::Text), [`Padding`](super::Padding), ...); a tree is built by
/// nesting one as another's inner value, or by boxing it into an
/// [`AnyMono`] so a stack can hold children of mixed kinds.
pub trait Mono {
    /// Natural size of this element when offered `space`, clamped to `space`.
    fn measure(&self, space: Size) -> Size;

    /// Paint this element into the painter's current clip.
    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError>;

    /// Flex weight carried along a stack's main axis. `0` means no flex.
    fn weight(&self) -> u16 {
        0
    }
}

/// A boxed element, letting a stack hold children of mixed kinds.
pub type AnyMono<'a> = Box<dyn Mono + 'a>;

impl Mono for AnyMono<'_> {
    fn measure(&self, space: Size) -> Size {
        (**self).measure(space)
    }

    fn render(&self, ctx: &mut Painter<BufferSurface>) -> Result<(), PainterError> {
        (**self).render(ctx)
    }

    fn weight(&self) -> u16 {
        (**self).weight()
    }
}
