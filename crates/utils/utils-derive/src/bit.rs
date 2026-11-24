use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, Ident, LitInt, Type, parse_macro_input};

// ===========================================================================
// Entry point — one attribute, two behaviours
// ===========================================================================

/// `#[bit(N)]` — bitfield struct (N = total bits) **or** bitfield‑friendly enum.
///
/// **On a struct** it generates:
///   * `pub const fn new() -> Self`
///   * `pub const fn get_<field>(&self) -> Ty`
///   * `pub const fn set_<field>(&mut self, value: Ty)`
///   * `pub const fn with_<field>(self, value: Ty) -> Self`
///   * `From<Backing>` / `From<Struct> for Backing`
///   * `Copy`, `Clone`, `PartialEq`, `Eq`, `Debug`
///
/// **On an enum** it generates the `From<Backing>` / `Into<Backing>`
/// conversions required to embed the enum inside a bitfield struct.
pub fn bit(args: TokenStream, input: TokenStream) -> TokenStream {
    let width = parse_macro_input!(args as LitInt)
        .base10_parse::<u32>()
        .expect("#[bit(N)]: N must be an integer literal");
    let ast = parse_macro_input!(input as DeriveInput);

    let expanded = match &ast.data {
        Data::Struct(_) => bit_struct(width, ast),
        Data::Enum(_) => bit_enum(width, ast),
        _ => panic!("#[bit] can only be applied to structs or enums"),
    };
    TokenStream::from(expanded)
}

// ===========================================================================
// Shared helpers
// ===========================================================================

fn bit_type(bits: u32) -> TokenStream2 {
    match bits {
        0..=8 => quote!(u8),
        9..=16 => quote!(u16),
        17..=32 => quote!(u32),
        33..=64 => quote!(u64),
        65..=128 => quote!(u128),
        _ => panic!("bit width must be ≤ 128"),
    }
}

/// True for the types that can be stored directly (`bool` needs a special
/// case in the getter, but is still "primitive" for our purposes here).
fn is_primitive(ty: &Type) -> bool {
    if let Type::Path(p) = ty {
        for prim in ["u8", "u16", "u32", "u64", "u128", "bool"] {
            if p.path.is_ident(prim) {
                return true;
            }
        }
    }
    false
}

fn is_bool(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.path.is_ident("bool"))
}

fn infer_width(ty: &Type) -> Option<u32> {
    if let Type::Path(p) = ty {
        let ident = p.path.get_ident()?.to_string();
        return Some(match ident.as_str() {
            "u8" => 8,
            "u16" => 16,
            "u32" => 32,
            "u64" => 64,
            "u128" => 128,
            "bool" => 1,
            _ => return None,
        });
    }
    None
}

/// Matches `#[bit::field(N)]`.
fn is_bit_field_attr(attr: &Attribute) -> bool {
    let path = attr.path();
    path.segments.len() == 2 && path.segments[0].ident == "bit" && path.segments[1].ident == "field"
}

fn parse_field_width(attr: &Attribute) -> u32 {
    attr.parse_args::<LitInt>()
        .expect("#[bit::field(N)] requires a literal integer")
        .base10_parse()
        .expect("#[bit::field(N)] width must fit in u32")
}

struct FieldInfo {
    ident: Ident,
    ty: Type,
    width: u32,
    offset: u32,
    is_enum: bool,
}

// ===========================================================================
// Struct expansion — bitfield with const accessors
// ===========================================================================

