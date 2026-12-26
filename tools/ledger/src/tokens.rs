//! What the token stream says, as a check of what the syntax tree says.
use proc_macro2::{Span, TokenStream, TokenTree};
use std::collections::BTreeMap;

/// Line, from 1, and column, from 0.
pub type Place = (usize, usize);

pub fn place(span: Span) -> Place {
    let start = span.start();
    (start.line, start.column)
}

pub const ASM: [&str; 3] = ["asm", "global_asm", "naked_asm"];
const MARKS: [&str; 6] = [
    "external_body",
    "external_fn_specification",
    "external_type_specification",
    "exec_allows_no_decreases_clause",
    "assume_specification",
    "assume_unsupported_attributes",
];

/// Every marker of the file with its place. Comments and strings are no tokens.
pub fn markers(stream: TokenStream, out: &mut BTreeMap<Place, String>) {
    let trees: Vec<_> = stream.into_iter().collect();
    for (i, tree) in trees.iter().enumerate() {
        let name = match tree {
            TokenTree::Group(group) => {
                markers(group.stream(), out);
                continue;
            }
            TokenTree::Ident(ident) => ident.to_string(),
            _ => continue,
        };
        let bang = matches!(trees.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!');
        let call = matches!(trees.get(i + 1), Some(TokenTree::Group(_)));
        // `fn assume(...)` would be a definition, `x.assume(...)` a method.
        let plain = match i.checked_sub(1).map(|k| &trees[k]) {
            Some(TokenTree::Ident(before)) => *before != "fn",
            Some(TokenTree::Punct(before)) => before.as_char() != '.',
            _ => true,
        };
        let found = name == "unsafe"
            || MARKS.contains(&name.as_str())
            || ASM.contains(&name.as_str()) && bang
            || matches!(name.as_str(), "assume" | "admit") && call && plain
            || name.starts_with("assume_new") && plain;
        if found {
            out.insert(place(tree.span()), name);
        }
    }
}

/// FNV-1a, which is enough to notice a change.
pub fn digest(stream: &TokenStream) -> String {
    let hash = stream
        .to_string()
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
    format!("{:010x}", hash >> 24)
}
