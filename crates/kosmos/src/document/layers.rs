use crate::{ElementId, Layer, LayerId};
use derive_more::{Deref, DerefMut};
use tree::Secondary;

#[derive(Deref, DerefMut, Clone, Debug, Default)]
pub struct Layers {
    #[deref]
    #[deref_mut]
    layers: Vec<Layer>,
    /// O(1) lookup from element → owning layer (for focus routing)
    forward: Secondary<ElementId, LayerId>,
}

impl Layers {
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            forward: Secondary::default(),
        }
    }

    pub fn len(&self) -> usize {
        self.layers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
}
