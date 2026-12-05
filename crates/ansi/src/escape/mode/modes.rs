use super::{Mode, Setting};
use crate::{Escape, ModeSet, Write};
use derive_more::{From, IntoIterator};
use itertools::Itertools;
use std::collections::HashMap;
use std::collections::hash_map::Iter;

/// The settings of multiple terminal modes, keyed by [`Mode`].
#[derive(Debug, Clone, Eq, PartialEq, Default, From, IntoIterator)]
#[repr(transparent)]
#[into_iterator(owned, ref, ref_mut)]
pub struct Modes(HashMap<Mode, Setting>);

impl Modes {
    /// An empty `Modes`.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self(HashMap::default())
    }

    /// An empty `Modes` with room for `capacity` modes.
    #[inline]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self(HashMap::with_capacity(capacity))
    }

    pub fn contains(&self, mode: Mode) -> bool {
        self.0.contains_key(&mode)
    }

    /// Stores `setting` for `mode`, replacing any previous one, and returns
    /// a mutable reference to the stored setting.
    pub fn get(&mut self, mode: Mode) -> Option<&Setting> {
        self.0.get(&mode)
    }

    pub fn insert(&mut self, mode: Mode, setting: Setting) -> Option<Setting> {
        self.0.insert(mode, setting)
    }

    pub fn remove(&mut self, mode: Mode) -> Option<Setting> {
        self.0.remove(&mode)
    }

    /// Marks `mode` as [`Setting::Set`].
    #[inline]
    pub fn set(&mut self, mode: Mode) -> Option<Setting> {
        self.insert(mode, Setting::Set)
    }

    /// Marks `mode` as [`Setting::PermanentlySet`].
    #[inline]
    pub fn set_permanently(&mut self, mode: Mode) -> Option<Setting> {
        self.insert(mode, Setting::PermanentlySet)
    }

    /// Marks `mode` as [`Setting::Reset`].
    #[inline]
    pub fn reset(&mut self, mode: Mode) -> Option<Setting> {
        self.insert(mode, Setting::Reset)
    }

    /// Marks `mode` as [`Setting::PermanentlyReset`].
    #[inline]
    pub fn reset_permanently(&mut self, mode: Mode) -> Option<Setting> {
        self.insert(mode, Setting::PermanentlyReset)
    }

    /// `true` if `mode` is set, temporarily or permanently.
    #[inline]
    pub fn is_set(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_some_and(Setting::is_set)
    }

    /// `true` if `mode` is set and cannot be reset.
    #[inline]
    pub fn is_permanently_set(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_some_and(Setting::is_permanently_set)
    }

    /// `true` if `mode` is reset, temporarily or permanently.
    #[inline]
    pub fn is_reset(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_some_and(Setting::is_reset)
    }

    /// `true` if `mode` is reset and cannot be set.
    #[inline]
    pub fn is_permanently_reset(&self, mode: &Mode) -> bool {
        self.0.get(mode).is_some_and(Setting::is_permanently_reset)
    }

    /// `true` if `mode` is absent or marked [`Setting::NotRecognized`].
    #[inline]
    pub fn is_not_recognized(&self, mode: &Mode) -> bool {
        self.0.get(mode).is_none_or(Setting::is_not_recognized)
    }

    /// `true` if `mode` is reset, temporarily or permanently.
    #[inline]
    pub fn is_none_or_reset(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_none_or(Setting::is_reset)
    }

    /// `true` if `mode` is reset, temporarily or permanently.
    #[inline]
    pub fn is_none_or_permanently_reset(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_none_or(Setting::is_permanently_reset)
    }

    /// `true` if `mode` is reset, temporarily or permanently.
    #[inline]
    pub fn is_none_or_not_recognized(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_none_or(Setting::is_not_recognized)
    }

    /// Returns true when the mode is either set or set permanently.
    #[inline]
    pub fn is_positive(&self, mode: Mode) -> bool {
        self.0
            .get(&mode)
            .is_some_and(|setting| setting.is_set() || setting.is_permanently_set())
    }

    /// Returns true when the mode is either not set, reset, permanently reset, or not recognized.
    #[inline]
    pub fn is_negative(&self, mode: Mode) -> bool {
        self.0.get(&mode).is_none_or(|setting| {
            setting.is_reset() || setting.is_permanently_reset() || setting.is_not_recognized()
        })
    }

    /// The number of modes with a setting.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// An iterator over the modes and their settings.
    #[inline]
    pub fn iter(&self) -> Iter<'_, Mode, Setting> {
        self.0.iter()
    }

    /// A mutable iterator over the modes and their settings.
    #[inline]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Mode, &mut Setting)> {
        self.0.iter_mut()
    }

    /// An iterator over the modes and their reversed settings.
    pub fn reverse(&self) -> impl Iterator<Item = (Mode, Setting)> {
        self.iter().map(|(&m, s)| (m, s.reverse()))
    }

    /// Removes all mode settings.
    #[inline]
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl<M: Into<ModeSet>> FromIterator<M> for Modes {
    /// Constructs a `Modes` from an iterator of key-value pairs.
    ///
    /// If the iterator produces any pairs with equal keys,
    /// all but one of the corresponding values will be dropped.
    fn from_iter<T: IntoIterator<Item = M>>(iter: T) -> Self {
        Self(HashMap::from_iter(
            iter.into_iter().map(|m| m.into().into()),
        ))
    }
}

/// Inserts all new key-values from the iterator and replaces values with existing
/// keys with new values returned from the iterator.
impl<M: Into<ModeSet>> Extend<M> for Modes {
    #[inline]
    fn extend<T: IntoIterator<Item = M>>(&mut self, iter: T) {
        self.0.extend(iter.into_iter().map(|m| {
            let mode_set = m.into();
            (mode_set.mode, mode_set.setting)
        }));
    }

    #[inline]
    fn extend_one(&mut self, m: M) {
        let mode_set = m.into();
        self.0.insert(mode_set.mode, mode_set.setting);
    }

    #[inline]
    fn extend_reserve(&mut self, additional: usize) {
        self.0.reserve(additional);
    }
}

impl Escape for Modes {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        self.iter()
            .try_for_each(|(&mode, &setting)| w.write_escape(ModeSet { mode, setting }))
    }
}
