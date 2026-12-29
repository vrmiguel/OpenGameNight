//! `#[derive(Name)]`: see `Name` in `opentabletop-sdk`.

use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt;
use syn::{Data, DeriveInput, Error, Fields, LitStr, Result, Variant};

/// Makes an enum's variants the names of something in the manifest: `RedDisc` is
/// `"red-disc"` there, unless `#[name("...")]` above it says otherwise.
#[proc_macro_derive(Name, attributes(name))]
pub fn name(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(&input.ident, "names are an enum"));
    };
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "an enum of names has no parameters",
        ));
    }
    let mut taken = HashSet::new();
    let mut ids = Vec::new();
    for variant in &data.variants {
        let id = id_of(variant)?;
        if !taken.insert(id.clone()) {
            let message = format!("there's already a name {id:?} here");
            return Err(Error::new_spanned(variant, message));
        }
        ids.push(id);
    }

    let name = &input.ident;
    let variants: Vec<_> = data.variants.iter().map(|v| &v.ident).collect();
    Ok(quote! {
        impl ::opentabletop_sdk::Name for #name {
            const ALL: &'static [Self] = &[#(Self::#variants),*];

            fn id(self) -> &'static str {
                match self { #(Self::#variants => #ids),* }
            }

            fn from_id(id: &str) -> ::core::option::Option<Self> {
                match id {
                    #(#ids => ::core::option::Option::Some(Self::#variants),)*
                    _ => ::core::option::Option::None,
                }
            }
        }

        impl ::opentabletop_sdk::serde::Serialize for #name {
            fn serialize<S: ::opentabletop_sdk::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(::opentabletop_sdk::Name::id(*self))
            }
        }

        impl<'de> ::opentabletop_sdk::serde::Deserialize<'de> for #name {
            fn deserialize<D: ::opentabletop_sdk::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::core::result::Result<Self, D::Error> {
                ::opentabletop_sdk::read_name(deserializer)
            }
        }
    })
}

fn id_of(variant: &Variant) -> Result<String> {
    if !matches!(variant.fields, Fields::Unit) {
        return Err(Error::new_spanned(variant, "a name has no fields"));
    }
    let mut given = variant.attrs.iter().filter(|a| a.path().is_ident("name"));
    let Some(attribute) = given.next() else {
        return Ok(kebab_case(&variant.ident.unraw().to_string()));
    };
    if let Some(second) = given.next() {
        return Err(Error::new_spanned(second, "it already has a name"));
    }
    let id: LitStr = attribute.parse_args()?;
    match id.value() {
        id if id.is_empty() => Err(Error::new_spanned(attribute, "a name can't be empty")),
        id => Ok(id),
    }
}

/// Every capital starts a word, as in serde's `kebab-case`.
fn kebab_case(variant: &str) -> String {
    let mut out = String::new();
    for c in variant.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push('-');
        }
        out.extend(c.to_lowercase());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(input: &str) -> String {
        expand(&syn::parse_str(input).unwrap())
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn names_are_kebab_case() {
        for (variant, id) in [
            ("Red", "red"),
            ("RedDisc", "red-disc"),
            ("D6", "d6"),
            ("Row2Left", "row2-left"),
        ] {
            assert_eq!(kebab_case(variant), id);
        }
    }

    #[test]
    fn what_cant_be_a_name_is_refused() {
        for (input, why) in [
            ("struct Seat;", "names are an enum"),
            ("enum Seat<T> { Red }", "an enum of names has no parameters"),
            ("enum Seat { Red(u8) }", "a name has no fields"),
            (
                r#"enum Seat { Red, #[name("red")] Crimson }"#,
                r#"there's already a name "red" here"#,
            ),
            (
                r#"enum Seat { #[name("a")] #[name("b")] Red }"#,
                "it already has a name",
            ),
            (r#"enum Seat { #[name("")] Red }"#, "a name can't be empty"),
            ("enum Seat { #[name(6)] Red }", "expected string literal"),
        ] {
            assert_eq!(refusal(input), why, "{input}");
        }
    }
}
