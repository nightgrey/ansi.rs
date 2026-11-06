use crate::{Escape, Mode, Setting, ResetMode, SetMode, Write};

/// A set mode.
#[derive(Copy, Debug)]
#[derive_const(Clone, Eq, PartialEq)]
pub struct ModeSet {
    pub mode: Mode,
    pub setting: Setting
}

impl ModeSet {
    pub fn new(mode: Mode, setting: Setting) -> Self {
        Self {
            mode, setting
        }
    }
}

impl Escape for ModeSet {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        match self.setting {
            Setting::Set | Setting::PermanentlySet => w.write_escape(SetMode(self.mode)),
            Setting::Reset | Setting::PermanentlyReset => w.write_escape(ResetMode(self.mode)),
            Setting::NotRecognized => Ok(()),
        }
    }
}

impl From<(Mode, Setting)> for ModeSet {
    fn from(value: (Mode, Setting)) -> Self {
        ModeSet {
            mode: value.0,
            setting: value.1
        }
    }
}

impl From<ModeSet> for (Mode, Setting) {
    fn from(value: ModeSet) -> Self {
        (value.mode, value.setting)
    }
}