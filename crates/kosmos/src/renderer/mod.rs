//! Terminal frame production.
//!
//! The renderer pipeline turns content into terminal bytes in four stages:
//!
//! 1. **Painter** — A drawing context with clipping, translation, and style.
//!    Content paints into a [`Surface`] (usually [`BufferSurface`]) to produce
//!    a grid of cells.
//! 2. **Presenter** — Diffs the new frame against the previous one, detects
//!    scrolls, and emits a list of [`RenderCommand`]s describing only what
//!    changed.
//! 3. **Encoder** — Plans the cheapest cursor movement, deduplicates style
//!    changes, and writes ANSI escape sequences to a writer.
//! 4. **Renderer** — Orchestrates the pipeline: one [`Renderer::render`] call
//!    measures, paints, presents, encodes, and swaps the double buffer.
//!
//! # Double buffering
//!
//! The [`Renderer`] owns a [`DoubleBuffer`]: the front buffer models what the
//! terminal screen shows, the back buffer is where the new frame is composed.
//! After the encoder flushes a frame, the buffers are swapped so the front
//! always matches the screen model.
//!
//! # Surfaces
//!
//! A [`Surface`] is what the painter draws into. The main implementations:
//! - [`BufferSurface`] — writes directly into a [`Buffer`] (the common case).
//! - [`CommandSurface`] / [`Vec<RenderCommand>`] — records commands for
//!   deferred playback.
//! - [`Buffer`] — direct write without arena support.
//! - [`Canvas`] — a [`Surface`] and [`RenderSource`] backed by an existing
//!   buffer.

mod canvas;
mod encoder;
mod painter;
mod presenter;
mod renderer;
mod surface;

#[cfg(test)]
mod tests;

pub use canvas::*;
pub use encoder::*;
pub use painter::*;
pub use presenter::*;
pub use renderer::*;
pub use surface::*;
