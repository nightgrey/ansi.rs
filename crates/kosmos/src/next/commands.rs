use super::*;
use ::geometry::{Bounds, Point, Size};
use flume::{Sender};

pub enum Command {
    Resize(Size),
    Fit,
    Viewport(ViewportMode),
    Draw,
    Suspend,
    Resume,
    Quit,
}
#[derive(Clone)]
pub struct Control(Sender<Command>);

pub enum RenderCommand {
    Resize(Size),
    Fit,
    // Layer(LayerId, LayerCommand),
    Invalidate(Bounds),
}
