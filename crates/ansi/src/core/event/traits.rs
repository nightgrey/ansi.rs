use crate::Meta;

/// Marker trait for terminal events.
///
/// Implemented by [`KeyEvent`][crate::KeyEvent],
/// [`PointerEvent`][crate::PointerEvent] and
/// [`ScrollEvent`][crate::ScrollEvent]; the `With*` traits below are
/// implemented on subsets of it.
pub trait EventLike {}

/// An event carrying modifier/lock state ([`Meta`][crate::Meta]).
pub trait WithMeta: EventLike + Sized {
    /// The event's modifier and lock flags.
    fn meta(&self) -> Meta;
    /// Mutable access to the event's modifier and lock flags.
    fn meta_mut(&mut self) -> &mut Meta;

    /// Replaces the modifier flags with `meta`, consuming the event.
    fn and(mut self, meta: Meta) -> Self {
        *self.meta_mut() = meta;
        self
    }

    /// Adds the `Ctrl` modifier.
    fn and_ctrl(mut self) -> Self {
        *self.meta_mut() |= Meta::Ctrl;
        self
    }

    /// Adds the `Alt` (Option) modifier.
    fn and_alt(mut self) -> Self {
        *self.meta_mut() |= Meta::Alt;
        self
    }

    /// Adds the `Shift` modifier.
    fn and_shift(mut self) -> Self {
        *self.meta_mut() |= Meta::Shift;
        self
    }

    /// Adds the `Super` (Command/Windows) modifier.
    fn and_super(mut self) -> Self {
        *self.meta_mut() |= Meta::Super;
        self
    }

    /// Adds the `Hyper` (Mac Hyper key) modifier.
    fn and_hyper(mut self) -> Self {
        *self.meta_mut() |= Meta::Hyper;
        self
    }

    /// Adds the `Meta` (AltGr / Mac Option as Meta) modifier.
    fn and_meta(mut self) -> Self {
        *self.meta_mut() |= Meta::Meta;
        self
    }

    /// Adds the Caps Lock state flag.
    fn and_caps_lock(mut self) -> Self {
        *self.meta_mut() |= Meta::CapsLock;
        self
    }

    /// Adds the Num Lock state flag.
    fn and_num_lock(mut self) -> Self {
        *self.meta_mut() |= Meta::NumLock;
        self
    }

    /// Adds the Scroll Lock state flag.
    fn and_scroll_lock(mut self) -> Self {
        *self.meta_mut() |= Meta::ScrollLock;
        self
    }

    /// Adds the Keypad flag (the event originated in the numpad).
    fn and_keypad(mut self) -> Self {
        *self.meta_mut() |= Meta::Keypad;
        self
    }
}

/// An event carrying a button (pointer or scroll).
pub trait WithButton: EventLike + Sized {
    /// The button type carried by this event.
    type Button;

    /// The event's button.
    fn button(&self) -> &Self::Button;
    /// Mutable access to the event's button.
    fn button_mut(&mut self) -> &mut Self::Button;

    /// Maps the button through `f`, consuming the event.
    fn map<F: FnOnce(&Self::Button) -> Self::Button>(mut self, f: F) -> Self {
        *self.button_mut() = f(self.button());
        self
    }

    /// Replaces the button, consuming the event.
    fn with(mut self, button: Self::Button) -> Self {
        *self.button_mut() = button;
        self
    }
}
