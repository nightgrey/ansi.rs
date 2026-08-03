use geometry::Size;
use crate::{Space, BufferDrawingContext, Document, Sizing};

use super::Result;

/// The content boundary.
///
/// Two responsibilities, deliberately separate:
///
/// - [`measure`](Draw::measure) reports an intrinsic size in **cells**. It is
///   exactly the input to [`Geometry::fit`](super::Geometry::fit) — that is
///   the whole reason inline mode composes.
/// - [`paint`](Draw::paint) draws. It does **not** report damage: the context
///   clips every write, and the presenter's front/back diff is the backstop.
///   Content that under-reports damage produces artifacts you debug for a
///   week; content that cannot report it can't under-report it.
///
/// The asymmetry in the signatures is the whole style ↔ device seam:
/// `Space` in (`Space` — what the parent *offers*, possibly
/// indefinite), `Size` out (`Size<u16>` — a *fact*, in cells). Authored
/// intent (`Dimensions`, i.e. `Auto`/`Percent`) belongs on the
/// [`Layer`](super::Layer) that places this content, never in what the
/// content answers with.
pub trait Draw {
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, space: Sizing<Space>) -> Result<Size>;

    /// Draws into `ctx`, which is already translated and clipped to the
    /// layer's bounds.
    fn paint(&mut self, ctx: &mut BufferDrawingContext<'_>) -> Result<()>;
}

impl Draw for Document<'_> {
    fn measure(&mut self, space: Sizing<Space>) -> Result<Size> {
        Ok(Document::measure(self, space))
    }

    fn paint(&mut self, ctx: &mut BufferDrawingContext<'_>) -> Result<()> {
        self.prepare_paint();
        Document::paint(self, ctx)?;
        Ok(())
    }
}
