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

    // pub fn insert(&mut self, layer: Layer) -> LayerId {
    //     let id = LayerId::from(self.layers.len());
    //     self.layers.push(layer);
    //     id
    // }
    //
    // pub fn relate(&mut self, element: ElementId, layer: LayerId) -> Option<LayerId> {
    //     self.forward.insert(element, layer)
    // }
    //
    // pub fn get(&self, id: LayerId) -> Option<&Layer> {
    //     self.layers.get(id)
    // }
    //
    // pub fn get_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
    //     self.layers.get_mut(id)
    // }
    //
    // pub fn remove(&mut self, id: LayerId) -> Option<Layer> {
    //     let index = id.0;
    //     let layer = self.layers.remove(index);
    //     self.forward.remove(id);
    //     Some(layer)
    // }

    pub fn len(&self) -> usize {
        self.layers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
}
