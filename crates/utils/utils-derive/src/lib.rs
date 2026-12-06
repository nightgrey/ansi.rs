extern crate proc_macro;

mod bit;
mod variants;
mod vt100;

use proc_macro::TokenStream;

#[proc_macro]
pub fn transition(item: TokenStream) -> TokenStream {
    vt100::transition::derive(item)
}

#[proc_macro]
pub fn state_machine(input: TokenStream) -> TokenStream {
    vt100::state_machine::derive(input)
}

#[proc_macro_attribute]
pub fn bit(args: TokenStream, input: TokenStream) -> TokenStream {
    bit::derive(args, input)
}

/// For each variants on an enum, `Variants` generates various methods.
///
/// ```
/// fn is_variant(&self) -> bool;
/// fn variant(&self) -> Option<Type>;
/// fn variant_or(&self, default: Type) -> &Type;
/// fn variant_and<U>(&self, optb: Option<U>) -> Option<U>;
/// fn variant_and_then<U, F: FnOnce(Type) -> Option<U>>(&self, f: F) -> Option<U>;
/// ```
/// > Note: `Type` is decided by variant. Unitless returns `&Self`, single-field is `&T` and
///   multi-field uses `(&T0, &T1, ...)` (in declaration order).
///
/// ### Sub-variants
///
/// A variant wrapping an enum can additionally be annotated with a list of
/// sub-variant names by prefixing a variant with `#[variants(Variant1, Variant2, ..)]`.
///
/// Requirements: single-field variant with an inner enum that also #[derives(Variants)][Variants].
///
/// ### Example
///
/// ```ignore
/// #[derive(Variants)]
/// enum Example {
///     #[variants(A, B)]
///     Category(Category),
/// }
///
/// #[derive(Variants)]
/// enum Category { A, BB }
/// ```
///
/// This yields the same kind of functions with the `{variant}_{sub_variant}` convention, like `is_category_a`.
#[proc_macro_derive(Variants, attributes(variants))]
pub fn variants(args: TokenStream) -> TokenStream {
    variants::derive_variants(args)
}
