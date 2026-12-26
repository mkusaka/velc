//! Macros. Their contents are only tokens, so they are read in the way that
//! fits: as items, statements or expressions, and token by token as a last
//! resort. A `macro_rules!` body is read once, with `$name` as an identifier.
use proc_macro2::{Delimiter, Group, Ident, Span, TokenStream, TokenTree};
use std::collections::HashMap;
use verus_syn::{Block, Expr, File, Stmt, Token, parse::Parser, punctuated::Punctuated};

pub const DOLLAR: &str = "__dollar_";

pub enum Body {
    Items(Box<File>),
    Statements(Vec<Stmt>),
    Expressions(Vec<Expr>),
}

pub fn read(stream: TokenStream) -> Option<Body> {
    if let Ok(file) = verus_syn::parse2::<File>(stream.clone()) {
        return Some(Body::Items(Box::new(file)));
    }
    if let Ok(list) = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(stream.clone()) {
        return Some(Body::Expressions(list.into_iter().collect()));
    }
    Block::parse_within
        .parse2(stream)
        .ok()
        .map(Body::Statements)
}

pub struct Arm {
    pub matcher: TokenStream,
    pub body: TokenStream,
}

fn punct(tree: Option<&TokenTree>, c: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(p)) if p.as_char() == c)
}

/// The arms of a `macro_rules!`.
pub fn arms(stream: TokenStream) -> Option<Vec<Arm>> {
    let trees: Vec<_> = stream.into_iter().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < trees.len() {
        let (TokenTree::Group(matcher), true, true, Some(TokenTree::Group(body))) = (
            &trees[i],
            punct(trees.get(i + 1), '='),
            punct(trees.get(i + 2), '>'),
            trees.get(i + 3),
        ) else {
            return None;
        };
        let mut kinds = HashMap::new();
        fragments(matcher.stream(), &mut kinds);
        out.push(Arm {
            matcher: matcher.stream(),
            body: substitute(body.stream(), &kinds),
        });
        i += 4;
        if punct(trees.get(i), ';') {
            i += 1;
        }
    }
    Some(out)
}

fn fragments(stream: TokenStream, out: &mut HashMap<String, String>) {
    let trees: Vec<_> = stream.into_iter().collect();
    for (i, tree) in trees.iter().enumerate() {
        match tree {
            TokenTree::Group(g) => fragments(g.stream(), out),
            TokenTree::Punct(p) if p.as_char() == '$' && punct(trees.get(i + 2), ':') => {
                if let (Some(TokenTree::Ident(name)), Some(TokenTree::Ident(kind))) =
                    (trees.get(i + 1), trees.get(i + 3))
                {
                    out.insert(name.to_string(), kind.to_string());
                }
            }
            _ => {}
        }
    }
}

fn stand_in(name: &str, kind: Option<&String>, span: Span) -> Vec<TokenTree> {
    match kind.map(String::as_str) {
        Some("block") => {
            let mut g = Group::new(Delimiter::Brace, TokenStream::new());
            g.set_span(span);
            vec![g.into()]
        }
        Some("vis" | "item") => vec![],
        _ if name == "crate" => vec![Ident::new("crate", span).into()],
        _ => vec![Ident::new(&format!("{DOLLAR}{name}"), span).into()],
    }
}

fn substitute(stream: TokenStream, kinds: &HashMap<String, String>) -> TokenStream {
    let trees: Vec<_> = stream.into_iter().collect();
    let mut out: Vec<TokenTree> = vec![];
    let mut i = 0;
    while i < trees.len() {
        match (&trees[i], trees.get(i + 1)) {
            (TokenTree::Punct(p), Some(TokenTree::Ident(name))) if p.as_char() == '$' => {
                let name = name.to_string();
                // `*$mutability $type`
                let pointer = punct(i.checked_sub(1).map(|k| &trees[k]), '*');
                if pointer
                    && (punct(trees.get(i + 2), '$')
                        || matches!(trees.get(i + 2), Some(TokenTree::Ident(_))))
                {
                    out.push(Ident::new("mut", p.span()).into());
                    i += 2;
                    continue;
                }
                out.extend(stand_in(&name, kinds.get(&name), p.span()));
                i += 2;
            }
            (TokenTree::Punct(p), Some(TokenTree::Group(g))) if p.as_char() == '$' => {
                out.extend(substitute(g.stream(), kinds));
                i += 2;
                // One separator may stand before the repetition sign.
                let repeats = |t: Option<&TokenTree>| ['*', '+', '?'].iter().any(|c| punct(t, *c));
                if repeats(trees.get(i)) {
                    i += 1;
                } else if repeats(trees.get(i + 1)) {
                    i += 2;
                }
            }
            (TokenTree::Group(g), _) => {
                let mut inner = Group::new(g.delimiter(), substitute(g.stream(), kinds));
                inner.set_span(g.span());
                out.push(inner.into());
                i += 1;
            }
            (tree, _) => {
                out.push(tree.clone());
                i += 1;
            }
        }
    }
    out.into_iter().collect()
}
