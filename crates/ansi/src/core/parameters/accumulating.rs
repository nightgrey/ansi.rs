use crate::{Param, ParameterizedMut, ParametersError, Params};
use utils::bitflags;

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
/// The storage is a [`ParametersArray`](crate::ParametersArray) capped at
/// [`MAX_PARAMETERS`](crate::MAX_PARAMETERS), the maximum parameter count
/// defined by ECMA-48.
///
/// # Semantics
///
/// * An empty field is an **omitted** parameter and accumulates as
///   [`Param::None`] — `CSI ; 5 ~` (first parameter omitted) stays
///   distinguishable from `CSI 0 ; 5 ~` (explicit `0`); readers apply their
///   per-sequence defaults. A trailing `;` before the final character
///   (`CSI 4 ; m`) emits a trailing omitted parameter the same way.
/// * A sequence with no parameter string at all, such as `CSI m`, leaves the
///   parameter list empty ([`has_any`](Self::is_any) is `false`).
/// * Numeric values saturate at `u16::MAX`; overflow of the storage capacity
///   is silently dropped so dispatch still proceeds with whatever fit.
///
/// # Lifecycle
///
/// ```text
/// for each digit byte:    add(byte)
/// for each `;` separator: separate(Separator::Main)
/// for each `:` separator: separate(Separator::Sub)
/// at end of sequence:     finish()
/// ```
///
/// Reuse with [`clear`](Self::clear).
#[derive(Debug, Default, Clone)]
pub struct Accumulating<P> {
    /// The accumulated parameters.
    inner: P,
    /// Decimal value being built from incoming ASCII digits; `None` while no
    /// digit has arrived for the current field — i.e. an omitted parameter.
    value: Option<u16>,
    state: State,
}
impl<P: ParameterizedMut> Accumulating<P> {
    pub fn new(inner: P) -> Self {
        Self {
            inner,
            value: None,
            state: State::None,
        }
    }

    /// Accumulate the next byte.
    pub fn feed(&mut self, byte: u8) -> Result<(), ParametersError> {
        match byte {
            b'0'..=b'9' => self.push_digit(byte),
            b';' => self.push_main(),
            b':' => self.push_sub(),
            _ => Err(ParametersError::Invalid),
        }
    }

    /// Feed one ASCII digit byte (`b'0'`..`b'9'`).
    #[inline]
    pub fn push_digit(&mut self, digit: u8) -> Result<(), ParametersError> {
        self.value = Some(
            self.value
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(u16::from(digit - b'0')),
        );
        self.set(State::Any);
        Ok(())
    }

    /// Start a new main parameter.
    pub fn push_main(&mut self) -> Result<(), ParametersError> {
        // Set is_pending *before* flush so a leading `;` (CSI ;4m)
        // still pushes the omitted parameter. flush resets is_pending,
        // so set it again after to mark the freshly opened slot.
        self.set(State::Pending);
        self.push_pending()?;
        self.unset(State::Sub);
        self.set(State::Pending | State::Any);
        Ok(())
    }

    /// Start a new sub-parameter.
    pub fn push_sub(&mut self) -> Result<(), ParametersError> {
        let value = Param::from(self.value.take());
        if self.is(State::Sub) {
            // Already in a sub group — extend the current group.
            self.inner
                .try_extend(value)
                .map_err(|_| ParametersError::Overflow)?;
        } else if self.is(State::Pending) {
            // A `;` opened a new main param; the first `:` sub starts it
            // as its own group.
            self.inner
                .try_push(value)
                .map_err(|_| ParametersError::Overflow)?;
        } else {
            // No `;` was seen; extend the current (or create if empty) group.
            self.inner
                .try_extend(value)
                .map_err(|_| ParametersError::Overflow)?;
        }

        self.unset(State::Pending);
        self.set(State::Sub | State::Any);
        Ok(())
    }

    /// Called when the final character of the sequence is reached.
    ///
    /// Materializes any pending value and resets the in-flight state so the
    /// accumulator is ready for inspection (or reuse after [`clear`](Self::clear)).
    #[inline]
    pub fn flush(&mut self) -> Result<(), ParametersError> {
        self.push_pending()?;
        // Reset transient state; `params` is left intact for reading.
        self.unset(State::Sub | State::Pending);
        Ok(())
    }

