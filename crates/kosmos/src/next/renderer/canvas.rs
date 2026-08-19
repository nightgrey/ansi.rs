use crate::next::painter::Surface;
use crate::{Arena, Buffer, Grapheme, Source};
use geometry::{Outer, Point, Rect};

/// Cells + the arena they point into, bundled because a `Buffer` alone can't
/// resolve an extended cluster.
pub struct Canvas<'a> {
    pub buffer: &'a mut Buffer,
    pub arena: &'a mut Arena,
}

impl Surface for Canvas<'_> {
    fn fill(&mut self, rect: Rect, grapheme: char, style: Option<ansi::Style>) {
        let grapheme = self.arena.insert(grapheme);
        for y in rect.top()..rect.bottom() {
            for x in rect.left()..rect.right() {
                self.buffer.set_grapheme((x, y), grapheme, style);
            }
        }
    }

    fn put(&mut self, position: Point, grapheme: char, style: Option<ansi::Style>) {
        let grapheme = self.arena.insert(grapheme);

        self.buffer
            .set_grapheme_unchecked(position, grapheme, style); // + width bookkeeping
    }

    /// Fast path: your existing run writer. Note the end bound — `clip.right()`,
    /// not `buffer.width`. The old `BufferDrawingContext::text` only checked that
    /// the *start* was inside the clip and then ran to the buffer edge, so text
    /// escaped every clip rect narrower than the buffer.
    fn text(&mut self, position: Point, text: &str, end: u16, style: Option<ansi::Style>) {
        self.buffer.set_string_unchecked(
            position..Point::new(end, position.y),
            text,
            style,
            self.arena,
        );
    }
}
