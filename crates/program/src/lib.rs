//! The composition layer above [`ui::Runtime`]: a [`Program`] owns the
//! terminal session (modes + teardown), the event listener, and the frame
//! pipeline, so an application is just an update function.
//!
//! The run loop is damage-driven, not cadenced: it blocks until events
//! arrive, hands them to the app, and renders once per burst — an idle
//! program does no work and draws no frames. Resizes are applied to the
//! runtime before the app sees the [`Event::Resize`], and always redraw.

use ansi::events::{Event, EventListener, Waker};
use std::fs::File;
use std::io::{self, BufWriter};
use std::ops::ControlFlow;
use std::time::Duration;
use terminal::{SessionOptions, TerminalSession};
use ui::Document;
use ui::runtime::{Canvas, Runtime, RuntimeContext};

/// The runtime a [`Program`] drives: frames go through a buffered writer
/// onto the session's TTY.
pub type ProgramRuntime<Context> = Runtime<Context, BufWriter<File>>;

pub type CanvasProgram = Program<Canvas>;
pub type DocumentProgram<'a> = Program<Document<'a>>;

/// What the app's update function wants done after handling an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Nothing changed; keep waiting.
    Continue,
    /// State changed; render after the current event burst is drained.
    Draw,
    /// Leave the run loop (the session tears down when the `Program`
    /// drops).
    Quit,
}

pub type Flow2 = ControlFlow<Flow, Flow>;


impl Flow {
    /// Combines the outcomes of an event burst: `Quit` dominates, one
    /// `Draw` means the burst draws.
    fn merge(self, other: Flow) -> Flow {
        match (self, other) {
            (Flow::Quit, _) | (_, Flow::Quit) => Flow::Quit,
            (Flow::Draw, _) | (_, Flow::Draw) => Flow::Draw,
            _ => Flow::Continue,
        }
    }
}

/// Renders one frame — implemented for both runtime modes so [`Program`]
/// can stay generic over [`RuntimeContext`] (each mode's `render` is an
/// inherent method on its concrete `Runtime` impl).
pub trait Render {
    fn render(&mut self) -> io::Result<()>;
}

impl<'a, W: io::Write> Render for Runtime<Document<'a>, W> {
    fn render(&mut self) -> io::Result<()> {
        Runtime::<Document<'a>, W>::render(self)
    }
}

impl<W: io::Write> Render for Runtime<Canvas, W> {
    fn render(&mut self) -> io::Result<()> {
        Runtime::<Canvas, W>::render(self)
    }
}

/// A terminal application: session + events + frame pipeline, composed.
///
/// ```no_run
/// # use program::{DocumentProgram, Flow};
/// # use ansi::events::Event;
/// # fn main() -> std::io::Result<()> {
/// let mut program = DocumentProgram::fullscreen()?;
/// program.run(|runtime, event| match event {
///     Event::Key(_) => Flow::Quit,
///     _ => Flow::Continue,
/// })
/// # }
/// ```
pub struct Program<Context: RuntimeContext> {
    // Field order is drop order: the runtime (and its buffered writer)
    // must flush before `terminal` leaves the alternate screen, or a
    // buffered frame would splatter onto the primary screen.
    runtime: ProgramRuntime<Context>,
    listener: EventListener,
    terminal: TerminalSession,
}

