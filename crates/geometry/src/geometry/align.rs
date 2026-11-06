use crate::Sides;

/// One of the two screen axes.
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum Axis {
    /// Left to right (the x axis).
    Horizontal,
    /// Top to bottom (the y axis).
    Vertical,
}

/// Position along one axis, relative to its container.
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum Align {
    /// The start of the axis (left / top).
    Start,
    /// The middle of the axis.
    Center,
    /// The end of the axis (right / bottom).
    End,
}

/// Alignment on both axes at once: horizontal in `horizontal`, vertical in
/// `vertical`.
pub type Alignment = Sides<Align>;

#[allow(non_upper_case_globals)]
impl Alignment {
    /// Top edge, left corner.
    pub const TopLeft: Self = Self::new(Align::Start, Align::Start);
    /// Top edge, centered.
    pub const Top: Self = Self::new(Align::Center, Align::Start);
    /// Top edge, right corner.
    pub const TopRight: Self = Self::new(Align::End, Align::Start);

    /// Left edge, centered.
    pub const Left: Self = Self::new(Align::Start, Align::Center);
    /// Dead center.
    pub const Center: Self = Self::new(Align::Center, Align::Center);
    /// Right edge, centered.
    pub const Right: Self = Self::new(Align::End, Align::Center);

    /// Bottom edge, left corner.
    pub const BottomLeft: Self = Self::new(Align::Start, Align::End);
    /// Bottom edge, centered.
    pub const Bottom: Self = Self::new(Align::Center, Align::End);
    /// Bottom edge, right corner.
    pub const BottomRight: Self = Self::new(Align::End, Align::End);
}
