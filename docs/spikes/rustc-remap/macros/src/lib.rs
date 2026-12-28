use proc_macro::TokenStream;
use proc_macro2::{Group, Span, TokenStream as Tokens, TokenTree};
use quote::{ToTokens, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{FnArg, Ident, ItemFn, LitStr, Pat, ReturnType, Type, parse_macro_input};

mod view;

#[proc_macro_attribute]
pub fn loader(_options: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    with_glue(&function, loader_glue(&function))
}

#[proc_macro_attribute]
pub fn page(_options: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    with_glue(&function, page_glue(&function))
}

#[proc_macro]
pub fn view(template: TokenStream) -> TokenStream {
    let template = parse_macro_input!(template as view::Template);
    view::expand(&template).into()
}

fn glue(written: Span) -> Span {
    if cfg!(feature = "call-site") {
        Span::call_site()
    } else {
        Span::mixed_site().located_at(written)
    }
}

fn repeated(written: impl ToTokens) -> Tokens {
    let tokens = written.into_token_stream();
    if cfg!(feature = "call-site") {
        return tokens;
    }
    tokens
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(group) => {
                let mut inner = Group::new(group.delimiter(), repeated(group.stream()));
                inner.set_span(glue(group.span()));
                TokenTree::Group(inner)
            }
            mut other => {
                other.set_span(glue(other.span()));
                other
            }
        })
        .collect()
}

fn with_glue(function: &ItemFn, added: syn::Result<Tokens>) -> TokenStream {
    let added = added.unwrap_or_else(|error| error.to_compile_error());
    quote!(#function #added).into()
}

struct Argument<'a> {
    name: &'a Ident,
    ty: &'a Type,
}

fn arguments(function: &ItemFn) -> syn::Result<Vec<Argument<'_>>> {
    function
        .sig
        .inputs
        .iter()
        .map(|input| match input {
            FnArg::Typed(typed) => match typed.pat.as_ref() {
                Pat::Ident(pattern) => Ok(Argument {
                    name: &pattern.ident,
                    ty: &typed.ty,
                }),
                other => Err(syn::Error::new(other.span(), "give this argument a name")),
            },
            FnArg::Receiver(receiver) => Err(syn::Error::new(
                receiver.span(),
                "a route function takes no `self`",
            )),
        })
        .collect()
}

fn loader_glue(function: &ItemFn) -> syn::Result<Tokens> {
    let name = repeated(&function.sig.ident);
    let arguments = arguments(function)?;
    let takes = arguments.iter().map(|argument| {
        let local = repeated(argument.name);
        let ty = repeated(argument.ty);
        let label = LitStr::new(&argument.name.to_string(), glue(argument.name.span()));
        quote_spanned! {glue(argument.ty.span())=>
            let #local = <#ty as ::rt::Arg>::take(cx, #label)?;
        }
    });
    let locals = arguments.iter().map(|argument| repeated(argument.name));
    let at = glue(function.sig.ident.span());
    let output = match &function.sig.output {
        ReturnType::Type(_, ty) => repeated(ty),
        ReturnType::Default => quote_spanned!(at=> ()),
    };
    Ok(quote_spanned! {at=>
        pub async fn route_loader(cx: &::rt::Cx) -> #output {
            #(#takes)*
            ::rt::send(#name(#(#locals),*)).await
        }
    })
}

fn page_glue(function: &ItemFn) -> syn::Result<Tokens> {
    let name = repeated(&function.sig.ident);
    let arguments = arguments(function)?;
    let params = arguments.iter().map(|argument| {
        let local = repeated(argument.name);
        let ty = repeated(argument.ty);
        quote_spanned!(glue(argument.name.span())=> #local: #ty)
    });
    let locals = arguments.iter().map(|argument| repeated(argument.name));
    Ok(quote_spanned! {glue(function.sig.ident.span())=>
        pub fn route_page(#(#params),*) -> ::rt::View {
            #name(#(#locals),*)
        }
    })
}