impl<Context: RuntimeContext> Program<Context>
where
    ProgramRuntime<Context>: Render,
{
    /// A fullscreen session: alternate screen, raw mode, hidden cursor.
    pub fn fullscreen() -> io::Result<Self> {
        Self::new(SessionOptions::default())
    }

    /// An *inline* session: the UI renders at the prompt on the primary
    /// screen, its height following the content, and stays in the
    /// scrollback on exit (with the cursor parked on a fresh line below,
    /// so the shell resumes under it). [`Runtime::insert_above`] writes
    /// history above the live region.
    pub fn inline() -> io::Result<Self> {
        Self::new(SessionOptions::default().alternate_screen(false))
    }

    /// Enters a session with the given [`SessionOptions`].
    /// `alternate_screen: false` means an inline session — see
    /// [`inline`](Self::inline).
    pub fn new(options: SessionOptions) -> io::Result<Self> {
        // The encoder plans escape sequences around what this terminal
        // supports (`$TERM`, first tier — an unknown terminal degrades to
        // the core VT100 set) and whether `\n` may scroll (alt screen).
        // Inline rows have no absolute addresses, so those sessions plan
        // relative-only. Raw mode disables ONLCR, so that stays false.
        let inline = !options.alternate_screen;
        let encoder = ui::EncoderOptions {
            alt_screen: options.alternate_screen,
            relative_cursor: inline,
            capabilities: ansi::Capabilities::from_term(&std::env::var("TERM").unwrap_or_default()),
            ..ui::EncoderOptions::default()
        };

        let terminal = TerminalSession::new(options)?;
        let size = terminal.size()?;
        let listener = EventListener::new()?;
        let writer = BufWriter::new(terminal.as_inner()?);
        let runtime = if inline {
            Runtime::inline(size.width, size.height, writer)
        } else {
            Runtime::new(size.width, size.height, writer)
        }
        .with_options(encoder);
        Ok(Self {
            runtime,
            listener,
            terminal,
        })
    }

    pub fn runtime(&mut self) -> &mut ProgramRuntime<Context> {
        &mut self.runtime
    }

    pub fn terminal(&self) -> &TerminalSession {
        &self.terminal
    }

    /// Wakes [`wait`](Self::wait)/[`run`](Self::run) from another thread
    /// (they return with no event / re-check state).
    pub fn waker(&self) -> Waker {
        self.listener.waker()
    }

    /// Waits up to `timeout` (`None` blocks) for the next event.
    /// `Ok(None)` means the wait was interrupted — a timeout or a
    /// [`Waker`] — not that the stream ended. A resize is applied to the
    /// runtime before it is returned.
    pub fn wait(&mut self, timeout: Option<Duration>) -> io::Result<Option<Event>> {
        if !self.listener.poll(timeout)? {
            return Ok(None);
        }
        let Some(event) = self.listener.next().transpose()? else {
            return Ok(None);
        };
        if let Event::Resize(size) = event {
            self.runtime.resize(size.width, size.height);
        }
        Ok(Some(event))
    }

    /// The damage-driven run loop: renders the initial frame, then blocks
    /// for events, drains each burst through `update`, and renders once
    /// if any of them asked to draw. Returns when `update` says
    /// [`Flow::Quit`].
    pub fn run<F>(&mut self, mut update: F) -> io::Result<()>
    where
        F: FnMut(&mut ProgramRuntime<Context>, Event) -> Flow,
    {
        self.runtime.render()?;
        loop {
            let Some(event) = self.wait(None)? else {
                continue;
            };
            let mut flow = self.dispatch(event, &mut update);

            // Drain the whole burst before drawing, so a paste or a
            // flood of key repeats becomes one frame, not hundreds.
            while flow != Flow::Quit {
                match self.wait(Some(Duration::ZERO))? {
                    Some(event) => flow = flow.merge(self.dispatch(event, &mut update)),
                    None => break,
                }
            }

            match flow {
                Flow::Quit => return Ok(()),
                Flow::Draw => self.runtime.render()?,
                Flow::Continue => {}
            }
        }
    }

    fn dispatch<F>(&mut self, event: Event, update: &mut F) -> Flow
    where
        F: FnMut(&mut ProgramRuntime<Context>, Event) -> Flow,
    {
        // A resize already invalidated the runtime; the redraw must not
        // depend on the app remembering to ask for it.
        let baseline = match event {
            Event::Resize(_) => Flow::Draw,
            _ => Flow::Continue,
        };
        baseline.merge(update(&mut self.runtime, event))
    }
}

impl<Context: RuntimeContext> Drop for Program<Context> {
    /// Inline sessions park the cursor on a fresh line below the content
    /// (the UI stays in the scrollback; the prompt returns *under* it) —
    /// this must run while the runtime's writer is still alive, before
    /// the session restores its modes. Fullscreen sessions no-op here;
    /// leaving the alternate screen handles everything.
    fn drop(&mut self) {
        let _ = self.runtime.finish();
    }
}
