use crate::{
    Arena, Border, DrawingContext, DrawingContextError, DrawingContextExt, DrawingContextStacks,
    DrawingContextState, Grapheme, Source, Sources, next::RenderCommand,
};
use ansi::{Attribute, Color};
use geometry::{Bounded, Contains, Intersect, Outer, Point, Rect, Translate};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Records drawing into a [`RenderCommand`] display list instead of cells.
///
/// The counterpart to [`BufferDrawingContext`](crate::BufferDrawingContext):
/// same API, different target. Everything positional is resolved *here* —
/// `translate` and `intersect` are applied before a command is pushed, so the
/// list that comes out is absolute and already clipped.
///
/// `'a` is only the borrow of the destination vector. It is deliberately not
/// shared with anything else: an earlier revision held
/// `&'a mut Vec<RenderCommand<'a>>`, which put one lifetime in two invariant
/// positions and welded the vector's borrow to the lifetime of the strings
/// pushed into it — unsatisfiable, and the origin of the lifetime cascade
/// through the whole pipeline.
#[derive(Debug)]
pub struct CommandDrawingContext<'a> {
    commands: &'a mut Vec<RenderCommand>,
    arena: &'a mut Arena,
    state: DrawingContextState,
    stacks: DrawingContextStacks,
}

impl<'a> CommandDrawingContext<'a> {
    pub fn new(commands: &'a mut Vec<RenderCommand>, arena: &'a mut Arena) -> Self {
        Self {
            commands,
            arena,
            state: DrawingContextState::default(),
            stacks: DrawingContextStacks::default(),
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, RenderCommand> {
        self.commands.iter()
    }

    pub fn attributes(&mut self, attributes: Attribute) -> &mut Self {
        self.state.attributes = attributes.into();
        self
    }

    fn push_style(&mut self) {
        self.commands
            .push(RenderCommand::Style(self.state.style().unwrap_or_default()));
    }
}

impl<'a, I> Extend<I> for CommandDrawingContext<'a>
where
    Vec<RenderCommand>: Extend<I>,
{
    fn extend<T: IntoIterator<Item = I>>(&mut self, iter: T) {
        self.commands.extend(iter);
    }
}
impl<'a> IntoIterator for CommandDrawingContext<'a> {
    type Item = &'a RenderCommand;
    type IntoIter = std::slice::Iter<'a, RenderCommand>;

    fn into_iter(self) -> Self::IntoIter {
        // Take the Vec by reference, but reborrow it for lifetime 'a
        let commands: &'a Vec<RenderCommand> = &*self.commands;
        commands.iter()
    }
}

impl<'a> IntoIterator for &'a mut CommandDrawingContext<'a> {
    type Item = &'a RenderCommand;
    type IntoIter = std::slice::Iter<'a, RenderCommand>;

    fn into_iter(self) -> Self::IntoIter {
        // Take the Vec by reference, but reborrow it for lifetime 'a
        let commands: &'a Vec<RenderCommand> = &*self.commands;
        commands.iter()
    }
}

impl DrawingContext for CommandDrawingContext<'_> {
    fn state(&self) -> &DrawingContextState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut DrawingContextState {
        &mut self.state
    }

    fn stacks(&self) -> &DrawingContextStacks {
        &self.stacks
    }

    fn stacks_mut(&mut self) -> &mut DrawingContextStacks {
        &mut self.stacks
    }

    fn intersect(&mut self, bounds: impl Bounded + Translate<Point>) -> &mut Self {
        let origin = self.state.origin;
        self.state.clip = self.state.clip.intersect(&bounds.translate(&origin));
        self
    }

    fn translate(&mut self, point: impl Into<Point>) -> &mut Self {
        self.state.origin += point.into();
        self
    }

