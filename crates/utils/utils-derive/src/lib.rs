extern crate proc_macro;

mod r#enum;
mod vt100;
mod bit;

use proc_macro::TokenStream;

#[proc_macro]
pub fn transition(item: TokenStream) -> TokenStream {
    vt100::transition_fn(item)
}

#[proc_macro]
pub fn state_machine(input: TokenStream) -> TokenStream {
    vt100::state_machine_fn(input)
}


#[proc_macro_attribute]
pub fn bit(args: TokenStream, input: TokenStream) -> TokenStream {
    bit::bit(args, input)
}
