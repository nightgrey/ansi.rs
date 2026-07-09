use compact_bytes::CompactBytes;
use crate::{Intermediates, Parameters};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Esc {
    pub intermediates: Intermediates,
    pub final_byte: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csi {
    pub intermediates: Intermediates,
    pub params: Parameters,
    pub final_char: char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dcs {
    pub intermediates: Intermediates,
    pub params: Parameters,
    pub data: CompactBytes,
    pub final_char: char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osc {
    pub intermediates: Intermediates,
    pub params: Parameters,
    pub data: CompactBytes,
    pub final_char: char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sequence {
    Esc(Esc),
    Csi(Csi),
    Dcs(Dcs),
    Osc(Osc),
}
