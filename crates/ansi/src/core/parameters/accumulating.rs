use crate::{Param, ParameterizedMut, ParametersArray, Params, MAX_PARAMETERS};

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
/// The storage is a [`ParametersArray`] capped at [`MAX_PARAMETERS`], the
/// maximum parameter count defined by ECMA-48.
///
/// # Semantics
///
/// * An empty field is an **omitted** parameter and accumulates as
///   [`Param::None`] — `CSI ; 5 ~` (first parameter omitted) stays
///   distinguishable from `CSI 0 ; 5 ~` (explicit `0`); readers apply their
///   per-sequence defaults. A trailing `;` before the final character
///   (`CSI 4 ; m`) emits a trailing omitted parameter the same way.
/// * A sequence with no parameter string at all, such as `CSI m`, leaves the
///   parameter list empty ([`has_any`](Self::did_accumulate) is `false`).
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
    /// Whether a `:` has been seen since the last `;` — i.e. whether `current`
    /// belongs to an active sub-parameter group.
    in_group: bool,
    /// Whether a `;` has opened a fresh main-parameter slot not yet filled.
    /// Distinguishes `CSI 4 ; m` (trailing `;` → emit `None`) from `CSI m`
    /// (no separator → stay empty).
    is_pending: bool,
    /// Whether any parameter byte (digit or `;`/`:` separator) was seen at all.
    /// Distinguishes `CSI m` (no params, `flush` still emits a synthetic `0`)
    /// from `CSI 0 m` (one explicit `0`). The decoder uses this to reject bare
    /// `CSI u` as unknown.
    did_accumulate: bool,
}
impl<P: ParameterizedMut> Accumulating<P> {
    pub fn new(inner: P) -> Self {
        Self {
            inner,
            value: None,
            in_group: false,
            is_pending: false,
            did_accumulate: false,
        }
    }



    /// Accumulate the next byte.
    pub fn accumulate(&mut self, byte: u8) {
        match byte {
            b'0'..=b'9' => self.digit(byte),
            b';' => self.next(),
            b':' => self.sub(),
            _ => {}
        }
    }

    /// Accumulate the next byte, or call `f` if it's not a digit or separator.
    pub fn accumulate_or_else<F: FnOnce(u8)>(&mut self, byte: u8, f: F) {
        match byte {
            b'0'..=b'9' => self.digit(byte),
            b';' => self.next(),
            b':' => self.sub(),
            _ => f(byte),
        }
    }
    /// Feed one ASCII digit byte (`b'0'`..`b'9'`).
    #[inline]
    pub fn digit(&mut self, digit: u8) {
        self.value = Some(
            self.value
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(u16::from(digit - b'0')),
        );
        self.did_accumulate = true;
    }

    /// Start a new main parameter.
    pub fn next(&mut self) {
        // Set is_pending *before* flush so a leading `;` (CSI ;4m)
        // still pushes the omitted parameter. flush resets is_pending,
        // so set it again after to mark the freshly opened slot.
        self.is_pending = true;
        self.flush_value();
        self.in_group = false;
        self.is_pending = true;
        self.did_accumulate = true;
    }

    /// Start a new sub-parameter.
    pub fn sub(&mut self) {
        let value = Param::from(self.value.take());
        if self.in_group {
            // Already in a sub group — extend the current group.
            let _ = self.inner.try_extend(value);
        } else if self.is_pending {
            // A `;` opened a new main param; the first `:` sub starts it
            // as its own group.
            if self.inner.try_push(value).is_ok() {
                self.in_group = true;
            }
        } else {
            // No `;` was seen; extend the current (or create if empty) group.
            if self.inner.try_extend(value).is_ok() {
                self.in_group = true;
            }
        }
        self.is_pending = false;
        self.did_accumulate = true;
    }

    /// Called when the final character of the sequence is reached.
    ///
    /// Materializes any pending value and resets the in-flight state so the
    /// accumulator is ready for inspection (or reuse after [`clear`](Self::clear)).
    #[inline]
    pub fn flush(&mut self) {
        self.flush_value();
        // Reset transient state; `params` is left intact for reading.
        self.in_group = false;
        self.is_pending = false;
    }

    /// Reset the accumulator to its initial empty state.
    #[inline]
    pub fn clear(&mut self) {
        self.inner.clear();
        self.value = None;
        self.in_group = false;
        self.is_pending = false;
        self.did_accumulate = false;
    }

    /// Total accumulated parameters, counted flat.
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Total value capacity of the storage.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    /// Whether any parameter byte (digit or `;`/`:` separator) was seen.
    /// `false` means the sequence had no parameter string at all — use this
    /// to distinguish `CSI m` from `CSI 0 m`.
    #[inline]
    pub fn did_accumulate(&self) -> bool {
        self.did_accumulate
    }

    #[inline]
    pub fn into_inner(self) -> P {
        self.inner
    }

    #[inline]
    pub fn inner(&self) -> &P {
        &self.inner
    }


    /// Push the pending value (or an omitted [`Param::None`]) into the
    /// parameters using whatever group mode is active, then clear it.
    ///
    /// Conditional: if neither a digit (`value`) nor a separator
    /// (`is_pending`) has been seen, nothing is pushed — keeping `CSI m`
    /// (no params) distinguishable from `CSI 0 m` (one explicit `0`).
    #[inline]
    fn flush_value(&mut self) {
        if self.value.is_none() && !self.is_pending {
            return;
        }

        let value = Param::from(self.value.take());
        let _result = if self.in_group {
            self.inner.try_extend(value)
        } else {
            self.inner.try_push(value)
        };

        self.is_pending = false;
    }

    #[inline]
    pub fn as_params(&self) -> Params<'_> {
        self.inner.as_params()
    }
}
impl<P: ParameterizedMut> From<P> for Accumulating<P> {
    fn from(inner: P) -> Self {
        Self::new(inner)
    }
}


#[cfg(test)]
mod tests {
    use crate::{Parameterized, Parameters};
    use super::*;

    type ParametersAccumulator = Accumulating<Parameters>;

    fn accumulate(s: &str) -> ParametersAccumulator {
        let mut acc = ParametersAccumulator::default();
        for byte in s.bytes() {
            match byte {
                b'0'..=b'9' => acc.digit(byte),
                b';' => acc.next(),
                b':' => acc.sub(),
                _ => unreachable!(),
            }
        }
        acc.flush();
        acc
    }

    #[test]
    fn empty_input_accumulates_nothing() {
        let acc = accumulate("");
        assert!(acc.is_empty());
        assert!(!acc.did_accumulate());
    }

    #[test]
    fn omission_is_preserved() {
        let acc = accumulate(";5");
        assert!(acc.did_accumulate());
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
