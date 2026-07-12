use utils::{Nested, NestedArray, NestedMut, NestedPush, TryNestedMut};
use derive_more::{Deref, DerefMut};
use crate::Params;

/// Which separator was encountered in the parameter string.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Separator {
    /// `;` — starts a new main parameter.
    Main,
    /// `:` — starts a new sub-parameter within the current main parameter.
    Sub,
}
/// Accumulator for the numeric parameter string of an ECMA-48 CSI or DCS
/// control sequence.
///
/// A parameter string is a sequence of decimal digits separated by `;` and `:`.
/// The accumulator distinguishes two levels:
///
/// | Separator | Meaning |
/// |-----------|---------|
/// | `;`       | Starts a new *main* parameter. |
/// | `:`       | Starts a new *sub-parameter* inside the current main parameter. |
///
/// The storage is capped at 32 entries, the maximum parameter count defined by
/// ECMA-48. The type derefs to an [`ArrayVec`] of [`Param`] values so the
/// finished list can be inspected directly.
///
/// # Semantics
///
/// * Empty main parameters default to `0`. Leading or repeated `;` separators
///   therefore create a `Param::None`, and a trailing `;` before the final
///   character (e.g. `CSI 4 ; m`) also emits a trailing `Param::None`.
/// * Empty sub-parameters default to `0`, so `1::3` is parsed as
///   `[Main(1), Sub(0), Sub(3)]`.
/// * A sequence with no separator at all, such as `CSI m`, leaves the
///   parameter list empty.
/// * Numeric values saturate at `u16::MAX`; overflow of the 32-entry capacity
///   is silently dropped so dispatch still proceeds with whatever fit.
///
/// # Lifecycle
///
/// ```text
/// for each digit byte:    push_digit(byte)
/// for each `;` separator: push_separator(Separator::Main)  // or push_main()
/// for each `:` separator: push_separator(Separator::Sub)   // or push_sub()
/// at end of sequence:     finish()
/// ```
///
/// Reuse with [`clear`](Self::clear).
#[derive(Debug, Default, Clone, Deref, DerefMut)]
pub struct AccumulatingParameters<const N: usize = 32> {
    /// Flat list of parsed parameters.
    #[deref]
    #[deref_mut]
    inner: NestedArray<u16, N>,
    /// Decimal value being built from incoming ASCII digits.
    current: Option<u16>,
    /// Whether a `:` has been seen since the last `;` — i.e. whether `current`
    /// belongs to an active sub-parameter group.
    in_group: bool,
    /// Whether a `;` has opened a fresh main-parameter slot not yet filled.
    /// Distinguishes `CSI 4 ; m` (trailing `;` → emit `None`) from `CSI m`
    /// (no separator → stay empty).
    is_pending: bool,
}

// --- Core API --------------------------------------------------------------

impl AccumulatingParameters {
    /// Feed one ASCII digit byte (`b'0'`..`b'9'`).
    #[inline]
    pub fn add(&mut self, digit: u8) {
        self.current = Some(
            self.current
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(u16::from(digit - b'0')),
        );
    }

    /// Feed a separator (`;` or `:`).
    ///
    /// Convenience wrapper around [`push_main`](Self::push_main) and
    /// [`push_sub`](Self::push_sub) for code that already has a
    /// [`Separator`] value.
    #[inline]
    pub fn separate(&mut self, separator: Separator) {
        match separator {
            // Handle a `;` separator — finishes the current value (if any) and
            // opens a fresh main-parameter slot.
            Separator::Main => {
                self.flush();
                self.in_group = false;
                self.is_pending = true;
            }
            // Handle a `:` separator — finishes the current value (if any) as a
            // sub-parameter within the current main parameter.
            Separator::Sub => {
                let value = self.current.take().unwrap_or(0);
                if self.in_group {
                    let _ = self.inner.try_extend_one(value);
                } else {
                    // First sub in this group: emit as Main, then mark group active.
                    if self.inner.try_extend_one(value).is_ok() {
                        self.in_group = true;
                    }
                }
                self.is_pending = false;
            }
        }
    }

    /// Push `current` (or a default) into `params` using whatever group mode
    /// is active, then clear `current`. Also handles the `is_pending` default.
    #[inline]
    pub fn flush(&mut self) {
        let value = self.current.take().unwrap_or(0);
        let _result = if self.in_group {
            self.inner.try_extend_one(value)
        } else {
            self.inner.try_push_one(value)
        };

        self.is_pending = false;
    }

    /// Reset the accumulator to its initial empty state.
    #[inline]
    pub fn clear(&mut self) {
        self.inner.clear();
        self.current = None;
        self.in_group = false;
        self.is_pending = false;
    }

    /// Called when the final character of the sequence is reached.
    ///
    /// Materializes any pending value and resets the in-flight state so the
    /// accumulator is ready for inspection (or reuse after [`clear`](Self::clear)).
    #[inline]
    pub fn finish(&mut self) {
        self.flush();
        // Reset transient state; `params` is left intact for reading.
        self.in_group = false;
        self.is_pending = false;
    }

    /// Returns a slice of the finished parameters.
    #[inline]
    pub fn as_params(&self) -> Params<'_> {
        Params::from_raw_parts(self.inner.as_inner(), self.inner.as_indexes())
    }
}
