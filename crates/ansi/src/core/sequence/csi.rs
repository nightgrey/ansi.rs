use crate::core::Parameterized;
use crate::parser::{Action, InlineParser};
use crate::{
    AnsiCharsExt, Control, Escape, Final, Inter, Intermediates, Param, Parameters, Params,
    ParseCharError, Prefix,
};
use crate::{AsSeq, SequenceKind, SequenceLike, ToSequence};
use derive_more::FromStrError;
use maybe::Maybe;
use std::io::Write;
use std::ops::ControlFlow;
use std::str::FromStr;
use utils::NestedInfallibleMut;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CsiSequence {
    pub prefix: Prefix,
    pub params: Parameters,
    pub intermediates: Intermediates,
    pub final_char: Final,
}

impl CsiSequence {
    pub fn new() -> Self {
        Self {
            prefix: Prefix::None,
            intermediates: Intermediates::empty(),
            params: Parameters::new(),
            final_char: Final::None,
        }
    }

    pub fn with_prefix<T>(mut self, prefix: T) -> Self
    where
        Prefix: TryFrom<T>,
    {
        self.prefix = prefix.try_into().unwrap_or_default();
        self
    }

    pub fn with_intermediates<T>(mut self, intermediates: impl IntoIterator<Item = T>) -> Self
    where
        Intermediates: Extend<T>,
    {
        self.intermediates.extend(intermediates);
        self
    }
    pub fn with_param<T: Into<Param>>(mut self, params: impl IntoIterator<Item = T>) -> Self {
        self.params.push_group(params);
        self
    }
    pub fn with_params<T: Into<Param>, Group: IntoIterator<Item = T>>(
        mut self,
        params: impl IntoIterator<Item = Group>,
    ) -> Self {
        for group in params {
            self.params.push_group(group);
        }
        self
    }

    pub fn with_final_char<T>(mut self, final_char: T) -> Self
    where
        Final: TryFrom<T>,
    {
        if let Ok(final_char) = Final::try_from(final_char) {
            self.final_char = final_char;
        }
        self
    }
}
impl SequenceLike for CsiSequence {
    fn new() -> Self {
        Self::new()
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
        Some(Params::from(&self.params))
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
        // Whether any parameter byte was seen — a bare `CSI m` has *no*
        // parameters, as opposed to `CSI ; m` (two omitted ones).
        let mut has_any = false;
        let mut parser = InlineParser::new(bytes);

        match parser.try_fold(CsiSequence::new(), |mut csi, transition| {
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
                                Some(next) => {
                                    current = Some(next);
                                    has_any = true;
                                }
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
                            let value = Param::from(current.take());
                            if in_group {
                                csi.params.extend(value);
                            } else {
                                csi.params.push(value);
                            }
                            in_group = true;
                            has_any = true;
                        }
                        b';' => {
                            let value = Param::from(current.take());
                            if in_group {
                                csi.params.extend(value);
                            } else {
                                csi.params.push(value);
                            }
                            in_group = false;
                            has_any = true;
                        }
                        _ => {}
                    }
                }
                Action::Collect => {
                    if let Err(e) = csi.intermediates.try_push(transition.byte()) {
                        return ControlFlow::Break(Err(e.into()));
                    }
                }
                Action::CsiDispatch => {
                    // Close the trailing (possibly omitted) value, but only
                    // if a parameter string appeared at all.
                    if current.is_some() || has_any {
                        let value = Param::from(current.take());
                        if in_group {
                            csi.params.extend(value);
                        } else {
                            csi.params.push(value);
                        }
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
            params: Params::new(),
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
            params: self.params.as_params(),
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
            params: self.params.to_parameters(),
        }
    }
}
