use heck::{ToSnakeCase, ToUpperCamelCase};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::parse::ParseStream;
use syn::punctuated::Punctuated;
use syn::token::Comma;
use syn::{
    parenthesized, parse::Parse,
    parse_macro_input,
    Attribute, Data, DeriveInput, Fields, Ident, Token, Type,
};

pub fn derive_variants(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);
    TokenStream::from(impl_variants(&ast))
}

fn impl_variants(ast: &DeriveInput) -> TokenStream2 {
    let enum_ident = &ast.ident;

    let variants = match &ast.data {
        Data::Enum(d) => &d.variants,
        _ => panic!("#[derive(Variants)] can only be applied to enums"),
    };

    let lt = syn::Lifetime::new("'v", proc_macro2::Span::call_site());
    let methods = variants.iter().map(|variant| {
        let var_ident = &variant.ident;
        let variant_snake = variant.ident.to_string().to_snake_case();
        let is_fn = format_ident!("is_{}", variant_snake);
        let is_fn_and = format_ident!("is_{}_and", variant_snake);

        let variant_fn = format_ident!("{}", variant_snake);
        let or_fn = format_ident!("{}_or", variant_snake);
        let and_fn = format_ident!("{}_and", variant_snake);
        let and_then_fn = format_ident!("{}_and_then", variant_snake);

        let out_ty = build_out_ty(&variant.fields, None);
        let out_ty_lt = build_out_ty(&variant.fields, Some(&lt));
        let get_arm = build_get_arm(&variant.fields, var_ident);

        quote! {
            #[inline]
            pub const fn #variant_fn(&self) -> ::core::option::Option<#out_ty> {
                match self { #get_arm, _ => ::core::option::Option::None }
            }

            #[inline]
            pub const fn #or_fn<#lt>(&#lt self, default: #out_ty_lt) -> #out_ty_lt {
                self.#variant_fn().unwrap_or(default)
            }

            #[inline]
            pub fn #and_fn<U>(&self, optb: ::core::option::Option<U>)
                -> ::core::option::Option<U>
            {
                self.#variant_fn().and(optb)
            }

            #[inline]
            pub fn #and_then_fn<U, F>(&self, f: F)
                -> ::core::option::Option<U>
            where
                F: ::core::ops::FnOnce(#out_ty) -> ::core::option::Option<U>,
            {
                self.#variant_fn().and_then(f)
            }

            #[inline]
            pub const fn #is_fn(&self) -> bool { self.#variant_fn().is_some() }

            #[inline]
            pub fn #is_fn_and<F>(self, f: F) -> bool
                where
                    F: ::core::ops::FnOnce(#out_ty) -> bool
            {
                self.#variant_fn().is_some_and(f)
            }
        }
    });

    let sub_methods = variants.iter().filter_map(|variant| parse_sub_variants(&variant.attrs).map(|sub_variants| (variant, sub_variants)))
        .flat_map(|((variant, sub_variants))| {
            let lt = lt.clone();
            let var_ident = &variant.ident;
            sub_variants.into_iter().map(move |sub_variant| {
                let sub_inner_ty = match &variant.fields {
                    Fields::Unnamed(f) if f.unnamed.len() == 1 => (&f.unnamed[0].ty),
                    Fields::Named(f) if f.named.len() == 1 => {
                        (&f.named[0].ty)
                    }
                    _ => panic!(
                        "#[variants] on `{}` requires the variant to have exactly one field",
                        variant.ident
                    ),
                };
                let sub_ident = sub_variant.ident.clone();
                let sub_variant_snake = sub_variant.ident.to_string().to_snake_case();
                let base = format!("{}_{}", sub_variant_snake, &variant.ident.to_string().to_snake_case());
                let sub_is_fn = format_ident!("is_{}", base);
                let sub_is_fn_and = format_ident!("is_{}_and", base);
                let sub_variant_fn = format_ident!("{}", base);
                let sub_or_fn = format_ident!("{}_or", base);
                let sub_and_fn = format_ident!("{}_and", base);
                let sub_and_then_fn = format_ident!("{}_and_then", base);
                let sub_out_ty = (sub_variant.ty).as_ref().unwrap_or(sub_inner_ty);
                quote! {
                    #[inline]
                    pub const fn #sub_variant_fn(&self) -> ::core::option::Option<&#sub_out_ty> {
                        match self {
                            Self::#var_ident(#sub_inner_ty::#sub_ident(inner)) => ::core::option::Option::Some(inner),
                            _ => ::core::option::Option::None,
                        }
                    }

                    #[inline]
                    pub const fn #sub_or_fn<#lt>(
                        &#lt self,
                        default: &#lt #sub_out_ty,
                    ) -> &#lt #sub_out_ty {
                        self.#sub_variant_fn().unwrap_or(default)
                    }

                    #[inline]
                    pub fn #sub_and_fn<U>(
                        &self,
                        optb: ::core::option::Option<U>,
                    ) -> ::core::option::Option<U> {
                        self.#sub_variant_fn().and(optb)
                    }

                    #[inline]
                    pub fn #sub_and_then_fn<U, F>(
                        &self,
                        f: F,
                    ) -> ::core::option::Option<U>
                    where
                        F: ::core::ops::FnOnce(&#sub_out_ty) -> ::core::option::Option<U>,
                    {
                        self.#sub_variant_fn().and_then(f)
                    }

                    #[inline]
                    pub const fn #sub_is_fn(&self) -> bool {
                        self.#sub_variant_fn().is_some()
                    }

                    #[inline]
                    pub fn #sub_is_fn_and<F>(self, f: F) -> bool
                        where
                            F: ::core::ops::FnOnce(&#sub_out_ty) -> bool
                    {
                        self.#sub_variant_fn().is_some_and(f)
                    }
                }
            })
    });

    let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();

    quote! {
        impl #impl_generics #enum_ident #ty_generics #where_clause {
            #(#methods)*
            #(#sub_methods)*
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A single entry in `#[variants(..)]`: `A` or `A(AType)`.
struct SubVariant {
    ident: Ident,
    /// Explicit payload type, if the user wrote `A(AType)`.
    ty: Option<Type>,
}

impl Parse for SubVariant {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let ident: Ident = input.parse()?;
        let ty = if input.peek(syn::token::Paren) {
            let content;
            parenthesized!(content in input);
            let ty: Type = content.parse()?;
            if !content.is_empty() {
                return Err(content.error("unexpected tokens after payload type"));
            }
            Some(ty)
        } else {
            None
        };
        Ok(Self { ident, ty })
    }
}