    /// One [`RenderCommand::Fill`], not a command per cell — the rasterizer
    /// expands it, and a rectangle is what the caller meant.
    fn rect(&mut self, rect: impl Into<Option<Rect>>) -> Result<&mut Self, DrawingContextError> {
        let rect: Rect = self.to_local(rect.into().unwrap_or(self.state.clip));

        if let Some(rect) = self.state.clip.try_intersect(&rect) {
            self.push_style();
            self.commands.push(RenderCommand::Move(rect.top_left()));
            self.commands
                .push(RenderCommand::Fill(rect.size(), Grapheme::SPACE));
        }

        Ok(self)
    }

    /// Segments `text` *now* and records one [`RenderCommand::Put`] per cluster.
    ///
    /// The display list feeds the rasterizer, never the wire, so nothing is lost
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`DrawingContext::text`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
    ) -> Result<&mut Self, DrawingContextError> {
        let position = self.to_local(position);
        let clip = self.state.clip;

        if !clip.contains(&position) {
            return Ok(self);
        }

        self.push_style();
        let mut x = position.x;
        for source in text.interned(self.arena) {
            match source {
                Ok(grapheme) => {
                    let width = grapheme.width();
                    if x.saturating_add(width as u16) > clip.right() {
                        break;
                    }

                    self.commands
                        .push(RenderCommand::Move(Point::new(x, position.y)));
                    self.commands.push(RenderCommand::Put(grapheme));
                    x = x.saturating_add(grapheme.width() as u16);
                }
                Err(_) => return Err(DrawingContextError::Text),
            }
        }

        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        source: impl Source,
    ) -> Result<&mut Self, DrawingContextError> {
        let position = self.to_local(position);
        // One classification, not two. `display_width()` and `arena.insert()`
        // each classify the source, so measuring first and interning afterwards
        // ran the whole Unicode lookup twice per `put` — and the handle carries
        // its width anyway.
        let grapheme = self.arena.insert(source);
        let width = u16::from(grapheme.column_width());

        if !self.state.clip.contains(&position)
            || position.x.saturating_add(width) > self.state.clip.right()
        {
            return Ok(self);
        }

        self.commands.push(RenderCommand::Move(position));
        self.push_style();
        self.commands.push(RenderCommand::Put(grapheme));

        Ok(self)
    }

    fn save(&mut self) -> &mut Self {
        let state = *self.state();
        self.stacks_mut().push(state);
        self
    }

    /// Restore the previous drawing state from the stack.
    ///
    /// Pops the most recently saved state from the stack and replaces the current
    /// state with it. This undoes all changes made since the corresponding `save`.
    ///
    /// If the stack is empty, this method does nothing.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn restore(&mut self) -> &mut Self {
        if let Some(previous) = self.stacks_mut().pop() {
            *self.state_mut() = previous;
        }
        self
    }

    fn finish(&mut self) -> Result<&mut Self, DrawingContextError> {
        Ok(self)
    }

    fn apply(&mut self, style: &crate::Style) -> &mut Self {
        self.state.border = style.border.into();
        self.state.foreground = style.color;
        self.state.background = style.background;

        if let Some(decoration) = style.text_decoration {
            self.state
                .attributes
                .get_or_insert_default()
                .insert(decoration.into());
        }
        if let Some(weight) = style.font_weight {
            self.state
                .attributes
                .get_or_insert_default()
                .insert(weight.into());
        }
        if let Some(slant) = style.font_style {
            self.state
                .attributes
                .get_or_insert_default()
                .insert(slant.into());
        }
        self
    }

    fn border(&mut self, border: impl Into<Option<Border>>) -> &mut Self {
        self.state.border = border.into();
        self
    }

    fn foreground(&mut self, color: impl Into<Option<Color>>) -> &mut Self {
        self.state.foreground = color.into();
        self
    }

    fn background(&mut self, background: impl Into<Option<Color>>) -> &mut Self {
        self.state.background = background.into();
        self
    }

    fn attributes(&mut self, attributes: Attribute) -> &mut Self {
        self.state.attributes = Some(attributes);
        self
    }
}
