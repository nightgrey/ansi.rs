use crate::Param;
use crate::core::parameters::parameterized::ParameterizedMut;
use crate::parser::{InlineParser, State};
use std::convert::Infallible;
use thiserror::Error;
use utils::{NestedError, NestedVariableMut};

/// Error returned when parsing a parameter string.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ParseParametersError {
    #[error("invalid byte in parameter string")]
    Invalid,
    #[error("parameter value or capacity overflow")]
    Overflow,
}

impl From<NestedError> for ParseParametersError {
    fn from(value: NestedError) -> Self {
        match value {
            NestedError::Overflow => Self::Overflow,
        }
    }
}

impl From<Infallible> for ParseParametersError {
    fn from(value: Infallible) -> Self {
        match value {}
    }
}

/// Parses an ANSI parameter string (`16:5:10;2;9;3:4`) into any growable
/// parameter storage — the one parser behind both [`Parameters`] and
/// [`ParametersArray`](crate::ParametersArray).
///
/// An empty field is an *omitted* parameter and parses as [`Param::None`]
/// (`"1;;2"` is `Some(1), None, Some(2)`), so a parsed string round-trips
/// through `Display` byte-for-byte.
pub(crate) fn from_str<'a, P>(s: &'a str, params: &'a mut P) -> Result<(), ParseParametersError>
where
    P: ParameterizedMut,
    P::Inner: NestedVariableMut<Param, u8>,
    ParseParametersError: From<<P::InnerMut as NestedVariableMut<Param, u8>>::Error>,
{
    if s.is_empty() {
        return Ok(());
    }

    let mut current: Option<u16> = None;
    let mut in_group = false;

    // Closes out `current` (or an omitted `Param::None`).
    macro_rules! close_value {
        () => {{
            let value = Param::from(current.take());
            if in_group {
                params.try_extend(value)?;
            } else {
                params.try_push(value)?;
            }
        }};
    }

    InlineParser::new(s.as_bytes())
        .with(State::CsiParam)
        .try_for_each(|transition| {
            if transition.state != State::CsiParam {
                return Err(ParseParametersError::Invalid);
            }

            match transition.byte() {
                byte @ b'0'..=b'9' => {
                    let digit = u16::from(byte - b'0');
                    match current
                        .unwrap_or(0)
                        .checked_mul(10)
                        .and_then(|x| x.checked_add(digit))
                    {
                        Some(next) => current = Some(next),
                        None => return Err(ParseParametersError::Overflow),
                    }
                }
                b':' => {
                    close_value!();
                    in_group = true;
                }
                b';' => {
                    close_value!();
                    in_group = false;
                }
                _ => {}
            }
            Ok(())
        })?;

    // The input is non-empty, so there is always a trailing (possibly
    // omitted) value: `"1;"` ends with an omitted second parameter.
    close_value!();

    Ok(())
}
