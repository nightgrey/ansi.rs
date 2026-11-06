use number::{Max, One, SaturatingAdd, Zero};
use std::fmt::{Debug, Formatter};
use std::marker::Destruct;
use std::ops::Add;

/// Edge insets for padding or margins.
///
/// Represents spacing on four sides.
///
/// # Example
///
/// ```rust
/// use geometry::Edges;
///
/// let edges = Edges::new(1, 2, 1, 2);  // top, right, bottom, left
/// assert_eq!(edges.horizontal(), 4);  // left + right
/// assert_eq!(edges.vertical(), 2);     // top + bottom
/// ```
#[derive(Copy)]
#[derive_const(Clone, Default, PartialEq, Eq)]
pub struct Edges<T = u16> {
    /// Spacing from the top edge.
    pub top: T,

    /// Spacing from the right edge.
    pub right: T,

    /// Spacing from the bottom edge.
    pub bottom: T,

    /// Spacing from the left edge.
    pub left: T,
}
const impl<T> Edges<T> {
    /// Create edges with individual values for each side.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::new(1, 2, 3, 4);  // top, right, bottom, left
    /// assert_eq!(edges.top, 1);
    /// assert_eq!(edges.right, 2);
    /// ```
    pub fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Calculate total horizontal spacing (left + right).
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::new(1, 2, 1, 3);
    /// assert_eq!(edges.horizontal(), 5);  // 3 + 2
    /// ```
    pub fn horizontal(&self) -> T
    where
        T: Copy + [const] Add<Output = T>,
    {
        self.left + self.right
    }

    /// Calculate total horizontal spacing (left + right) saturating on overflow.
    pub fn saturating_horizontal(&self) -> T
    where
        T: Copy + [const] SaturatingAdd<T, Output = T>,
    {
        self.left.saturating_add(self.right)
    }

    /// Calculate total vertical spacing (top + bottom).
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::new(2, 1, 3, 1);
    /// assert_eq!(edges.vertical(), 5);  // 2 + 3
    /// ```
    pub fn vertical(&self) -> T
    where
        T: Copy + [const] Add<Output = T>,
    {
        self.top + self.bottom
    }

    /// Calculate total vertical spacing (top + bottom) saturating on overflow.
    pub fn saturating_vertical(&self) -> T
    where
        T: Copy + [const] SaturatingAdd<T, Output = T>,
    {
        self.top.saturating_add(self.bottom)
    }
}
const impl<T: Copy> Edges<T> {
    /// Create edges with horizontal spacing only.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::new_horizontal(2);  // 2 on left/right
    /// assert_eq!(edges.left, 2);
    /// assert_eq!(edges.right, 2);
    /// ```
    pub fn new_horizontal(value: T) -> Self
    where
        T: [const] Default,
    {
        Self {
            top: Default::default(),
            right: value,
            bottom: Default::default(),
            left: value,
        }
    }

    /// Create edges with vertical spacing only.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::new_vertical(2);  // 2 on top/bottom
    /// assert_eq!(edges.top, 2);
    /// assert_eq!(edges.bottom, 2);
    /// ```
    pub fn new_vertical(value: T) -> Self
    where
        T: [const] Default,
    {
        Self {
            top: value,
            right: Default::default(),
            bottom: value,
            left: Default::default(),
        }
    }

    /// Create edges with different horizontal and vertical spacing.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal spacing (left and right)
    /// * `y` - Vertical spacing (top and bottom)
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::symmetric(2, 1);  // 2 on left/right, 1 on top/bottom
    /// assert_eq!(edges.left, 2);
    /// assert_eq!(edges.right, 2);
    /// assert_eq!(edges.top, 1);
    /// assert_eq!(edges.bottom, 1);
    /// ```
    pub fn symmetric(x: T, y: T) -> Self {
        Self {
            top: y,
            right: x,
            bottom: y,
            left: x,
        }
    }

    /// Create edges with the same spacing on all sides.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Edges;
    /// let edges = Edges::all(2);  // 2 on all sides
    /// assert_eq!(edges.horizontal(), 4);
    /// assert_eq!(edges.vertical(), 4);
    /// ```
    pub fn all(n: T) -> Self {
        Self {
            top: n,
            right: n,
            bottom: n,
            left: n,
        }
    }
}

const impl<T: [const] Default> Edges<T> {
    pub fn empty() -> Self {
        Self {
            top: T::default(),
            right: T::default(),
            bottom: T::default(),
            left: T::default(),
        }
    }
}

const impl<T: [const] Zero> Edges<T> {
    pub const ZERO: Self = Self::new(T::ZERO, T::ZERO, T::ZERO, T::ZERO);
}

const impl<T: [const] One> Edges<T> {
    pub const ONE: Self = Self::new(T::ONE, T::ONE, T::ONE, T::ONE);
}

const impl<T: [const] Max> Edges<T> {
    pub const MAX: Self = Self::new(T::MAX, T::MAX, T::MAX, T::MAX);
}

const impl<T: Copy> From<T> for Edges<T> {
    fn from(value: T) -> Self {
        Self::all(value)
    }
}

const impl<T> From<(T, T)> for Edges<T>
where
    T: [const] Destruct,
    T: std::marker::Copy,
{
    fn from(value: (T, T)) -> Self {
        Self::symmetric(value.0, value.1)
    }
}

const impl<T> From<(T, T, T)> for Edges<T>
where
    T: [const] Destruct,
    T: std::marker::Copy,
{
    fn from(value: (T, T, T)) -> Self {
        Self::new(value.0, value.1, value.2, value.0)
    }
}

const impl<T> From<(T, T, T, T)> for Edges<T>
where
    T: [const] Destruct,
{
    fn from(value: (T, T, T, T)) -> Self {
        Self::new(value.0, value.1, value.2, value.3)
    }
}
impl<T: Debug + Zero + PartialEq> Debug for Edges<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match (
            self.top != T::ZERO,
            self.bottom != T::ZERO,
            self.right != T::ZERO,
            self.left != T::ZERO,
        ) {
            (false, false, false, false) => write!(f, "Edges::ZERO"),
            (false, false, false, true) => f.debug_tuple("Edges::Left").field(&self.left).finish(),
            (false, false, true, false) => {
                f.debug_tuple("Edges::Right").field(&self.right).finish()
            }
            (false, true, false, false) => f.debug_tuple("Edges::Top").field(&self.top).finish(),
            (true, false, false, false) => {
                f.debug_tuple("Edges::Bottom").field(&self.bottom).finish()
            }
            (true, true, false, false) => f
                .debug_tuple("Edges::Vertical")
                .field(&self.top)
                .field(&self.bottom)
                .finish(),
            (false, false, true, true) => f
                .debug_tuple("Edges::Horizontal")
                .field(&self.left)
                .field(&self.right)
                .finish(),
            (_, _, _, _) => f
                .debug_struct("Edges")
                .field("top", &self.top)
                .field("bottom", &self.bottom)
                .field("left", &self.left)
                .field("right", &self.right)
                .finish(),
        }
    }
}
