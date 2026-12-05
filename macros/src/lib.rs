//! The procedural macros of `globalid-laravel`. Use them through the `globalid` crate, which
//! re-exports and documents them.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Fields, ItemEnum, parse_macro_input};

/// Makes a `#[morph]` enum something Global IDs can point to, by implementing `globalid::Locate`
/// for it: each variant's model is located by its morph name.
#[proc_macro_attribute]
pub fn locatable(args: TokenStream, item: TokenStream) -> TokenStream {
    if !args.is_empty() {
        let span = proc_macro2::TokenStream::from(args)
            .into_iter()
            .next()
            .map_or_else(proc_macro2::Span::call_site, |token| token.span());

        return syn::Error::new(span, "`#[globalid::locatable]` takes no arguments")
            .to_compile_error()
            .into();
    }

    let item = parse_macro_input!(item as ItemEnum);

    match expand(&item) {
        Ok(expanded) => expanded.into(),
        Err(error) => {
            let error = error.to_compile_error();
            quote!(#item #error).into()
        }
    }
}

fn expand(item: &ItemEnum) -> syn::Result<proc_macro2::TokenStream> {
    if !item.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "`#[globalid::locatable]` doesn't support generic enums",
        ));
    }

    if item.variants.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "`#[globalid::locatable]` needs at least one variant",
        ));
    }

    let mut variants = Vec::new();
    let mut models = Vec::new();

    for variant in &item.variants {
        match &variant.fields {
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                variants.push(&variant.ident);
                models.push(&fields.unnamed[0].ty);
            }
            _ => {
                return Err(syn::Error::new_spanned(
                    variant,
                    "each variant of a `#[globalid::locatable]` enum holds one model, as in `Post(Post)`",
                ));
            }
        }
    }

    let name = &item.ident;
    let private = quote!(::globalid::__private);

    Ok(quote! {
        #item

        impl ::globalid::Locate for #name {
            fn accepts(model_name: &str) -> bool {
                #( <#models as ::globalid::Locate>::accepts(model_name) )||*
            }

            async fn locate(gid: &::globalid::GlobalId) -> #private::Result<::std::option::Option<Self>> {
                #(
                    if <#models as ::globalid::Locate>::accepts(gid.model_name()) {
                        return ::std::result::Result::Ok(
                            <#models as ::globalid::Locate>::locate(gid).await?.map(Self::#variants),
                        );
                    }
                )*

                ::std::result::Result::Ok(::std::option::Option::None)
            }

            async fn locate_many(
                gids: &[&::globalid::GlobalId],
            ) -> #private::Result<::std::vec::Vec<::std::option::Option<Self>>> {
                let mut located = #private::nothing_located(gids.len());

                #( #private::locate_variant::<#models, Self>(gids, &mut located, Self::#variants).await?; )*

                ::std::result::Result::Ok(located)
            }
        }
    })
}
