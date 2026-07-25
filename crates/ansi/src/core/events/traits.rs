use std::borrow::Cow;
use crate::Meta;

pub trait EventLike {}

pub trait WithMeta: EventLike + Sized {
    fn meta(&self) -> Meta;
    fn meta_mut(&mut self) -> &mut Meta;

    fn and(mut self, meta: Meta) -> Self {
        *self.meta_mut() = meta;
        self
    }

    fn and_ctrl(mut self) -> Self {
        *self.meta_mut() |= Meta::Ctrl;
        self
    }

    fn and_alt(mut self) -> Self {
        *self.meta_mut() |= Meta::Alt;
        self
    }

    fn and_shift(mut self) -> Self {
        *self.meta_mut() |= Meta::Shift;
        self
    }

    fn and_super(mut self) -> Self {
        *self.meta_mut() |= Meta::Super;
        self
    }

    fn and_hyper(mut self) -> Self {
        *self.meta_mut() |= Meta::Hyper;
        self
    }

    fn and_meta(mut self) -> Self {
        *self.meta_mut() |= Meta::Meta;
        self
    }

    fn and_caps_lock(mut self) -> Self {
        *self.meta_mut() |= Meta::CapsLock;
        self
    }

    fn and_num_lock(mut self) -> Self {
        *self.meta_mut() |= Meta::NumLock;
        self
    }

    fn and_scroll_lock(mut self) -> Self {
        *self.meta_mut() |= Meta::ScrollLock;
        self
    }

    fn and_keypad(mut self) -> Self {
        *self.meta_mut() |= Meta::Keypad;
        self
    }
}

pub trait WithButton: EventLike + Sized {
    type Button;
    
    fn button(&self) -> &Self::Button;
    fn button_mut(&mut self) -> &mut Self::Button;

    fn map<F: FnOnce(&Self::Button) -> Self::Button>(mut self, f: F) -> Self {
        *self.button_mut() = f(self.button());
        self
    }

    fn with(mut self, button: Self::Button) -> Self {
        *self.button_mut() = button;
        self
    }
}