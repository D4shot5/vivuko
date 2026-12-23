use proc_macro2::TokenStream;
use quote::ToTokens;
use rstml::{
    node::{CustomNode, Node},
    recoverable::{ParseRecoverable, RecoverableContext},
};
use syn::{
    Expr, Pat, Token, braced,
    parse::{ParseStream, Parser, discouraged::Speculative},
    token::Brace,
};

#[derive(Clone, Debug)]
pub struct Block {
    pub body: Vec<Node<Flow>>,
}
#[derive(Clone, Debug)]
pub struct If {
    pub keyword: Token![if],
    pub condition: Expr,
    pub then: Block,
    pub otherwise: Option<Else>,
}
#[derive(Clone, Debug)]
pub enum Else {
    If(Box<If>),
    Block(Block),
}
#[derive(Clone, Debug)]
pub struct For {
    pub keyword: Token![for],
    pub pat: Pat,
    pub in_: Token![in],
    pub expr: Expr,
    pub block: Block,
}
#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pat,
    pub guard: Option<(Token![if], Expr)>,
    pub body: Block,
}
#[derive(Clone, Debug)]
pub struct Match {
    pub keyword: Token![match],
    pub expr: Expr,
    pub arms: Vec<Arm>,
}
#[derive(Clone, Debug)]
pub enum Flow {
    If(Token![@], If),
    For(Token![@], For),
    Match(Token![@], Match),
}

impl ToTokens for Flow {
    fn to_tokens(&self, t: &mut TokenStream) {
        match self {
            Self::If(a, i) => {
                a.to_tokens(t);
                i.keyword.to_tokens(t)
            }
            Self::For(a, f) => {
                a.to_tokens(t);
                f.keyword.to_tokens(t)
            }
            Self::Match(a, m) => {
                a.to_tokens(t);
                m.keyword.to_tokens(t)
            }
        }
    }
}
impl CustomNode for Flow {
    fn peek_element(i: ParseStream) -> bool {
        i.peek(Token![@]) && (i.peek2(Token![if]) || i.peek2(Token![for]) || i.peek2(Token![match]))
    }
}

fn head(p: &mut RecoverableContext, i: ParseStream) -> syn::Result<Expr> {
    let fork = i.fork();
    match fork.call(Expr::parse_without_eager_brace) {
        Ok(e) => {
            i.advance_to(&fork);
            Ok(e)
        }
        Err(e) if !i.peek(Brace) => {
            p.push_diagnostic(e);
            let mut t = TokenStream::new();
            while !i.is_empty() && !i.peek(Brace) {
                t.extend([i.parse::<proc_macro2::TokenTree>()?]);
            }
            Ok(Expr::Verbatim(t))
        }
        Err(e) => Err(e),
    }
}
fn block(p: &mut RecoverableContext, i: ParseStream) -> syn::Result<Block> {
    let c;
    braced!(c in i);
    let mut body = vec![];
    while !c.is_empty() {
        let at = c.cursor();
        match p.parse_recoverable(&c) {
            Some(n) => body.push(n),
            None => {
                c.parse::<TokenStream>()?;
                break;
            }
        }
        if at == c.cursor() {
            c.parse::<TokenStream>()?;
            break;
        }
    }
    Ok(Block { body })
}
fn if_(p: &mut RecoverableContext, i: ParseStream) -> syn::Result<If> {
    let keyword = i.parse()?;
    let condition = head(p, i)?;
    let then = block(p, i)?;
    let otherwise = if i.peek(Token![else]) {
        i.parse::<Token![else]>()?;
        Some(if i.peek(Token![if]) {
            Else::If(Box::new(if_(p, i)?))
        } else {
            Else::Block(block(p, i)?)
        })
    } else {
        None
    };
    Ok(If {
        keyword,
        condition,
        then,
        otherwise,
    })
}
fn flow(p: &mut RecoverableContext, i: ParseStream) -> syn::Result<Flow> {
    let at = i.parse()?;
    if i.peek(Token![if]) {
        return Ok(Flow::If(at, if_(p, i)?));
    }
    if i.peek(Token![for]) {
        return Ok(Flow::For(
            at,
            For {
                keyword: i.parse()?,
                pat: Pat::parse_multi_with_leading_vert(i)?,
                in_: i.parse()?,
                expr: head(p, i)?,
                block: block(p, i)?,
            },
        ));
    }
    let keyword = i.parse()?;
    let expr = head(p, i)?;
    let c;
    braced!(c in i);
    let arms = (|c: ParseStream| {
        let mut arms = vec![];
        while !c.is_empty() {
            let pat = Pat::parse_multi_with_leading_vert(c)?;
            let guard = if c.peek(Token![if]) {
                Some((c.parse()?, c.parse()?))
            } else {
                None
            };
            c.parse::<Token![=>]>()?;
            arms.push(Arm {
                pat,
                guard,
                body: block(p, c)?,
            });
            if c.peek(Token![,]) {
                c.parse::<Token![,]>()?;
            }
        }
        Ok(arms)
    })
    .parse2(c.parse::<TokenStream>()?)?;
    Ok(Flow::Match(
        at,
        Match {
            keyword,
            expr,
            arms,
        },
    ))
}
impl ParseRecoverable for Flow {
    fn parse_recoverable(p: &mut RecoverableContext, i: ParseStream) -> Option<Self> {
        match flow(p, i) {
            Ok(f) => Some(f),
            Err(e) => {
                p.push_diagnostic(e);
                let _ = i.parse::<TokenStream>();
                None
            }
        }
    }
}
