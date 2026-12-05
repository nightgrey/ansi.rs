use crate::core::parameters::parameterized::ParameterizedMut;
use crate::parser::State;
use crate::{Accumulating, InlineParser, Param, Parameters};
use maybe::Maybe;
use std::convert::Infallible;
use thiserror::Error;
use utils::{NestedError, NestedInfallibleMut, NestedVariableMut};

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ParametersError {
    /// A byte that is neither a digit nor a `;`/`:` separator.
    #[error("invalid byte in parameter string")]
    Invalid,
    /// A parameter value exceeded `u16::MAX` or the storage ran out of
    /// capacity.
    #[error("parameter value or capacity overflow")]
    Overflow,
}

impl From<NestedError> for ParametersError {
    fn from(value: NestedError) -> Self {
        match value {
            NestedError::Overflow => Self::Overflow,
        }
    }
}

impl From<Infallible> for ParametersError {
    fn from(value: Infallible) -> Self {
        match value {}
    }
}

/// Parses an ANSI parameter string (`16:5:10;2;9;3:4`) into a Vec<Vec<u16>>. growable
/// parameter storage — the one parser behind both [`Parameters`](crate::Parameters) and
/// [`ParametersArray`](crate::ParametersArray).
///
/// An empty field is an *omitted* parameter and parses as [`Param::None`]
/// (`"1;;2"` is `Some(1), None, Some(2)`), so a parsed string round-trips
/// through `Display` byte-for-byte.
pub(crate) fn from_str_parser<'a, P>(s: &'a str, params: &'a mut P) -> Result<(), ParametersError>
where
    P: ParameterizedMut,
    P::Inner: NestedVariableMut<Param, u8>,
    ParametersError: From<<P::InnerMut as NestedVariableMut<Param, u8>>::Error>,
{
    if s.is_empty() {
        return Ok(());
    }

    let mut current: Option<u16> = None;
    let mut in_group = false;

    InlineParser::new(s.as_bytes())
        .with(State::CsiParam)
        .try_for_each(|transition| {
            if transition.next != State::CsiParam {
                return Err(ParametersError::Invalid);
            }

            match transition.byte {
                byte @ b'0'..=b'9' => {
                    let digit = u16::from(byte - b'0');
                    match current
                        .unwrap_or(0)
                        .checked_mul(10)
                        .and_then(|x| x.checked_add(digit))
                    {
                        Some(next) => current = Some(next),
                        None => return Err(ParametersError::Overflow),
                    }
                }
                b':' => {
                    let value = current.take();
                    if in_group {
                        params.try_extend(value)?;
                    } else {
                        params.try_push(value)?;
                    }
                    in_group = true;
                }
                b';' => {
                    let value = current.take();
                    if in_group {
                        params.try_extend(value)?;
                    } else {
                        params.try_push(value)?;
                    }
                    in_group = false;
                }
                _ => {}
            }
            Ok(())
        })?;

    // The input is non-empty, so there is always a trailing (possibly
    // omitted) value: `"1;"` ends with an omitted second parameter.
    let value = current.take();
    if in_group {
        params.try_extend(value)?;
    } else {
        params.try_push(value)?;
    }

    Ok(())
}

/// Parses an ANSI parameter string into a Vec<Vec<u16>>.
pub(crate) fn from_str_manual<'a, P>(s: &'a str, params: &'a mut P) -> Result<(), ParametersError>
where
    P: ParameterizedMut,
    P::Inner: NestedVariableMut<Param, u8>,
    ParametersError: From<<P::InnerMut as NestedVariableMut<Param, u8>>::Error>,
{
    if s.is_empty() {
        return Ok(());
    }

    let mut accumulator = Accumulating::new(params);

    for byte in s.bytes() {
        accumulator.feed(byte)?;
    }

    accumulator.flush();

    Ok(())
}

#[test]
fn qwe() {
    let a = "16:5:10;2;9;3:4;;8";

    let mut p: Parameters<16> = Parameters::new();

    from_str_manual(&a, &mut p).unwrap_or_default();

    dbg!(p);
}