/// Returns `Some(sub_variants)` if the variant carries `#[variants(..)]`.
/// Panics with a clear message if the attribute is present but has no args —
/// the macro cannot infer them on its own.
///
/// Accepted syntax:
///   `#[variants(A)]`      -> getter returns `&inner` (whole inner enum)
///   `#[variants(A(AType))]` -> getter returns `&AType`
fn parse_sub_variants(attrs: &[Attribute]) -> Option<Punctuated<SubVariant, Comma>> {
    for a in attrs {
        if a.path().is_ident("variants") {
            let args = a
                .parse_args_with(Punctuated::<SubVariant, Token![,]>::parse_terminated)
                .expect("#[variants] requires `#[variants(A, B(BType), ...)]`");
            if args.is_empty() {
                panic!(
                    "#[variants] requires at least one variant, \
                     e.g. `#[variants(A)]` or `#[variants(A(AType))]` - the outer \
                     macro cannot introspect the wrapped enum to infer them"
                );
            }
            return Some(args);
        }
    }
    None
}

fn build_out_ty(fields: &Fields, lt: Option<&syn::Lifetime>) -> TokenStream2 {
    let wrap = |ty: &Type| -> TokenStream2 {
        match lt {
            Some(l) => quote!(& #l #ty),
            None => quote!(& #ty),
        }
    };
    match fields {
        Fields::Unit => match lt {
            Some(l) => quote!(& #l Self),
            None => quote!(&Self),
        },
        Fields::Unnamed(f) if f.unnamed.len() == 1 => wrap(&f.unnamed[0].ty),
        Fields::Unnamed(f) => {
            let tys: Vec<_> = f.unnamed.iter().map(|x| wrap(&x.ty)).collect();
            quote!(( #(#tys),* ))
        }
        Fields::Named(f) if f.named.len() == 1 => wrap(&f.named[0].ty),
        Fields::Named(f) => {
            let tys: Vec<_> = f.named.iter().map(|x| wrap(&x.ty)).collect();
            quote!(( #(#tys),* ))
        }
    }
}

fn build_is_pattern(fields: &Fields, variant: &Ident) -> TokenStream2 {
    match fields {
        Fields::Unit => quote!(Self::#variant),
        Fields::Unnamed(_) => quote!(Self::#variant(..)),
        Fields::Named(_) => quote!(Self::#variant { .. }),
    }
}

fn build_get_arm(fields: &Fields, variant: &Ident) -> TokenStream2 {
    match fields {
        Fields::Unit => quote!(Self::#variant => Some(self)),
        Fields::Unnamed(f) if f.unnamed.len() == 1 => {
            quote!(Self::#variant(inner) => Some(inner))
        }
        Fields::Unnamed(f) => {
            let binds: Vec<_> = (0..f.unnamed.len())
                .map(|i| format_ident!("inner{}", i))
                .collect();
            quote!(Self::#variant(#(#binds),*) => Some((#(#binds),*)))
        }
        Fields::Named(f) if f.named.len() == 1 => {
            let name = f.named[0].ident.as_ref().unwrap();
            quote!(Self::#variant { #name: inner } => Some(inner))
        }
        Fields::Named(f) => {
            let pats = f.named.iter().enumerate().map(|(i, x)| {
                let n = x.ident.as_ref().unwrap();
                let b = format_ident!("inner{}", i);
                quote!(#n: #b)
            });
            let binds = (0..f.named.len()).map(|i| format_ident!("inner{}", i));
            quote!(Self::#variant { #(#pats),* } => Some((#(#binds),*)))
        }
    }
}

fn build_and_then_arm(fields: &Fields, variant: &Ident) -> TokenStream2 {
    match fields {
        Fields::Unit => quote!(Self::#variant => f(self)),
        Fields::Unnamed(f) if f.unnamed.len() == 1 => {
            quote!(Self::#variant(inner) => f(inner))
        }
        Fields::Unnamed(f) => {
            let binds = (0..f.unnamed.len())
                .map(|(i)| format_ident!("inner{}", i))
                .collect::<Vec<_>>();
            quote!(Self::#variant(#(#binds),*) => f((#(#binds),*)))
        }
        Fields::Named(f) if f.named.len() == 1 => {
            let name = f.named[0].ident.as_ref().unwrap();
            quote!(Self::#variant { #name: inner } => f(inner))
        }
        Fields::Named(f) => {
            let pats = f.named.iter().enumerate().map(|(i, x)| {
                let n = x.ident.as_ref().unwrap();
                let b = format_ident!("inner{}", n.to_string().to_upper_camel_case());
                quote!(#n: #b)
            });
            let binds = (0..f.named.len()).map(|i| format_ident!("inner{}", i));
            quote!(Self::#variant { #(#pats),* } => f((#(#binds),*)))
        }
    }
}
