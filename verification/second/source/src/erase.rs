//! Only erase proof statements and loop specifications recognized by the parser.
use std::ops::Range;
use verus_syn::{Block, Expr, ExprLoop, ExprWhile, Stmt, UnOp, spanned::Spanned, visit};

#[derive(Default)]
struct Erase {
    edits: Vec<Range<usize>>,
    verus: bool,
    prusti: bool,
}

impl<'ast> visit::Visit<'ast> for Erase {
    fn visit_stmt(&mut self, node: &'ast Stmt) {
        let is_proof = match node {
            Stmt::Expr(Expr::Unary(e), _) => self.verus && matches!(e.op, UnOp::Proof(_)),
            Stmt::Expr(Expr::Assert(_) | Expr::AssertForall(_), _) => self.verus,
            Stmt::Local(l) => self.verus && (l.ghost.is_some() || l.tracked.is_some()),
            Stmt::Macro(m) if self.prusti => {
                let path = &m.mac.path;
                path.leading_colon.is_none()
                    && path.segments.len() == 2
                    && path.segments[0].ident == "prusti_contracts"
                    && matches!(
                        path.segments[1].ident.to_string().as_str(),
                        "body_invariant" | "prusti_assert"
                    )
            }
            _ => false,
        };
        if is_proof {
            self.edits.push(node.span().byte_range());
        } else {
            visit::visit_stmt(self, node);
        }
    }

    fn visit_expr_while(&mut self, node: &'ast ExprWhile) {
        self.loop_clauses([
            node.invariant_except_break.as_ref().map(Spanned::span),
            node.invariant.as_ref().map(Spanned::span),
            node.invariant_ensures.as_ref().map(Spanned::span),
            node.ensures.as_ref().map(Spanned::span),
            node.decreases.as_ref().map(Spanned::span),
        ]);
        visit::visit_expr(self, &node.cond);
        visit::visit_block(self, &node.body);
    }

    fn visit_expr_loop(&mut self, node: &'ast ExprLoop) {
        self.loop_clauses([
            node.invariant_except_break.as_ref().map(Spanned::span),
            node.invariant.as_ref().map(Spanned::span),
            node.invariant_ensures.as_ref().map(Spanned::span),
            node.ensures.as_ref().map(Spanned::span),
            node.decreases.as_ref().map(Spanned::span),
        ]);
        visit::visit_block(self, &node.body);
    }
}

impl Erase {
    fn loop_clauses(&mut self, clauses: [Option<proc_macro2::Span>; 5]) {
        if self.verus {
            self.edits
                .extend(clauses.into_iter().flatten().map(|c| c.byte_range()));
        }
    }
}

pub fn body(source: &str, block: &Block, verus: bool, prusti: bool) -> Result<String, String> {
    let range = block.brace_token.span.join().byte_range();
    let original = source.get(range.clone()).ok_or("unusable body span")?;
    if !original.starts_with('{') || !original.ends_with('}') {
        return Err("body delimiters missing".into());
    }
    let mut erased = original.to_owned();
    let mut edits = Erase {
        edits: vec![],
        verus,
        prusti,
    };
    visit::visit_block(&mut edits, block);
    edits.edits.sort_by_key(|edit| edit.start);
    let mut prev = range.end;
    for edit in edits.edits.into_iter().rev() {
        if edit.start <= range.start
            || edit.end >= range.end
            || edit.start >= edit.end
            || edit.end > prev
        {
            return Err("unexpected proof span".into());
        }
        erased.replace_range(edit.start - range.start..edit.end - range.start, "");
        prev = edit.start;
    }
    Ok(erased)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_proof_code_is_erased() {
        let original =
            "{proof {f();} while i < n invariant i<=n, decreases n-i, {i+=1;} assert!(i == n);}";
        let plain = "{ while i < n   {i+=1;} assert!(i == n);}";
        let annotated =
            "{ while i < n   {prusti_contracts::body_invariant!(i<=n);i+=1;} assert!(i == n);}";
        let wrong =
            "{ while i < n   {prusti_contracts::body_invariant!(i<=n);i+=2;} assert!(i == n);}";
        let extract = |text, verus, prusti| {
            body(text, &verus_syn::parse_str(text).unwrap(), verus, prusti).unwrap()
        };
        assert_eq!(extract(original, true, false), plain);
        assert_eq!(extract(annotated, false, true), plain);
        assert_ne!(extract(wrong, false, true), plain);
        // `assert` can be the name of an ordinary Rust function.
        let ordinary = "{ assert(ok); }";
        assert_eq!(extract(ordinary, false, true), ordinary);
        assert_ne!(extract(ordinary, false, true), "{  }");
        let literal = "{let ghost g=0; let mut i=0; loop invariant i>=g, decreases n-i, {if i==n {break;} i+=1;}}";
        assert_eq!(
            extract(literal, true, false),
            "{ let mut i=0; loop   {if i==n {break;} i+=1;}}"
        );
    }
}
