use proc_macro2::{Span, TokenStream as Tokens};
use quote::quote_spanned;
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::token::Brace;
use syn::{Expr, Ident, LitStr, Token, braced};

use crate::glue;

pub(crate) struct Template(Vec<Node>);

enum Node {
    Element(Element),
    Text(LitStr),
    Value(Expr),
}

struct Element {
    name: Ident,
    attributes: Vec<Attribute>,
    children: Vec<Node>,
}

struct Attribute {
    name: Ident,
    value: AttributeValue,
}

enum AttributeValue {
    Text(LitStr),
    Value(Expr),
}

impl Parse for Template {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut nodes = Vec::new();
        while !input.is_empty() {
            nodes.push(input.parse()?);
        }
        Ok(Self(nodes))
    }
}

impl Parse for Node {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        if input.peek(LitStr) {
            Ok(Self::Text(input.parse()?))
        } else if input.peek(Brace) {
            Ok(Self::Value(value(input)?))
        } else if input.peek(Token![<]) {
            Ok(Self::Element(input.parse()?))
        } else {
            Err(input.error("expected an element, quoted text or a value in braces"))
        }
    }
}

impl Parse for Element {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        input.parse::<Token![<]>()?;
        let name = input.call(Ident::parse_any)?;
        let mut attributes = Vec::new();
        while input.peek(Ident::peek_any) {
            attributes.push(input.parse()?);
        }
        let mut children = Vec::new();
        if input.peek(Token![/]) {
            input.parse::<Token![/]>()?;
            input.parse::<Token![>]>()?;
            return Ok(Self {
                name,
                attributes,
                children,
            });
        }
        input.parse::<Token![>]>()?;
        while !(input.peek(Token![<]) && input.peek2(Token![/])) {
            if input.is_empty() {
                return Err(syn::Error::new(
                    name.span(),
                    format!("`<{name}>` is never closed"),
                ));
            }
            children.push(input.parse()?);
        }
        input.parse::<Token![<]>()?;
        input.parse::<Token![/]>()?;
        let closed = input.call(Ident::parse_any)?;
        if closed != name {
            return Err(syn::Error::new(
                closed.span(),
                format!("expected `</{name}>`"),
            ));
        }
        input.parse::<Token![>]>()?;
        Ok(Self {
            name,
            attributes,
            children,
        })
    }
}

impl Parse for Attribute {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name = input.call(Ident::parse_any)?;
        input.parse::<Token![=]>()?;
        let value = if input.peek(LitStr) {
            AttributeValue::Text(input.parse()?)
        } else if input.peek(Brace) {
            AttributeValue::Value(value(input)?)
        } else {
            return Err(input.error("expected quoted text or a value in braces"));
        };
        Ok(Self { name, value })
    }
}

fn value(input: ParseStream) -> syn::Result<Expr> {
    let content;
    braced!(content in input);
    content.parse()
}

pub(crate) fn expand(template: &Template) -> Tokens {
    let mut page = Page::default();
    for node in &template.0 {
        page.node(node);
    }
    page.finish()
}

#[derive(Default)]
struct Page {
    steps: Vec<Tokens>,
    markup: String,
}

impl Page {
    fn node(&mut self, node: &Node) {
        match node {
            Node::Element(element) => self.element(element),
            Node::Text(text) => escape(&text.value(), &mut self.markup),
            Node::Value(value) => self.value(value),
        }
    }

    fn element(&mut self, element: &Element) {
        let name = element.name.to_string();
        self.markup.push('<');
        self.markup.push_str(&name);
        for attribute in &element.attributes {
            self.markup.push(' ');
            self.markup.push_str(&attribute.name.to_string());
            self.markup.push_str("=\"");
            match &attribute.value {
                AttributeValue::Text(text) => escape(&text.value(), &mut self.markup),
                AttributeValue::Value(value) => self.value(value),
            }
            self.markup.push('"');
        }
        self.markup.push('>');
        for child in &element.children {
            self.node(child);
        }
        self.markup.push_str("</");
        self.markup.push_str(&name);
        self.markup.push('>');
    }

    fn value(&mut self, value: &Expr) {
        self.flush();
        self.steps.push(quote_spanned! {glue(value.span())=>
            ::rt::Render::render(&(#value), &mut html);
        });
    }

    fn flush(&mut self) {
        if !self.markup.is_empty() {
            let markup = LitStr::new(&self.markup, glue(Span::call_site()));
            self.steps.push(quote_spanned! {glue(Span::call_site())=>
                html.push_str(#markup);
            });
            self.markup.clear();
        }
    }

    fn finish(mut self) -> Tokens {
        self.flush();
        let steps = &self.steps;
        quote_spanned! {glue(Span::call_site())=>
            {
                let mut html = ::std::string::String::new();
                #(#steps)*
                ::rt::View::new(html)
            }
        }
    }
}

fn escape(text: &str, markup: &mut String) {
    for character in text.chars() {
        match character {
            '&' => markup.push_str("&amp;"),
            '<' => markup.push_str("&lt;"),
            '>' => markup.push_str("&gt;"),
            '"' => markup.push_str("&quot;"),
            other => markup.push(other),
        }
    }
}
