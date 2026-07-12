use crate::models::sequences::{AsSeq, SequenceLike, ToSequence, SequenceKind};
use crate::parser::{Action, InlineParser};
use crate::{Control, Escape, Inter, CharsExt, Intermediates, Parameters, Params, Prefix, Final};
use derive_more::FromStrError;
use std::io::Write;
use std::ops::ControlFlow;
use std::str::FromStr;
use maybe::Maybe;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsiSequence {
    pub prefix: Prefix,
    pub params: Parameters,
    pub intermediates: Intermediates,
    pub final_char: Final,
}

impl CsiSequence {
    pub fn with_prefix<I: TryInto<Prefix>>(mut self, prefix: I) -> Self {
        self.prefix = prefix.try_into().unwrap_or_default();
        self
    }

    pub fn with_intermediates<I: TryInto<Inter>>(mut self, intermediates: impl IntoIterator<Item = I>) -> Self {
        self.intermediates.extend(intermediates.into_iter().filter_map(|i| i.try_into().ok()));
        self
    }

    pub fn with_param<Group: IntoIterator<Item = u16>>(mut self, param: Group) -> Self {
        self.params.push(param);
        self
    }

    pub fn with_params<Group: IntoIterator<Item = u16>, I: IntoIterator<Item = Group>>(mut self, params: I) -> Self {
        for group in params {
            self.params.push(group);
        }
        self
    }

    pub fn with_final_char<I: TryInto<Final>>(mut self, final_char: I) -> Self {
        self.final_char = final_char.try_into().unwrap_or_default();
        self
    }
}
impl SequenceLike for CsiSequence {
    fn new() -> Self {
        Self {
            prefix: Prefix::None,
            intermediates: Intermediates::empty(),
            params: Parameters::empty(),
            final_char: Final::None,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Csi
    }
    fn intermediates(&self) -> &[Inter] {
        &self.intermediates
    }
    fn final_char(&self) -> Final {
        self.final_char
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params.as_ref())
    }
}
impl Escape for CsiSequence {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
impl FromStr for CsiSequence {
    type Err = FromStrError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bytes = s.as_bytes();

        let mut current: Option<u16> = None;
        let mut in_group = false;
        let mut parser = InlineParser::new(bytes);

        match parser.try_fold(CsiSequence::new(), |mut csi, transition| {
            dbg!(&transition);
            match transition.action {
                Action::Param => {
                    match transition.byte() {
                        b'0'..=b'9' => {
                            let digit = u16::from(transition.byte() - b'0');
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
                            csi.prefix = Prefix::new(transition.byte());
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
                        .try_push(unsafe { Inter::from_u8_unchecked(transition.byte()) }).is_some()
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

                    csi.final_char = Final::new(transition.byte());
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
    pub prefix: &'a Prefix,
    pub intermediates: &'a [Inter],
    pub params: Params<'a>,
    pub final_char: &'a Final,
}

impl SequenceLike for Csi<'_> {
    fn new() -> Self {
        Self {
            prefix: &Prefix::None,
            intermediates: &[],
            params: Params::empty(),
            final_char: &Final::None,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Csi
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates
    }
    fn final_char(&self) -> Final {
        *self.final_char
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params)
    }
}

impl Escape for Csi<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        w.write_all(&[Control::ESC, Control::CSI])?;

        if self.prefix.is_some() {
            w.write_all(self.prefix.as_str().as_bytes())?;
        }

        w.write_escape(self.params)?;

        w.write_all(self.intermediates.as_bytes())?;

        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }
        Ok(())
    }
}

impl<'a> AsSeq<'a, Csi<'a>> for CsiSequence {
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
    type Owned = CsiSequence;

    fn to_sequence(&'a self) -> Self::Owned {
        CsiSequence {
            prefix: *self.prefix,
            final_char: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
            params: self.params.to_owned(),
        }
    }
}