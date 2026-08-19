use crate::Dirty;
use geometry::Rect;
use tree::id;

id!(LayerId);

/// How a layer treats pointer/keyboard input that lands inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusMode {
    /// Captures input within bounds only
    #[default]
    Default,
    /// Input passes through to lower layers
    Bubble,
    /// Captures all input; lower layers blocked
    Capture,
}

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

    /// Dirty flag for incremental redraw
    pub(crate) dirty: Dirty,

    /// Bounding rect in absolute terminal coordinates
    /// (computed during layout, consumed by renderer + input)
    pub(crate) bounds: Rect,
    pub(crate) clip: Rect,
}

impl Layer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_z(mut self, z: i16) -> Self {
        self.z = z;
        self
    }

    #[must_use]
    pub fn with_focus(mut self, focus: FocusMode) -> Self {
        self.focus = focus;
        self
    }

    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    #[must_use]
    pub fn hidden(self) -> Self {
        self.with_visible(false)
    }

    /// The rect the layer's elements last painted into, in absolute
    /// coordinates. Zero until the layer has been painted.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub fn clip(&self) -> Rect {
        self.clip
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
            dirty: Dirty::All,
            bounds: Rect::default(),
            clip: Rect::default(),
        }
    }
}
