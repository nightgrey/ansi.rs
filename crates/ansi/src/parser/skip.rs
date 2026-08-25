
use memspan::skip_ascii;
pub enum Skip<'a> {
    Ground(&'a [u8]),
    DcsData(&'a [u8]),
    OscData(&'a [u8]),
}

impl Iterator for Skip<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Skip::Ground(data) => {
                let len = skip_ground(data);
                if len > 0 {
                    *data = &data[len..];
                    Some(len)
                } else {
                    None
                }
            }
            Skip::DcsData(data) => {
                let len = skip_dcs_data(data);
                if len > 0 {
                    *data = &data[len..];
                    Some(len)
                } else {
                    None
                }
            }
            Skip::OscData(data) => {
                let len = skip_osc_data(data);
                if len > 0 {
                    *data = &data[len..];
                    Some(len)
                } else {
                    None
                }
            }
        }
    }
}
memspan::skip_class! {
    pub fn skip_ground(
        ranges = [0x21..=0xFF],
    );
}

memspan::skip_class! {
    pub fn skip_osc_data(
        ranges = [0x20..=0xFF],
    );
}

memspan::skip_class! {
    pub fn skip_dcs_data(
        ranges = [0x20..=0x7E, 0x80u8..=0xFFu8],
    );
}
memspan::skip_class! {
    pub fn skip_params(
        ranges = [0x30..=0x3F],
    );
}

memspan::skip_class! {
    pub fn skip_intermediates(
        ranges = [0x20..=0x2F],
    );
}

memspan::skip_class! {
    pub fn skip_escape_final(
        ranges = [0x30..=0x7E],
    );
}

memspan::skip_class! {
    pub fn skip_csi_final(
        ranges = [0x40..=0x7E],
    );
}
