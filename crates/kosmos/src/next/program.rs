use std::io;
use flume::{Receiver};
use super::*;
use std::io::Write;
use ::geometry::{Size, Point};
use crate::Graphemes;
use crate::next::tracked::Tracked;

pub enum Command {
    Resize(Size),
    Scroll(Point<i16>),
    Viewport(Screen),
    Redraw,
    Suspend,
    Resume,
    Quit,
}

pub struct Program<D: Draw, W: Write> {
    pub geometry: Tracked<Geometry>,
    pub renderer: Renderer<D>,
    pub presenter: Presenter,
    pub encoder: Encoder<W>,
    pub arena: Graphemes,
}

impl<D: Draw, W: Write> Program<D, W> {
    pub fn new(draw: D, write: W) -> Self {
        Self {
            geometry: Tracked::default(),
            renderer: Renderer::new(draw),
            presenter: Presenter::new(),
            encoder: Encoder::new(write),
            arena: Graphemes::new(),
        }
    }


    pub fn frame(&mut self) ->  Result<()> {
        if self.renderer.should_measure() {
            let measured = self.renderer.measure(&self.geometry)?;
            let _ = self.geometry.fit(measured);
        }

        let diff = self.geometry.diff();

        let commands = self.presenter.present(&mut self.renderer.buffer.back, &self.renderer.buffer.front)?;
        self.encoder.encode(&commands, &self.geometry, &self.arena)?;

        self.encoder.flush()?;
        self.geometry.commit();
        Ok(())
    }
}

