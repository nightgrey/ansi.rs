mod program;
mod renderer;
mod geometry;
mod tracked;
mod layer;
mod common;
mod presenter;
mod encoder;
mod draw;
mod error;

pub use program::*;
pub use renderer::*;
pub use geometry::*;
pub use tracked::*;
pub use layer::*;
pub use common::*;
pub use presenter::*;
pub use encoder::*;
pub use draw::*;
pub use error::*;
use crate::Document;

#[test]
fn qwe() {
    let stdout = std::io::stdout();
    let mut program = Program::new(Document::new(), stdout);
    program.renderer.buffer.resize(100, 100);
    program.frame().unwrap();
}