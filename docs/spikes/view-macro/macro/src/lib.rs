use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote, quote_spanned};
use rstml::{
    Parser, ParserConfig,
    node::{
        KVAttributeValue, KeyedAttributeValue, Node, NodeAttribute, NodeBlock, NodeElement,
        NodeName,
    },
};
mod flow;
use flow::{Block, Else, Flow, If};
use syn::spanned::Spanned;
type N = Node<Flow>;
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

#[proc_macro]
pub fn view(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let config = ParserConfig::new()
        .recover_block(true)
        .always_self_closed_elements(VOID.into_iter().collect())
        .raw_text_elements(["script", "style"].into_iter().collect())
        .custom_node::<Flow>();
    let parser = Parser::new(config);
    let mut parsed = None;
    let leftover = syn::parse::Parser::parse2(
        |i: syn::parse::ParseStream| {
            parsed = Some(parser.parse_syn_stream(i));
            Ok(())
        },
        TokenStream::from(input),
    )
    .err();
    let (nodes, diags) = parsed.map(|p| p.split_vec()).unwrap_or_default();
    let first = |e: syn::Error| e.into_iter().next().map(|e| (e.span(), e.to_string()));
    let (tag, mut other): (Vec<_>, Vec<_>) = diags
        .into_iter()
        .map(syn::Error::from)
        .filter_map(first)
        .partition(|(_, m)| {
            [
                "wrong close tag found",
                "open tag has no corresponding close tag",
                "close tag was parsed while waiting for open tag",
            ]
            .contains(&m.as_str())
        });
    let mut g = Gen::default();
    if other.is_empty() {
        g.tags(&nodes, &mut vec![]);
        if g.errors.is_empty() {
            other.extend(tag);
        }
        if g.errors.is_empty() && other.is_empty() {
            other.extend(leftover.and_then(first));
        }
    }
    let errors = other
        .iter()
        .map(|(s, m)| quote_spanned!(*s=> ::core::compile_error!(#m)));
    g.nodes(&nodes);
    let body = g.finish();
    let extra = g.errors.iter();
    quote!({ let mut __o = ::std::string::String::new(); #body #(#errors;)* #(#extra)* ::app::rt::View(__o) }).into()
}

#[derive(Default)]
struct Gen {
    out: TokenStream,
    text: String,
    errors: Vec<TokenStream>,
}
impl Gen {
    fn partial(&mut self, t: &TokenStream) {
        if in_editor() {
            self.code(quote!(::app::rt::Render::render(&(#t), &mut __o);))
        }
    }
    fn flush(&mut self) {
        if !self.text.is_empty() {
            let t = std::mem::take(&mut self.text);
            self.out.extend(quote!(__o.push_str(#t);));
        }
    }
    fn finish(&mut self) -> TokenStream {
        self.flush();
        std::mem::take(&mut self.out)
    }
    fn code(&mut self, t: TokenStream) {
        self.flush();
        self.out.extend(t);
    }
    fn err(&mut self, s: Span, m: &str) {
        self.errors
            .push(quote_spanned!(s=> ::core::compile_error!(#m);));
    }
    fn sub(&mut self, nodes: &[N]) -> TokenStream {
        let mut g = Gen::default();
        g.nodes(nodes);
        let t = g.finish();
        self.errors.append(&mut g.errors);
        t
    }
    fn nodes(&mut self, nodes: &[N]) {
        for n in nodes {
            self.node(n)
        }
    }
    fn esc(&mut self, s: &str) {
        for c in s.chars() {
            match c {
                '&' => self.text.push_str("&amp;"),
                '<' => self.text.push_str("&lt;"),
                '>' => self.text.push_str("&gt;"),
                '"' => self.text.push_str("&quot;"),
                c => self.text.push(c),
            }
        }
    }
    fn expr(&mut self, e: &impl ToTokens) {
        let s = e.span();
        self.code(quote_spanned!(s=> ::app::rt::Render::render(&(#e), &mut __o);));
    }
    fn node(&mut self, n: &N) {
        match n {
            Node::Text(t) => {
                let v = t.value_string();
                self.esc(&v)
            }
            Node::RawText(t) => {
                if !t.is_empty() {
                    let first = t
                        .to_token_stream()
                        .into_iter()
                        .next()
                        .map_or_else(Span::call_site, |t| t.span());
                    let what = t.to_token_stream_string();
                    let what = what.chars().take(40).collect::<String>();
                    self.err(
                        first,
                        &format!("text in a template needs quotes: `{}`", what.trim()),
                    )
                }
            }
            Node::Block(NodeBlock::ValidBlock(b)) => {
                if let [syn::Stmt::Expr(e, None)] = &b.stmts[..] {
                    self.expr(e)
                } else {
                    self.expr(b)
                }
            }
            Node::Block(NodeBlock::Invalid(b)) => self.partial(&b.body),
            Node::Comment(_) => {}
            Node::Doctype(_) => self.text.push_str("<!doctype html>"),
            Node::Fragment(f) => self.nodes(&f.children),
            Node::Element(e) => self.element(e),
            Node::Custom(c) => self.control(c),
        }
    }
    fn tags(&mut self, nodes: &[N], open: &mut Vec<String>) -> Option<String> {
        let mut stolen = None;
        for n in nodes {
            let got = match n {
                Node::Element(e) => {
                    let name = e.name().to_string();
                    open.push(name.clone());
                    let inner = self.tags(&e.children, open);
                    open.pop();
                    let s = name_span(e.name());
                    match &e.close_tag {
                        Some(c) if c.name.to_string() == name => None,
                        Some(c) => {
                            let close = c.name.to_string();
                            if open.contains(&close) {
                                self.err(s, &format!("`<{name}>` is never closed"));
                                (open.last() != Some(&close))
                                    .then_some(close.clone())
                                    .or(Some(close))
                            } else {
                                self.err(
                                    name_span(&c.name),
                                    &format!("`</{close}>` doesn't match the open `<{name}>`"),
                                );
                                None
                            }
                        }
                        None if inner.as_deref() == Some(&name) => None,
                        None if e.open_tag.is_self_closed() || VOID.contains(&name.as_str()) => {
                            None
                        }
                        None => {
                            if inner.is_none() {
                                self.err(s, &format!("`<{name}>` is never closed"));
                            }
                            inner
                        }
                    }
                }
                Node::Fragment(f) => self.tags(&f.children, open),
                Node::Custom(c) => {
                    for b in blocks(c) {
                        self.tags(&b.body, &mut vec![]);
                    }
                    None
                }
                _ => None,
            };
            stolen = got.or(stolen);
        }
        stolen
    }
    fn block(&mut self, b: &Block) -> TokenStream {
        self.sub(&b.body)
    }
    fn if_(&mut self, i: &If) -> TokenStream {
        let (kw, c, t) = (&i.keyword, shown(&i.condition), self.block(&i.then));
        match &i.otherwise {
            None => quote!(#kw #c { #t }),
            Some(Else::Block(b)) => {
                let b = self.block(b);
                quote!(#kw #c { #t } else { #b })
            }
            Some(Else::If(n)) => {
                let n = self.if_(n);
                quote!(#kw #c { #t } else #n)
            }
        }
    }
    fn control(&mut self, e: &Flow) {
        let q = match e {
            Flow::If(_, i) => self.if_(i),
            Flow::For(_, f) => {
                let (kw, p, i, x, b) = (
                    &f.keyword,
                    &f.pat,
                    &f.in_,
                    shown(&f.expr),
                    self.block(&f.block),
                );
                quote!(#kw #p #i #x { #b })
            }
            Flow::Match(_, m) => {
                let arms: Vec<_> = m
                    .arms
                    .iter()
                    .map(|a| {
                        let (p, b) = (&a.pat, self.block(&a.body));
                        let g = a.guard.iter().map(|(k, e)| quote!(#k #e));
                        quote!(#p #(#g)* => { #b })
                    })
                    .collect();
                let (kw, x) = (&m.keyword, shown(&m.expr));
                quote!(#kw #x { #(#arms)* })
            }
        };
        self.code(q);
    }
    fn element(&mut self, e: &NodeElement<Flow>) {
        let name = e.name();
        let s = name.to_string();
        if let NodeName::Path(p) = name
            && s.chars().next().is_some_and(char::is_uppercase)
        {
            return self.component(p, e);
        }
        self.text.push('<');
        self.text.push_str(&s);
        for a in e.attributes() {
            self.attr(a)
        }
        self.text.push('>');
        if VOID.contains(&s.as_str()) {
            return;
        }
        self.nodes(&e.children);
        self.text.push_str("</");
        self.text.push_str(&s);
        self.text.push('>');
    }
    fn attr(&mut self, a: &NodeAttribute) {
        match a {
            NodeAttribute::Block(NodeBlock::ValidBlock(b)) => {
                if let [syn::Stmt::Expr(syn::Expr::Range(r), None)] = &b.stmts[..]
                    && let Some(end) = &r.end
                {
                    self.code(
                        quote_spanned!(end.span()=> ::app::rt::Spread::spread(&(#end), &mut __o);),
                    )
                } else {
                    self.err(b.span(), "only `{..attrs}` is allowed here")
                }
            }
            NodeAttribute::Block(b) => self.err(b.span(), "invalid attribute block"),
            NodeAttribute::Attribute(k) => {
                let key = k.key.to_string();
                match &k.possible_value {
                    KeyedAttributeValue::None => {
                        self.text.push(' ');
                        self.text.push_str(&key)
                    }
                    KeyedAttributeValue::Value(v) => match &v.value {
                        KVAttributeValue::Expr(x) => {
                            let is_bool = matches!(x, syn::Expr::Lit(l) if matches!(l.lit, syn::Lit::Bool(_)));
                            if let Some(l) = v.value_literal_string().filter(|_| !is_bool) {
                                self.text.push_str(&format!(" {key}=\""));
                                self.esc(&l);
                                self.text.push('"')
                            } else {
                                let x = unblock(x);
                                self.code(quote_spanned!(x.span()=> ::app::rt::Attr::attr(&(#x), #key, &mut __o);))
                            }
                        }
                        KVAttributeValue::InvalidBraced(b) => {
                            if in_editor() {
                                let t = &b.body;
                                self.code(quote!(::app::rt::Attr::attr(&(#t), #key, &mut __o);))
                            }
                        }
                    },
                    KeyedAttributeValue::Binding(b) => {
                        self.err(b.paren.span.join(), "expected `=`")
                    }
                }
            }
        }
    }
    fn component(&mut self, p: &syn::ExprPath, e: &NodeElement<Flow>) {
        let mut fields = vec![];
        for a in e.attributes() {
            if let NodeAttribute::Attribute(k) = a
                && let NodeName::Path(kp) = &k.key
            {
                match &k.possible_value {
                    KeyedAttributeValue::Value(v) => match &v.value {
                        KVAttributeValue::Expr(x) => {
                            let x = unblock(x);
                            fields.push(
                                quote_spanned!(x.span()=> #kp: ::core::convert::Into::into(#x)),
                            )
                        }
                        KVAttributeValue::InvalidBraced(b) => {
                            if in_editor() {
                                let t = &b.body;
                                fields.push(quote!(#kp: ::core::convert::Into::into(#t)))
                            }
                        }
                    },
                    _ => fields.push(quote!(#kp: true)),
                }
            } else {
                self.err(a.span(), "a component takes named props")
            }
        }
        let mut kids = vec![];
        for c in &e.children {
            if let Node::Element(slot) = c
                && let NodeName::Punctuated(n) = slot.name()
            {
                let full = slot.name().to_string();
                if let Some((owner, _)) = full.split_once(':')
                    && p.path.is_ident(owner)
                    && let Some(rstml::node::NodeNameFragment::Ident(id)) = n.last()
                {
                    let b = self.sub(&slot.children);
                    fields.push(quote!(#id: { let mut __o = ::std::string::String::new(); #b ::app::rt::View(__o) }));
                    continue;
                }
            }
            kids.push(c.clone());
        }
        if !kids.is_empty() {
            let b = self.sub(&kids);
            fields.push(quote!(children: { let mut __o = ::std::string::String::new(); #b ::app::rt::View(__o) }));
        }
        self.code(quote!(::app::rt::Render::render(&::app::rt::Component::view(#p { #(#fields),* }), &mut __o);));
    }
}
fn unblock(x: &syn::Expr) -> &syn::Expr {
    if let syn::Expr::Block(b) = x
        && let [syn::Stmt::Expr(e, None)] = &b.block.stmts[..]
    {
        e
    } else {
        x
    }
}
fn blocks(e: &Flow) -> Vec<&Block> {
    match e {
        Flow::If(_, i) => {
            let mut v = vec![&i.then];
            let mut n = &i.otherwise;
            loop {
                match n {
                    None => break,
                    Some(Else::Block(b)) => {
                        v.push(b);
                        break;
                    }
                    Some(Else::If(i)) => {
                        v.push(&i.then);
                        n = &i.otherwise
                    }
                }
            }
            v
        }
        Flow::For(_, f) => vec![&f.block],
        Flow::Match(_, m) => m.arms.iter().map(|a| &a.body).collect(),
    }
}
fn name_span(n: &NodeName) -> Span {
    n.to_token_stream()
        .into_iter()
        .next()
        .map_or_else(Span::call_site, |t| t.span())
}
fn in_editor() -> bool {
    static E: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::current_exe().is_ok_and(|p| {
            p.file_stem()
                .is_some_and(|n| n.to_string_lossy().starts_with("rust-analyzer"))
        })
    });
    *E
}
fn shown(e: &syn::Expr) -> TokenStream {
    if matches!(e, syn::Expr::Verbatim(_)) && !in_editor() {
        quote!(::core::unreachable!())
    } else {
        e.to_token_stream()
    }
}