    /// Reset the accumulator to its initial empty state.
    #[inline]
    pub fn clear(&mut self) {
        self.value = None;
        self.inner.clear();
        self.state.clear();
    }

    /// Total accumulated parameters, counted flat.
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// `true` if no parameters have been accumulated at all.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Total value capacity of the storage.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    /// Returns `true` when any valid parameter byte was seen.
    #[inline]
    pub fn is_any(&self) -> bool {
        self.is(State::Any)
    }

    #[inline]
    pub fn as_params(&self) -> Params<'_> {
        self.inner.as_params()
    }

    /// Consumes the accumulator, returning the underlying storage.
    #[inline]
    pub fn into_inner(self) -> P {
        self.inner
    }

    /// Push the pending value (or an omitted [`Param::None`]) into the
    /// parameters using whatever group mode is active, then clear it.
    ///
    /// Conditional: if neither a digit (`value`) nor a separator
    /// (`is_pending`) has been seen, nothing is pushed — keeping `CSI m`
    /// (no params) distinguishable from `CSI 0 m` (one explicit `0`).
    #[inline]
    fn push_pending(&mut self) -> Result<(), ParametersError> {
        if self.value.is_none() && !self.is(State::Pending) {
            return Ok(());
        }

        let value = Param::from(self.value.take());
        if self.is(State::Sub) {
            self.inner.try_extend(value)
        } else {
            self.inner.try_push(value)
        }
        .map_err(|_| ParametersError::Overflow)?;

        self.unset(State::Pending);
        Ok(())
    }

    fn set(&mut self, state: State) {
        self.state.insert(state)
    }

    fn unset(&mut self, state: State) {
        self.state.remove(state)
    }

    fn is(&self, state: State) -> bool {
        self.state.contains(state)
    }
}
impl<P: ParameterizedMut> From<P> for Accumulating<P> {
    fn from(inner: P) -> Self {
        Self::new(inner)
    }
}

bitflags! {
    #[derive(Default)]
    struct State: u16 {
        /// Represents whether a `:` separator has been seen since the last `;` separator.
        /// Decides whether the current value belongs to an active sub group.
        const Sub = 0;
        /// Represents whether a `;` has opened a fresh main parameter slot that did not receive a value yet.
        const Pending = 1;
        /// Represents whether any valid parameter byte was accumulated at all.
        const Any = 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Parameterized, Parameters};
    use utils::Nested;

    type ParametersAccumulator = Accumulating<Parameters>;

    fn accumulate(s: &str) -> ParametersAccumulator {
        let mut acc = ParametersAccumulator::default();
        for byte in s.bytes() {
            let _ = acc.feed(byte);
        }
        acc.flush();
        acc
    }

    #[test]
    fn empty_input_accumulates_nothing() {
        let acc = accumulate("");
        assert!(acc.is_empty());
        assert!(!acc.is_any());
    }

    #[test]
    fn omission_is_preserved() {
        let acc = accumulate(";5");
        assert!(acc.is_any());
        let pa = acc.into_inner();
        assert_eq!(pa.count(), 2);
        assert_eq!(pa.main(0), None);
        assert_eq!(pa.main(1), Some(5));

        let acc = accumulate("0;5");
        let pa = acc.into_inner();
        assert_eq!(pa.main(0), Some(0));

        // Trailing `;`: a trailing omitted parameter.
        let acc = accumulate("4;");
        let pa = acc.into_inner();
        assert_eq!(pa.count(), 2);
        assert_eq!(pa.main(0), Some(4));
        assert_eq!(pa.main(1), None);
    }

    #[test]
    fn subparameters_group() {
        let acc = accumulate("38:2:255;1");
        let pa = acc.into_inner();
        assert_eq!(pa.count(), 2);
        assert_eq!(pa.main(0), Some(38));
        assert_eq!(pa.sub(0, 1), Some(2));
        assert_eq!(pa.sub(0, 2), Some(255));
        assert!(pa.has_subs(0));
        assert_eq!(pa.main(1), Some(1));
        assert!(!pa.has_subs(1));
        assert_eq!(pa.len(), 4);
    }
}
