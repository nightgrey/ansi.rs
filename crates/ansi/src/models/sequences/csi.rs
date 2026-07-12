use crate::Char;
use crate::models::sequences::{AsSeq, SequenceKind, SequenceLike, ToSequence};
use crate::parser::{Action, InlineParser};
use crate::{Control, Escape, Intermediates, Parameters, Params};
use derive_more::FromStrError;
use std::io::Write;
use std::ops::ControlFlow;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlSequence {
    pub prefix: Char,
    pub params: Parameters,
    pub intermediates: Intermediates,
    pub final_char: Char,
}

impl SequenceLike for ControlSequence {
    fn empty() -> Self {
        Self {
            prefix: Char::Null,
            intermediates: Intermediates::empty(),
            params: Parameters::empty(),
            final_char: Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Csi
    }
    fn intermediates(&self) -> &[Char] {
        &self.intermediates
    }
    fn final_char(&self) -> Option<&Char> {
        Some(&self.final_char)
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params.as_ref())
    }
}
impl Escape for ControlSequence {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
impl FromStr for ControlSequence {
    type Err = FromStrError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bytes = s.as_bytes();

        let mut current: Option<u16> = None;
        let mut in_group = false;
        let mut parser = InlineParser::new(bytes);

        match parser.try_fold(ControlSequence::empty(), |mut csi, ctx| {
            dbg!(&ctx);
            match ctx.action {
                Action::Param => {
                    match ctx.byte {
                        b'0'..=b'9' => {
                            let digit = u16::from(ctx.byte - b'0');
                            match current
                                .unwrap_or(0)
                                .checked_mul(10)
                                .and_then(|x| x.checked_add(digit))
                            {
                                Some(next) => current = Some(next),
                                None => {
                                    return ControlFlow::Break(Err(FromStrError::new("overflow")));
                                }
                            }
                        }
                        // Private markers + prefixes
                        b' '..=b'/' | b'<'..=b'?' => {
                            csi.prefix = unsafe { Char::from_u8_unchecked(ctx.byte) };
                        }

                        b':' => {
                            let value = current.take().unwrap_or(0);

                            if in_group  {
                                csi.params.extend_one(value );
                            } else {
                                csi.params.push_one(value );
                            }

                            in_group = true;
                        }
                        b';' => {
                            match current.take() {
                                Some(value) => {
                                    if in_group  {
                                        csi.params.extend_one(value );
                                    } else {
                                        csi.params.push_one(value );
                                    }
                                }
                                // Trailing empty sub (`1:;`) defaults to 0 within the group.
                                None if in_group => csi.params.extend_one(0),
                                // Empty main (`;`, `1;;`) opens a fresh `[0]` group, so it
                                // is a *Main*, not a Sub.
                                None => csi.params.push_one(0u16),
                            }
                            in_group = false;
                        }
                        _ => {}
                    }
                }
                Action::Collect => {
                    if csi
                        .intermediates
                        .try_push(unsafe { Char::from_u8_unchecked(ctx.byte) }).is_some()
                    {
                        return ControlFlow::Break(Err(FromStrError::new(
                            "intermediates overflow",
                        )));
                    }
                }
                Action::CsiDispatch => {
                    let param = current.take().unwrap_or(0);

                    if in_group  {
                        csi.params.extend_one(param );
                    } else {
                        csi.params.push_one(param );
                    }

                    csi.final_char = unsafe { Char::from_u8_unchecked(ctx.byte) } ;
                    return ControlFlow::Break(Ok(csi));
                }
                Action::None => {}
                _ => {
                    return ControlFlow::Break(Err(FromStrError::new("invalid CSI")));
                }
            }

            ControlFlow::Continue(csi)
        }) {
            ControlFlow::Break(x) => x,
            ControlFlow::Continue(x) => Ok(x),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csi<'a> {
    pub prefix: &'a Char,
    pub intermediates: &'a [Char],
    pub params: Params<'a>,
    pub final_char: &'a Char,
}

impl SequenceLike for Csi<'_> {
    fn empty() -> Self {
        Self {
            prefix: &Char::Null,
            intermediates: &[],
            params: Params::empty(),
            final_char: &Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Csi
    }
    fn intermediates(&self) -> &[Char] {
        self.intermediates
    }
    fn final_char(&self) -> Option<&Char> {
        Some(self.final_char)
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params)
    }
}

impl Escape for Csi<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        w.write_all(&[Control::ESC, Control::CSI])?;
        w.write_all(self.prefix.as_str().as_bytes())?;
        w.write_escape(self.params)?;
        w.write_all(self.intermediates.as_bytes())?;
        w.write_all(self.final_char.as_str().as_bytes())?;

        Ok(())
    }
}

impl<'a> AsSeq<'a, Csi<'a>> for ControlSequence {
    fn as_seq(&'a self) -> Csi<'a> {
        Csi {
            prefix: &self.prefix,
            final_char: &self.final_char,
            intermediates: &self.intermediates,
            params: self.params.as_ref(),
        }
    }
}
impl<'a> ToSequence<'a> for Csi<'a> {
    type Owned = ControlSequence;

    fn to_sequence(&'a self) -> Self::Owned {
        ControlSequence {
            prefix: *self.prefix,
            final_char: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
            params: self.params.to_owned(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qwe() {
        dbg!(ControlSequence::from_str("\x1b[1;2;3m"));
    }
}
