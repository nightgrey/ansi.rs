use crate::ElementId;
use geometry::Rect;
use std::ops::{Index, IndexMut};
use tree::id;
use tree::{Id, NodeEdge, Partition, Secondary, Tree};

id!(LayerId);

/// A paint/input stratum.
///
/// A layer owns no elements of its own — elements *join* it
/// ([`Document::assign`](crate::Document::assign)), and the join is inherited
/// by the whole subtree until another assignment overrides it. What the layer
/// itself carries is the policy the document cannot derive from the tree:
/// where the subtree lands in the paint order ([`z`](Self::z)), whether it is
/// drawn at all, and how it answers input.
///
/// Layers are strictly about *ordering*, not placement: an element's geometry
/// still comes from its parent in the ordinary layout flow. Use
/// `position: Absolute` when an overlay must also escape the flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layer {
    /// Paint order. Lower paints first; ties keep creation order.
    pub z: i16,

    /// Whether the layer's elements are painted at all. A hidden layer still
    /// occupies its space in the base layout — it is a paint-time switch, not
    /// [`Display::None`](crate::Display).
    pub visible: bool,

    /// Focus management policy
    pub focus: FocusMode,

    /// Bounding rect in absolute terminal coordinates
    /// (computed during layout, consumed by renderer + input)
    pub(crate) bounds: Rect,
}

impl Layer {
    /// A visible layer at `z: 0` with default focus policy.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the paint order.
    #[must_use]
    pub fn z(mut self, z: i16) -> Self {
        self.z = z;
        self
    }

    /// Sets how the layer answers input.
    #[must_use]
    pub fn focus(mut self, focus: FocusMode) -> Self {
        self.focus = focus;
        self
    }

    /// Sets whether the layer's elements are painted.
    #[must_use]
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// A hidden layer: its elements are skipped by the paint pass.
    #[must_use]
    pub fn hidden(self) -> Self {
        self.visible(false)
    }

    /// The rect the layer's elements last painted into, in absolute
    /// coordinates. Zero until the layer has been painted.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
}

// Not derived: a layer nobody asked to hide is *visible*, and `bool`'s
// default is `false` — a derived `Default` would silently make every new
// layer invisible.
impl Default for Layer {
    fn default() -> Self {
        Self {
            z: 0,
            visible: true,
            focus: FocusMode::default(),
            bounds: Rect::default(),
        }
    }
}

/// The document's layer table: the layers themselves, the element → layer
/// assignments, and the resolved index the paint pass reads.
///
/// Assignment is *inherited*: an element that joins a layer takes its whole
/// subtree with it, until a descendant joins another one. That is what makes
/// a layer a stratum rather than a list — you tag the one element that opens
/// the overlay, not every node inside it.
///
/// [`resolve`](Self::reindex) turns those sparse assignments into a dense
/// partition in a single O(n) tree walk; everything downstream
/// ([`get`](Self::layer_of), [`elements`](Self::elements_of),
/// [`order`](Self::order)) is then O(1) lookups against it.
#[derive(Debug, Clone)]
pub struct Layers {
    /// Indexed by a layer id's slot index; `layers[0]` is [`Self::root`].
    layers: Vec<Layer>,
    /// The *authored* assignments — one entry per element that explicitly
    /// joined a layer. Descendants are not stored here; they are derived.
    relations: Secondary<ElementId, LayerId>,
    /// The *resolved* assignments — every element, both directions.
    partition: Partition<ElementId, LayerId>,
    /// Layer ids by `(z, creation order)`: the paint order.
    order: Vec<LayerId>,
    /// Scratch for [`resolve`](Self::reindex): the ancestor layer to restore
    /// when a subtree ends.
    stack: Vec<LayerId>,
}

impl Layers {
    /// The layer every element belongs to until it is assigned another one.
    /// Always present and never removable — it is the document itself.
    ///
    /// Not `LayerId::none()`: the null key's slot index is `u32::MAX`, which
    /// as a partition group would ask for four billion buckets. Layer ids are
    /// dense indices from zero, and the base is the first of them.
    #[must_use]
    pub fn root() -> LayerId {
        LayerId::from(0usize)
    }

    /// A table holding just the base layer.
    #[must_use]
    pub fn new() -> Self {
        Self {
            layers: vec![Layer::default()],
            relations: Secondary::default(),
            partition: Partition::default(),
            order: vec![Self::root()],
            stack: Vec::new(),
        }
    }

