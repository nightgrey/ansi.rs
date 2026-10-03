use crate::content::Content;
use crate::{Buffer, PaintContext, RenderContext, ScreenContext};
use crate::{Mode, RenderError, Renderer, Screen, Spacing};
use geometry::{Bounded, Size};
use std::io;
use std::io::Write;
use terminal::ops::TerminalOps;
use terminal::{Session, SessionOptions};
use thiserror::Error;
use utils::Delta;

#[derive(Debug)]
pub struct App<T: Content, W: Write> {
    pub screen: Delta<Screen>,
    pub renderer: Renderer<W>,
    pub session: Session,
    pub content: T,
}

impl<T: Content, W: Write> App<T, W> {
    /// Creates the app: an exclusive terminal session, the geometry, the
    /// renderer, and the arena — or the error that prevented it.
    pub fn new(content: T, out: W, options: AppOptions) -> Result<Self, AppError> {
        let session = Session::try_new(options.session.unwrap_or_default())?;
        let size = options
            .size
            .unwrap_or_else(|| session.size().unwrap_or_default());
        let mode = options.mode.unwrap_or_default();
        Ok(Self {
            screen: Delta::from(Screen::new(size, mode)),
            renderer: Renderer::new(out, size),
            session,
            content,
        })
    }
    /// Exogenous: the terminal changed.
    pub fn resize(&mut self, size: impl Bounded) {
        self.screen.resize(size);
        self.renderer.resize(self.screen.size());
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.screen.set_mode(mode);
        self.renderer.resize(self.screen.size());
    }

    /// Drops the screen model so the next frame repaints in full.
    pub fn invalidate(&mut self) {
        self.renderer.invalidate();
    }

    pub fn measure(&mut self) -> Result<(), RenderError> {
        self.content
            .measure(Spacing::from(self.screen.bounds.size))?;
        Ok(())
    }

    pub fn render(&mut self) -> Result<(), RenderError> {
        self.measure()?;
        self.renderer
            .render(&mut ScreenContext::from(&self.screen))?;
        self.screen.commit();
        Ok(())
    }

    pub fn content_mut(&mut self) -> &mut T {
        &mut self.content
    }

    pub fn ctx(&mut self) -> PaintContext<RenderContext> {
        self.renderer.ctx()
    }
}

impl<W: Write> App<Canvas, W> {
    pub fn with_canvas(out: W, options: AppOptions) -> Result<Self, AppError> {
        Self::new(Canvas, out, options)
    }
}

pub struct Canvas;

impl Content for Canvas {
    fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError> {
        Ok(Size::new(
            spacing.width.resolve(0, u16::MAX),
            spacing.height.resolve(0, u16::MAX),
        ))
    }

