use geometry::Size;

use crate::{BufferDrawingContext, Document, Length, Space};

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
/// The `f32 → u16` seam lives here, in the implementations — nothing
/// downstream of `measure` ever sees a float or a `Length::Auto`.
pub trait Draw {
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, space: Space) -> Result<Size>;

    /// Draws into `ctx`, which is already translated and clipped to the
    /// layer's bounds.
    fn paint(&mut self, ctx: &mut BufferDrawingContext<'_>) -> Result<()>;
}

impl Draw for Document<'_> {
    fn measure(&mut self, space: Space) -> Result<Size> {
        let extent = Document::measure(self, space);
        Ok(Size::new(
            cells(extent.width, space.width),
            cells(extent.height, space.height),
        ))
    }

    fn paint(&mut self, ctx: &mut BufferDrawingContext<'_>) -> Result<()> {
        self.prepare_paint();
        Document::paint(self, ctx)?;
        Ok(())
    }
}

/// Resolves a measured [`Length`] against the constraint it was measured
/// under. `Auto` and percentages of an indefinite axis have no cell answer —
/// they collapse to zero, which the layer's sizing policy is what protects
/// against (a `Sizing::Intrinsic` layer whose content cannot measure is a
/// configuration error, not a render-time one).
fn cells(length: Length, available: crate::Available) -> u16 {
    let basis = match available {
        crate::Available::Value(value) => value,
        crate::Available::Min | crate::Available::Max => 0,
    };
    let value = match length {
        Length::Value(value) => value,
        Length::Percent(fraction) => (f64::from(basis) * f64::from(fraction)).round() as u32,
        Length::Auto => 0,
    };
    u16::try_from(value).unwrap_or(u16::MAX)
}