    /// Creates a layer and returns its id.
    pub fn push(&mut self, layer: Layer) -> LayerId {
        let id = LayerId::from(self.layers.len());
        self.layers.push(layer);
        self.reorder();
        id
    }

    /// Puts `element` — and, by inheritance, its subtree — in `layer`.
    /// Returns the previous explicit assignment, if any.
    ///
    /// Takes effect at the next [`resolve`](Self::reindex).
    pub fn insert(&mut self, element: ElementId, layer: LayerId) -> Option<LayerId> {
        self.relations.insert(element, layer)
    }

    /// Drops `element`'s explicit assignment, so it inherits from its parent
    /// again.
    pub fn remove(&mut self, element: ElementId) -> Option<LayerId> {
        self.relations.remove(element)
    }

    /// Resolves inheritance and rebuilds the index. O(n).
    pub fn reindex<V>(&mut self, tree: &Tree<ElementId, V>, root: ElementId) {
        let relations = &self.relations;
        let stack = &mut self.stack;
        let base = Self::root();
        stack.clear();

        self.partition.reindex(|sink| {
            let mut current = base;
            for edge in tree.traverse(root) {
                match edge {
                    NodeEdge::Start(element) => {
                        stack.push(current);
                        current = relations.get(element).copied().unwrap_or(current);
                        sink.push(element, current);
                    }
                    NodeEdge::End(_) => current = stack.pop().unwrap_or(base),
                }
            }
        });
    }

    /// The layer itself.
    pub fn get(&self, layer: LayerId) -> Option<&Layer> {
        self.layers.get(layer.index())
    }

    pub fn get_mut(&mut self, layer: LayerId) -> Option<&mut Layer> {
        self.layers.get_mut(layer.index())
    }

    /// The layer `element` resolved into, or `None` before the first
    /// [`resolve`](Self::reindex) (or for an element outside the tree).
    pub fn layer_of(&self, element: ElementId) -> LayerId {
        self.partition.get(element).copied().unwrap_or(Self::root())
    }

    /// Whether `element` was *explicitly* assigned to a layer, as opposed to
    /// merely inheriting one from an ancestor. `resolve_layer_bounds` counts
    /// these roots (and only these) when computing a layer's bounding rect.
    pub fn is_assigned(&self, element: ElementId) -> bool {
        self.relations.get(element).is_some()
    }

    /// Every element resolved into `layer`, in document order. Empty before
    /// the first [`resolve`](Self::reindex).
    pub fn elements_of(&self, layer: LayerId) -> &[ElementId] {
        self.partition.get_related(layer)
    }

    /// The layers in paint order: lowest `z` first, creation order breaking
    /// ties. Includes hidden layers — the paint pass skips those, so input
    /// routing can still walk the full stack top-down.
    pub fn order(&self) -> &[LayerId] {
        &self.order
    }

    /// The number of layers, including the base layer.
    pub fn len(&self) -> usize {
        self.layers.len()
    }

    /// Drops every element assignment and the resolved index, keeping the
    /// layer table itself. For when the document's elements go away but the
    /// strata the app defined do not.
    pub fn detach(&mut self) {
        self.relations.clear();
        self.partition.reindex(|_| {});
    }

    /// Re-sorts [`order`](Self::order). Called whenever a layer is added; a
    /// caller that mutates `z` through [`layer_mut`](Self::get_mut) has to
    /// ask for it.
    pub fn reorder(&mut self) {
        let (order, layers) = (&mut self.order, &self.layers);
        order.clear();
        order.extend((0..layers.len()).map(LayerId::from));
        // Stable, so equal `z` keeps creation order — the same rule a tree
        // walk gives siblings.
        order.sort_by_key(|id| layers[id.index()].z);
    }
}

impl Default for Layers {
    fn default() -> Self {
        Self::new()
    }
}
impl Index<LayerId> for Layers {
    type Output = Layer;

    #[inline]
    fn index(&self, index: LayerId) -> &Self::Output {
        &self.layers[index.index()]
    }
}

impl IndexMut<LayerId> for Layers {
    #[inline]
    fn index_mut(&mut self, index: LayerId) -> &mut Self::Output {
        &mut self.layers[index.index()]
    }
}

impl Index<ElementId> for Layers {
    type Output = LayerId;

    #[inline]
    fn index(&self, element: ElementId) -> &Self::Output {
        &self.partition[element]
    }
}

/// How a layer treats pointer/keyboard input that lands inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusMode {
    /// Captures input within bounds only
    #[default]
    Bounds,
    /// Input passes through to lower layers
    Bubble,
    /// Captures all input; lower layers blocked
    Capture,
}
