use crate::Params;

pub trait Handler {
    fn print(&mut self, _bytes: &[u8]) {}

    fn control(&mut self, _byte: u8) {}

    fn esc(&mut self, _intermediates: &[u8], _final_byte: u8) {}

    fn csi(
        &mut self,
        _prefix: Option<char>,
        _params: Params,
        _intermediates: &[u8],
        _final_char: char,
    ) {
    }

    fn dcs(
        &mut self,
        _prefix: Option<char>,
        _params: Params,
        _intermediates: &[u8],
        _final_char: char,
    ) {
    }

    fn dcs_data(&mut self, _bytes: &[u8]) {}

    fn dcs_end(&mut self, _byte: u8) {}

    fn osc(&mut self) {}

    fn osc_data(&mut self, _bytes: &[u8]) {}

    fn osc_end(&mut self, _byte: u8) {}
}