fn bit_struct(total_width: u32, ast: DeriveInput) -> TokenStream2 {
    let struct_ident = &ast.ident;
    let backing_ty = bit_type(total_width);

    let named = match &ast.data {
        Data::Struct(d) => match &d.fields {
            Fields::Named(n) => &n.named,
            _ => panic!("#[bit] structs must have named fields"),
        },
        _ => unreachable!(),
    };

    // ---- collect field metadata -----------------------------------------
    let mut infos = Vec::new();
    let mut offset = 0u32;
    for f in named {
        let ident = f.ident.clone().unwrap();
        let ty = f.ty.clone();

        let width = f
            .attrs
            .iter()
            .find(|a| is_bit_field_attr(a))
            .map(parse_field_width)
            .or_else(|| infer_width(&ty))
            .unwrap_or_else(|| {
                panic!("cannot infer bit width for `{ident}`; add #[bit::field(N)]")
            });

        // Anything that isn't a primitive needs From/Into conversion
        // — that covers enums and any newtype the user wants.
        let is_enum = !is_primitive(&ty);

        infos.push(FieldInfo {
            ident,
            ty,
            width,
            offset,
            is_enum,
        });
        offset += width;
    }
    assert_eq!(
        offset, total_width,
        "field widths ({}) must sum to the struct width ({})",
        offset, total_width
    );

    // ---- per-field codegen ----------------------------------------------
    let mut consts = Vec::new();
    let mut methods = Vec::new();
    let mut with_methods = Vec::new();
    let mut debug_calls = Vec::new();

    for fi in &infos {
        let FieldInfo {
            ident,
            ty,
            width,
            offset,
            is_enum,
        } = fi;
        let get_fn = format_ident!("{}", ident);
        let set_fn = format_ident!("set_{}", ident);
        let with_fn = format_ident!("with_{}", ident);
        let bits_const = format_ident!("{}_BITS", ident.to_string().to_uppercase());
        let offset_const = format_ident!("{}_OFFSET", ident.to_string().to_uppercase());

        // per-field loop, replace the mask + shape selection:
        let mask: u128 = u128::MAX >> (128 - *width);
        let mask_lit = proc_macro2::Literal::u128_suffixed(mask);
        let width_size = *width as usize;
        let offset_size = *offset as usize;
        let field_ty = bit_type(*width); // what the enum's from_bits/into_bits use

        let (get_body, set_body) = if *is_enum {
            (
                quote! {
                    <#ty>::from_bits(
                        ((self.0 >> #offset) & (#mask_lit as #backing_ty)) as #field_ty
                    )
                },
                quote! {
                    let raw: #backing_ty = <#ty>::into_bits(value) as #backing_ty;
                    self.0 = (self.0 & !((#mask_lit as #backing_ty) << #offset))
                        | ((raw & (#mask_lit as #backing_ty)) << #offset);
                },
            )
        } else if is_bool(ty) {
            (
                quote! { ((self.0 >> #offset) & 1) != 0 },
                quote! {
                    self.0 = (self.0 & !((1 as #backing_ty) << #offset))
                        | ((value as #backing_ty) << #offset);
                },
            )
        } else {
            (
                quote! {
                    ((self.0 >> #offset) & (#mask_lit as #backing_ty)) as #ty
                },
                quote! {
                    self.0 = (self.0 & !((#mask_lit as #backing_ty) << #offset))
                        | ((value as #backing_ty & (#mask_lit as #backing_ty)) << #offset);
                },
            )
        };

        consts.push(quote! {
            pub const #bits_const: usize = #width_size;
            pub const #offset_const:  usize = #offset_size;
        });
        methods.push(quote! {
            #[inline]
            pub const fn #get_fn(&self) -> #ty { #get_body }

            #[inline]
            pub const fn #set_fn(&mut self, value: #ty) { #set_body }
        });
        with_methods.push(quote! {
            #[inline]
            pub const fn #with_fn(mut self, value: #ty) -> Self {
                self.#set_fn(value);
                self
            }
        });
        debug_calls.push(quote! {
            .field(stringify!(#ident), &self.#get_fn())
        });
    }

    let new_params = infos.iter().map(|f| {
        let (i, t) = (&f.ident, &f.ty);
        quote!(#i: #t)
    });
    let new_sets = infos.iter().map(|f| {
        let i = &f.ident;
        let set = format_ident!("set_{}", i);
        quote!(__s.#set(#i);)
    });

    // ---- assemble --------------------------------------------------------
    quote! {
        #[derive(Copy, Clone, PartialEq, Eq)]
        pub struct #struct_ident(pub #backing_ty);

        impl #struct_ident {
            #[inline]
            pub const fn empty() -> Self { Self(0) }

            #[inline]
            pub const fn new(#(#new_params),*) -> Self {
                let mut __s = Self(0);
                #(#new_sets)*
                __s
            }

            #(#consts)*
            #(#methods)*
            #(#with_methods)*
        }

        impl ::core::convert::From<#backing_ty> for #struct_ident {
            #[inline] fn from(raw: #backing_ty) -> Self { Self(raw) }
        }
        impl ::core::convert::From<#struct_ident> for #backing_ty {
            #[inline] fn from(v: #struct_ident) -> Self { v.0 }
        }

        impl ::core::fmt::Debug for #struct_ident {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(stringify!(#struct_ident))
                    #(#debug_calls)*
                    .finish()
            }
        }
    }
}

// ===========================================================================
// Enum expansion — From/Into to the backing integer
// ===========================================================================
fn bit_enum(width: u32, ast: DeriveInput) -> TokenStream2 {
    let enum_ident = &ast.ident;
    let backing_ty = bit_type(width);

    let variants = match &ast.data {
        Data::Enum(d) => &d.variants,
        _ => unreachable!(),
    };

    let mut from_arms = Vec::new();
    let mut first_variant = None;
    for v in variants {
        let ident = &v.ident;
        if first_variant.is_none() {
            first_variant = Some(ident.clone());
        }
        let disc = v.discriminant.as_ref().map(|(_, e)| e).unwrap_or_else(|| {
            panic!(
                "every variant of `{}` needs an explicit discriminant",
                enum_ident
            )
        });
        from_arms.push(quote! { #disc => Self::#ident });
    }
    let first_variant = first_variant.expect("a bitfield enum must not be empty");

    quote! {
        #ast

        impl #enum_ident {
            pub const BITS: u32 = #width;

            #[inline]
            pub const fn from_bits(raw: #backing_ty) -> Self {
                match raw {
                    #(#from_arms,)*
                    // A handle from a newer build may carry a discriminant this
                    // build does not know yet; decode it as the first variant
                    // rather than crashing the render.
                    _ => Self::#first_variant,
                }
            }

            #[inline]
            pub const fn into_bits(self) -> #backing_ty { self as #backing_ty }
        }

        // impl ::core::convert::From<#backing_ty> for #enum_ident {
        //     #[inline] fn from(raw: #backing_ty) -> Self { Self::from_bits(raw) }
        // }
        // impl ::core::convert::From<#enum_ident> for #backing_ty {
        //     #[inline] fn from(v: #enum_ident) -> Self { v.into_bits() }
        // }
    }
}