    fn render(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

impl<W: Write> App<Canvas, W> {
    pub fn canvas_mut(&mut self) -> &mut Buffer {
        &mut self.renderer.buffer.back
    }
}

#[derive(Debug, Clone, Default)]
pub struct AppOptions {
    mode: Option<Mode>,
    size: Option<Size>,
    session: Option<SessionOptions>,
}

impl AppOptions {
    pub fn new() -> Self {
        AppOptions::default()
    }
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    pub fn session(mut self, session: SessionOptions) -> Self {
        self.session = Some(session);
        self
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Render error")]
    Render(#[from] RenderError),
    #[error("IO error")]
    Io(#[from] std::io::Error),
}

impl From<AppError> for io::Error {
    fn from(value: AppError) -> Self {
        match value {
            AppError::Io(io) => io,
            _ => io::ErrorKind::Other.into(),
        }
    }
}
#[cfg(test)]
mod tests {
    use crate::{Element, Length, Mode, Renderer, Screen, ScreenContext, Stylize};
    use ::geometry::{Bounded, Size};
    use ansi::{Color, Styled as _};
    use derive_more::{Deref, DerefMut};
    use std::io::Cursor;
    use utils::Delta;

    /// Drives a real [`Renderer`] over a `Cursor<Vec<u8>>`, so a test can assert on
    /// the bytes a frame actually costs.
    #[derive(Debug, Deref, DerefMut)]
    pub(crate) struct Harness {
        #[deref]
        #[deref_mut]
        renderer: Renderer<Cursor<Vec<u8>>>,
        screen: Delta<Screen>,
    }

    impl Harness {
        fn new(size: Size) -> Self {
            let screen = Screen::new(size, Mode::Fullscreen);
            Self {
                renderer: Renderer::new(Cursor::new(Vec::new()), screen.size()),
                screen: Delta::new(screen),
            }
        }

        pub fn resize(&mut self, size: Size) {
            self.screen.resize(size);
        }

        pub fn render(&mut self) {
            self.renderer
                .render(&mut ScreenContext::from(&mut self.screen))
                .expect("frame failed");
            self.screen.commit();
        }

        pub fn render_and_take_last(&mut self) -> String {
            self.render();
            self.take_last()
        }

        pub fn take_last(&mut self) -> String {
            self.renderer.encoder.take_last()
        }

        /// How many cells of the frame just composed were actually painted.
        ///
        /// Reads `front`, not `back`: `render` ends with the swap, so once it
        /// returns the frame that was just drawn is the one the terminal is
        /// believed to be showing. Background is the probe rather than text
        /// because the text engine is out of the tree.
        fn painted(&self) -> usize {
            self.renderer
                .buffer
                .front
                .as_slice()
                .iter()
                .filter(|cell| cell.as_style().background != Color::None)
                .count()
        }
    }

    impl<'a> Harness {
        fn document(size: Size) -> Self {
            Self::new(size)
        }
    }

    /// A sized `Div` with a background: the simplest thing that paints, and the
    /// only kind available while text is stubbed out.
    fn filled(width: u16, height: u16) -> Element<'static> {
        Element::div()
            .size(Length::Value(width), Length::Value(height))
            .bg(Color::Red)
    }
    //
    // #[test]
    // fn a_painted_frame_reaches_the_back_buffer() {
    //     // The pipeline used to discard the display list entirely and diff a back
    //     // buffer nothing composed into, so every frame was empty by construction.
    //     let mut harness = Harness::document(Size::new(20, 4));
    //     harness.document_mut().insert(filled(4, 2));
    //
    //     harness.render();
    //
    //     assert_eq!(harness.painted(), 8, "a 4x2 filled block, in cells");
    // }
    //
    // #[test]
    // fn a_clean_frame_costs_nothing() {
    //     let mut harness = Harness::document(Size::new(20, 4));
    //     harness.document_mut().insert(filled(4, 2));
    //
    //     let first = harness.render_and_take_last();
    //     assert!(!first.is_empty(), "the first frame paints: {first:?}");
    //     assert!(first.contains("\x1b["), "addressed absolutely: {first:?}");
    //
    //     // Nothing changed: the front buffer models the screen, the diff is empty,
    //     // and the pen belief survives the frame boundary.
    //     let second = harness.render_and_take_last();
    //     assert_eq!(second, "", "a clean frame costs no bytes");
    // }
    //
    // #[test]
    // fn a_resize_repaints_in_full() {
    //     let mut harness = Harness::document(Size::new(20, 4));
    //     harness.document_mut().insert(filled(4, 2));
    //     harness.render();
    //     harness.take_last();
    //
    //     harness.resize(Size::new(30, 6));
    //     let resized = harness.render_and_take_last();
    //
    //     // The screen model is dropped on an extent change: nothing about the
    //     // terminal's contents can be believed through a reflow.
    //     assert!(!resized.is_empty(), "{resized:?}");
    //     assert_eq!(harness.back().width(), 30);
    // }
    //
    // #[test]
    // fn a_shrinking_element_leaves_no_tail() {
    //     // The compose target holds the frame from *two* frames ago, because the
    //     // swap alternates between the pair. Without the clear before painting, the
    //     // part of the old frame this one no longer covers survives.
    //     let mut harness = Harness::document(Size::new(20, 4));
    //     let block = harness.document_mut().insert(filled(8, 1));
    //     harness.render();
    //     harness.render();
    //
    //     harness.document_mut().set(block, filled(2, 1));
    //     harness.render();
    //
    //     assert_eq!(
    //         harness.painted(),
    //         2,
    //         "the old six cells must not survive the shrink"
    //     );
    // }
    //
    // /// The two paint paths must not drift.
    // ///
    // /// `Document::paint_into` drives one walk against any [`DrawingContext`]. This
    // /// runs it twice — once writing cells directly, once recording a display list
    // /// that is then rasterized — and requires the results to be identical. It is
    // /// the cheap standing check that the recorder and the buffer context agree
    // /// about clipping, style and geometry, and it needs no text engine to be
    // /// useful.
    // #[test]
    // fn recording_and_direct_painting_agree() {
    //     use crate::{Border, Spacing};
    //     let size = Size::new(24, 16);
    //     let mut document = Document::new();
    //     let panel = document.insert(
    //         Element::div()
    //             .size(Length::Value(12u16), Length::Value(5u16))
    //             .bg(Color::Blue)
    //             .border(Border::Rounded),
    //     );
    //     document.insert_at(
    //         Element::div()
    //             .size(Length::Value(4u16), Length::Value(2u16))
    //             .bg(Color::Green),
    //         At::Child(panel),
    //     );
    //     document.measure(Spacing::from(size)).unwrap();
    //
    //     let mut arena = Arena::new();
    //     let mut output = Cursor::new(Vec::new());
    //     let (mut direct, mut translated) = (Buffer::bounds(size), Buffer::bounds(size));
    //     let mut commands = Vec::new();
    //
    //     let mut buffer_surface = BufferSurface {
    //         buffer: &mut direct,
    //         arena: &mut arena,
    //     };
    //
    //     document
    //         .paint(&mut Painter::new(&mut buffer_surface))
    //         .unwrap();
    //
    //     let mut command_surface = CommandSurface {
    //         commands: &mut commands,
    //         arena: &mut arena,
    //     };
    //     document
    //         .paint(&mut Painter::new(&mut command_surface))
    //         .unwrap();
    //
    //     let mut encoder = Encoder::new(&mut output);
    //     dbg!(&command_surface.commands);
    //
    //     encoder
    //         .encode(
    //             &commands,
    //             &mut AppContext::from(
    //                 &mut Delta::from(Screen::new(size, Mode::Fullscreen)),
    //                 &mut arena,
    //             ),
    //         )
    //         .unwrap();
    //
    //     assert!(
    //         direct
    //             .as_slice()
    //             .iter()
    //             .any(|cell| cell.as_style().background != Color::None),
    //         "the fixture must actually paint something"
    //     );
    //     assert_eq!(
    //         direct.as_slice(),
    //         translated.as_slice(),
    //         "the recorder and the buffer context disagree"
    //     );
    // }
}
