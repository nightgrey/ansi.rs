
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
    pub fn skip_escape_final_byte(
        ranges = [0x30..=0x7E],
    );
}

memspan::skip_class! {
    pub fn skip_csi_final_byte(
        ranges = [0x40..=0x7E],
    );
}