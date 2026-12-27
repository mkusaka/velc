//! Prints as JSON lines where Rust files, with the contents of `verus! { ... }`,
//! can be changed into a wrong version, and by what.
//!
//! One line is a function (`"fn"`) or a mutant of the function before it
//! (`"at"`: bytes to replace). Code outside of functions, and the bodies of
//! macros, have none. `mutation.py` chooses, compiles and judges.
use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::{BTreeSet, HashMap};
use verus_syn::{
    Attribute, BinOp, Block, Expr, FnMode, Lit, MatchesOpToken, Member, Meta, Pat, RangeLimits,
    Signature, Stmt, UnOp, spanned::Spanned, visit, visit::Visit,
};

struct Function {
    path: String,
    name: String,
    span: (usize, usize),
    line: usize,
    /// Where a statement can be put first in the body.
    body: Option<usize>,
    verus: bool,
    mode: &'static str,
    trusted: bool,
    exported: bool,
    words: BTreeSet<String>,
    mutants: Vec<Mutant>,
}
struct Mutant {
    kind: &'static str,
    op: &'static str,
    line: usize,
    at: (usize, usize),
    to: String,
}

struct Scan<'a> {
    text: &'a str,
    /// Parameter types of the functions whose name is unique.
    types: &'a HashMap<String, Option<Vec<String>>>,
    verus: bool,
    around: Vec<String>,
    open: Vec<usize>,
    out: Vec<Function>,
}

fn bytes(span: Span) -> (usize, usize) {
    let r = span.byte_range();
    (r.start, r.end)
}

fn words(stream: TokenStream, out: &mut BTreeSet<String>) {
    for t in stream {
        match t {
            TokenTree::Group(g) => words(g.stream(), out),
            TokenTree::Ident(i) => {
                out.insert(i.to_string());
            }
            _ => {}
        }
    }
}

fn marked(attrs: &[Attribute], wanted: &[&str]) -> bool {
    attrs.iter().any(|a| {
        let mut all = BTreeSet::new();
        words(a.meta.to_token_stream(), &mut all);
        !matches!(&a.meta, Meta::NameValue(v) if v.path.is_ident("doc"))
            && wanted.iter().any(|w| all.contains(*w))
    })
}

fn types(sig: &Signature) -> Vec<String> {
    sig.inputs
        .iter()
        .filter_map(|i| match &i.kind {
            verus_syn::FnArgKind::Typed(p) => Some(p.ty.to_token_stream().to_string()),
            verus_syn::FnArgKind::Receiver(_) => None,
        })
        .collect()
}

#[derive(Default)]
struct Types(HashMap<String, Option<Vec<String>>>);
impl<'a> Visit<'a> for Types {
    fn visit_signature(&mut self, sig: &'a Signature) {
        self.0
            .entry(sig.ident.to_string())
            .and_modify(|old| *old = None)
            .or_insert_with(|| Some(types(sig)));
    }
    fn visit_macro(&mut self, m: &'a verus_syn::Macro) {
        if let Some(file) = verus(m) {
            self.visit_file(&file);
        }
    }
}

fn verus(m: &verus_syn::Macro) -> Option<verus_syn::File> {
    m.path
        .is_ident("verus")
        .then(|| verus_syn::parse2(m.tokens.clone()).expect("contents of verus!"))
}

fn leaves(block: &Block) -> bool {
    match block.stmts.last() {
        Some(Stmt::Expr(Expr::Return(_) | Expr::Break(_) | Expr::Continue(_), _)) => true,
        Some(Stmt::Expr(Expr::Block(b), _)) => leaves(&b.block),
        _ => false,
    }
}

fn has_let(e: &Expr) -> bool {
    match e {
        Expr::Let(_) => true,
        Expr::Binary(b) => has_let(&b.left) || has_let(&b.right),
        Expr::Paren(p) => has_let(&p.expr),
        _ => false,
    }
}

fn compares(e: &Expr) -> bool {
    matches!(e, Expr::Binary(b) if matches!(b.op, BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_)))
}

fn ghost_call(e: &Expr) -> bool {
    matches!(e, Expr::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == "Ghost" || s.ident == "Tracked"))
}

impl Scan<'_> {
    fn source(&self, e: &impl Spanned) -> &str {
        let (a, b) = bytes(e.span());
        &self.text[a..b]
    }
    fn add(&mut self, kind: &'static str, op: &'static str, span: Span, to: impl Into<String>) {
        if let Some(&f) = self.open.last() {
            self.out[f].mutants.push(Mutant {
                kind,
                op,
                line: span.start().line,
                at: bytes(span),
                to: to.into(),
            });
        }
    }
    fn exec(&mut self, op: &'static str, span: Span, to: impl Into<String>) {
        self.add("exec", op, span, to);
    }

    fn function(
        &mut self,
        attrs: &[Attribute],
        sig: &Signature,
        body: Option<&Block>,
        all: &dyn ToTokens,
    ) {
        let mut used = BTreeSet::new();
        words(all.to_token_stream(), &mut used);
        let mode = match sig.mode {
            FnMode::Spec(_) | FnMode::SpecChecked(_) => "spec",
            FnMode::Proof(_) | FnMode::ProofAxiom(_) => "proof",
            _ => "exec",
        };
        let name = sig.ident.to_string();
        let trusted = marked(
            attrs,
            &["external_body", "external", "external_fn_specification"],
        );
        self.out.push(Function {
            path: self
                .around
                .iter()
                .chain([&name])
                .cloned()
                .collect::<Vec<_>>()
                .join("::"),
            name,
            span: bytes(all.to_token_stream().span()),
            line: sig.ident.span().start().line,
            body: body.map(|b| bytes(b.brace_token.span.open()).1),
            verus: self.verus,
            mode,
            trusted,
            exported: sig.abi.is_some() || marked(attrs, &["no_mangle", "export_name"]),
            words: used,
            mutants: vec![],
        });
        self.open.push(self.out.len() - 1);
        if mode == "exec" {
            if self.verus {
                for (kind, list) in [
                    ("requires", sig.spec.requires.as_ref().map(|r| &r.exprs)),
                    ("ensures", sig.spec.ensures.as_ref().map(|r| &r.exprs)),
                ] {
                    list.iter()
                        .flat_map(|l| &l.exprs)
                        .for_each(|e| self.conjuncts(kind, e));
                }
            }
            if let Some(b) = body {
                self.visit_block(b);
            }
        }
        self.open.pop();
    }

    /// Each part of a contract that can be left out on its own, or made weaker.
    /// Only the positions are entered in which weaker parts make a weaker whole.
    fn conjuncts(&mut self, kind: &'static str, e: &Expr) {
        match e {
            Expr::Paren(p) => return self.conjuncts(kind, &p.expr),
            Expr::BigAnd(b) => return b.exprs.iter().for_each(|x| self.conjuncts(kind, &x.expr)),
            Expr::Binary(b) if matches!(b.op, BinOp::And(_)) => {
                self.conjuncts(kind, &b.left);
                return self.conjuncts(kind, &b.right);
            }
            Expr::Binary(b) if matches!(b.op, BinOp::Imply(_)) => {
                return self.conjuncts(kind, &b.right);
            }
            Expr::Match(m) => return m.arms.iter().for_each(|a| self.conjuncts(kind, &a.body)),
            Expr::Block(b) => return self.tail(kind, &b.block),
            Expr::If(i) if i.else_branch.is_some() => {
                self.tail(kind, &i.then_branch);
                return i
                    .else_branch
                    .iter()
                    .for_each(|(_, x)| self.conjuncts(kind, x));
            }
            Expr::Matches(m) => {
                if let Some(o) = &m.op_expr
                    && !matches!(o.op_token, MatchesOpToken::BigAnd)
                {
                    return self.conjuncts(kind, &o.rhs);
                }
            }
            Expr::Lit(_) => return,
            _ => {}
        }
        self.add(kind, "drop", e.span(), "true");
        if let Expr::Binary(b) = e {
            match b.op {
                BinOp::Lt(t) => self.add(kind, "bound", t.span(), "<="),
                BinOp::Gt(t) => self.add(kind, "bound", t.span(), ">="),
                BinOp::Le(_) => {
                    let to = format!("({}) + 1", self.source(&*b.right));
                    self.add(kind, "bound", b.right.span(), to);
                }
                BinOp::Ge(_) if !compares(&b.left) => {
                    let to = format!("({}) + 1", self.source(&*b.left));
                    self.add(kind, "bound", b.left.span(), to);
                }
                _ => {}
            }
        }
    }
    fn tail(&mut self, kind: &'static str, b: &Block) {
        if let Some(Stmt::Expr(e, None)) = b.stmts.last() {
            self.conjuncts(kind, e);
        }
    }

    fn literal(&mut self, l: &Lit) {
        match l {
            Lit::Int(i) => {
                if let Ok(n) = i.base10_parse::<u128>() {
                    let s = i.suffix().to_owned();
                    if let Some(m) = n.checked_add(1) {
                        self.exec("const+1", i.span(), format!("{m}{s}"));
                    }
                    if n > 0 {
                        self.exec("const-1", i.span(), format!("{}{s}", n - 1));
                    }
                }
            }
            Lit::Byte(b) => {
                let n = b.value();
                if n < 255 {
                    self.exec("const+1", b.span(), format!("{}u8", n + 1));
                }
                if n > 0 {
                    self.exec("const-1", b.span(), format!("{}u8", n - 1));
                }
            }
            Lit::Bool(b) => self.exec("bool", b.span(), if b.value { "false" } else { "true" }),
            _ => {}
        }
    }

    fn condition(&mut self, e: &Expr) {
        if has_let(e) {
            return;
        }
        let to = match e {
            Expr::Unary(u) if matches!(u.op, UnOp::Not(_)) => self.source(&*u.expr).to_owned(),
            _ => format!("!({})", self.source(e)),
        };
        self.exec("negate", e.span(), to);
    }

    fn binary(&mut self, b: &verus_syn::ExprBinary) {
        let to: &[(&str, &str)] = match b.op {
            BinOp::Lt(_) => &[("compare", "<=")],
            BinOp::Le(_) => &[("compare", "<")],
            BinOp::Gt(_) => &[("compare", ">=")],
            BinOp::Ge(_) => &[("compare", ">")],
            BinOp::Eq(_) => &[("compare", "!=")],
            BinOp::Ne(_) => &[("compare", "==")],
            BinOp::And(_) if !has_let(&b.left) && !has_let(&b.right) => &[("and-or", "||")],
            BinOp::Or(_) => &[("and-or", "&&")],
            BinOp::Add(_) => &[("arith", "-")],
            BinOp::Sub(_) => &[("arith", "+")],
            BinOp::Mul(_) => &[("arith", "+")],
            BinOp::Div(_) => &[("arith", "*")],
            BinOp::Rem(_) => &[("arith", "/")],
            BinOp::BitAnd(_) => &[("bits", "|")],
            BinOp::BitOr(_) => &[("bits", "&")],
            BinOp::BitXor(_) => &[("bits", "|")],
            BinOp::Shl(_) => &[("shift", ">>")],
            BinOp::Shr(_) => &[("shift", "<<")],
            BinOp::AddAssign(_) => &[("arith", "-=")],
            BinOp::SubAssign(_) => &[("arith", "+=")],
            BinOp::BitAndAssign(_) => &[("bits", "|=")],
            BinOp::BitOrAssign(_) => &[("bits", "&=")],
            BinOp::ShlAssign(_) => &[("shift", ">>=")],
            BinOp::ShrAssign(_) => &[("shift", "<<=")],
            _ => &[],
        };
        for (op, new) in to {
            self.exec(op, b.op.span(), *new);
        }
        if matches!(b.op, BinOp::Shl(_) | BinOp::Shr(_)) && !matches!(*b.right, Expr::Lit(_)) {
            let to = format!("({} + 1)", self.source(&*b.right));
            self.exec("shift", b.right.span(), to);
        }
        // One side of a check is forgotten.
        if matches!(b.op, BinOp::And(_) | BinOp::Or(_)) && !has_let(&b.left) && !has_let(&b.right) {
            for side in [&b.left, &b.right] {
                let to = self.source(&**side).to_owned();
                self.exec("half", b.span(), format!("({to})"));
            }
        }
    }

    fn swap<'e>(&mut self, name: &str, args: impl Iterator<Item = &'e Expr>) {
        let Some(Some(types)) = self.types.get(name) else {
            return;
        };
        let args: Vec<_> = args.collect();
        if types.len() != args.len() {
            return;
        }
        for i in 0..args.len() {
            let Some(j) = (i + 1..args.len()).find(|&j| types[j] == types[i]) else {
                continue;
            };
            let (a, b) = (
                self.source(args[i]).to_owned(),
                self.source(args[j]).to_owned(),
            );
            if a == b || ghost_call_or_macro(args[i]) {
                continue;
            }
            let (start, end) = (bytes(args[i].span()), bytes(args[j].span()));
            let to = format!("{b}{}{a}", &self.text[start.1..end.0]);
            let line = args[i].span().start().line;
            if let Some(&f) = self.open.last() {
                self.out[f].mutants.push(Mutant {
                    kind: "exec",
                    op: "swap",
                    line,
                    at: (start.0, end.1),
                    to,
                });
            }
        }
    }
}

fn ghost_call_or_macro(e: &Expr) -> bool {
    matches!(e, Expr::Macro(_)) || matches!(e, Expr::Call(c) if ghost_call(&c.func))
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_attribute(&mut self, _: &'a Attribute) {}
    fn visit_type(&mut self, _: &'a verus_syn::Type) {}
    fn visit_generic_argument(&mut self, _: &'a verus_syn::GenericArgument) {}
    fn visit_item_const(&mut self, _: &'a verus_syn::ItemConst) {}
    fn visit_item_static(&mut self, _: &'a verus_syn::ItemStatic) {}

    fn visit_macro(&mut self, m: &'a verus_syn::Macro) {
        if let Some(file) = verus(m) {
            let old = std::mem::replace(&mut self.verus, true);
            let mut inner = Scan {
                text: self.text,
                types: self.types,
                verus: true,
                around: self.around.clone(),
                open: vec![],
                out: vec![],
            };
            inner.visit_file(&file);
            self.out.append(&mut inner.out);
            self.verus = old;
        }
    }
    fn visit_item_mod(&mut self, m: &'a verus_syn::ItemMod) {
        if !marked(&m.attrs, &["kani", "test"]) {
            self.around.push(m.ident.to_string());
            visit::visit_item_mod(self, m);
            self.around.pop();
        }
    }
    fn visit_item_impl(&mut self, i: &'a verus_syn::ItemImpl) {
        let name = match &*i.self_ty {
            verus_syn::Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
            _ => None,
        };
        self.around.push(name.unwrap_or_else(|| "impl".into()));
        visit::visit_item_impl(self, i);
        self.around.pop();
    }
    fn visit_item_trait(&mut self, i: &'a verus_syn::ItemTrait) {
        self.around.push(i.ident.to_string());
        visit::visit_item_trait(self, i);
        self.around.pop();
    }
    fn visit_item_fn(&mut self, f: &'a verus_syn::ItemFn) {
        self.function(&f.attrs, &f.sig, Some(&f.block), f);
    }
    fn visit_impl_item_fn(&mut self, f: &'a verus_syn::ImplItemFn) {
        self.function(&f.attrs, &f.sig, Some(&f.block), f);
    }
    fn visit_trait_item_fn(&mut self, f: &'a verus_syn::TraitItemFn) {
        self.function(&f.attrs, &f.sig, f.default.as_ref(), f);
    }
    fn visit_assume_specification(&mut self, a: &'a verus_syn::AssumeSpecification) {
        let mut used = BTreeSet::new();
        words(a.to_token_stream(), &mut used);
        self.out.push(Function {
            path: a.path.to_token_stream().to_string().replace(' ', ""),
            name: a
                .path
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default(),
            span: bytes(a.span()),
            line: a.span().start().line,
            body: None,
            verus: true,
            mode: "exec",
            trusted: true,
            exported: false,
            words: used,
            mutants: vec![],
        });
        self.open.push(self.out.len() - 1);
        for (kind, list) in [
            ("requires", a.requires.as_ref().map(|r| &r.exprs)),
            ("ensures", a.ensures.as_ref().map(|r| &r.exprs)),
        ] {
            list.iter()
                .flat_map(|l| &l.exprs)
                .for_each(|e| self.conjuncts(kind, e));
        }
        self.open.pop();
    }

    fn visit_local(&mut self, l: &'a verus_syn::Local) {
        if l.ghost.is_none() && l.tracked.is_none() && !ghost_pattern(&l.pat) {
            visit::visit_local(self, l);
        }
    }
    fn visit_pat(&mut self, p: &'a Pat) {
        if let Pat::Lit(l) = p {
            self.literal(&l.lit);
        } else {
            visit::visit_pat(self, p);
        }
    }

    fn visit_block(&mut self, b: &'a Block) {
        for s in &b.stmts {
            match s {
                Stmt::Expr(Expr::If(i), _) if i.else_branch.is_none() => {
                    let op = if leaves(&i.then_branch) {
                        "guard"
                    } else {
                        "statement"
                    };
                    if !leaves_only_ghost(&i.then_branch) {
                        self.exec(op, s.span(), "");
                    }
                }
                Stmt::Expr(e, Some(_)) => match e {
                    Expr::Assign(_) | Expr::MethodCall(_) => self.exec("statement", s.span(), ""),
                    Expr::Call(c) if !ghost_call(&c.func) => self.exec("statement", s.span(), ""),
                    Expr::Binary(_) => self.exec("statement", s.span(), ""),
                    _ => {}
                },
                _ => {}
            }
            self.visit_stmt(s);
        }
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Assume(_)
            | Expr::Assert(_)
            | Expr::AssertForall(_)
            | Expr::RevealHide(_)
            | Expr::Macro(_) => {}
            Expr::Unary(u)
                if matches!(
                    u.op,
                    UnOp::Proof(_) | UnOp::Forall(_) | UnOp::Exists(_) | UnOp::Choose(_)
                ) => {}
            Expr::Call(c) if ghost_call(&c.func) => {}
            Expr::Call(c) => {
                if let Expr::Path(p) = &*c.func
                    && let Some(s) = p.path.segments.last()
                {
                    self.swap(&s.ident.to_string(), c.args.iter());
                }
                visit::visit_expr(self, e);
            }
            Expr::MethodCall(m) => {
                self.swap(&m.method.to_string(), m.args.iter());
                visit::visit_expr(self, e);
            }
            Expr::Lit(l) => self.literal(&l.lit),
            Expr::Path(p) => self.path(p),
            Expr::Binary(b) => {
                self.binary(b);
                visit::visit_expr(self, e);
            }
            Expr::If(i) => {
                self.condition(&i.cond);
                visit::visit_expr(self, e);
            }
            Expr::While(w) => {
                self.condition(&w.cond);
                self.visit_expr(&w.cond);
                self.visit_block(&w.body);
            }
            Expr::Loop(l) => self.visit_block(&l.body),
            Expr::ForLoop(f) => {
                self.visit_expr(&f.expr);
                self.visit_block(&f.body);
            }
            Expr::Closure(c) => self.visit_expr(&c.body),
            Expr::Range(r) if r.start.is_some() && r.end.is_some() => {
                let to = if matches!(r.limits, RangeLimits::HalfOpen(_)) {
                    "..="
                } else {
                    ".."
                };
                self.exec("compare", r.limits.span(), to);
                visit::visit_expr(self, e);
            }
            // The index of a tuple is no number.
            Expr::Field(f) if matches!(f.member, Member::Unnamed(_)) => self.visit_expr(&f.base),
            _ => visit::visit_expr(self, e),
        }
    }
}

impl Scan<'_> {
    fn path(&mut self, p: &verus_syn::ExprPath) {
        let Some(last) = p.path.segments.last() else {
            return;
        };
        let to: &[&str] = match last.ident.to_string().as_str() {
            "MAX" if p.path.segments.len() > 1 => {
                let to = format!("({} - 1)", self.source(p));
                return self.exec("limit", p.span(), to);
            }
            "MIN" if p.path.segments.len() > 1 => {
                let to = format!("({} + 1)", self.source(p));
                return self.exec("limit", p.span(), to);
            }
            "SeqCst" => &["AcqRel", "Relaxed"],
            "AcqRel" => &["Acquire", "Release"],
            "Acquire" | "Release" => &["Relaxed"],
            _ => return,
        };
        for new in to {
            self.exec("order", last.ident.span(), *new);
        }
    }
}

fn ghost_pattern(p: &Pat) -> bool {
    matches!(p, Pat::TupleStruct(t) if t.path.segments.last().is_some_and(|s| s.ident == "Ghost" || s.ident == "Tracked"))
}

/// `if c { proof { ... } }` and the like do nothing.
fn leaves_only_ghost(b: &Block) -> bool {
    b.stmts.iter().all(|s| {
        matches!(s, Stmt::Expr(Expr::Unary(u), _) if matches!(u.op, UnOp::Proof(_)))
            || matches!(s, Stmt::Expr(Expr::Assert(_) | Expr::AssertForall(_), _))
    })
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 32 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let files: Vec<_> = std::env::args()
        .skip(1)
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
            let tree = verus_syn::parse_file(&text).unwrap_or_else(|e| panic!("{p}: {e}"));
            (p, text, tree)
        })
        .collect();
    let mut all = Types::default();
    files.iter().for_each(|(_, _, tree)| all.visit_file(tree));
    for (path, text, tree) in &files {
        let mut scan = Scan {
            text,
            types: &all.0,
            verus: false,
            around: vec![],
            open: vec![],
            out: vec![],
        };
        scan.visit_file(tree);
        for f in &scan.out {
            let words: Vec<_> = f.words.iter().map(|w| quoted(w)).collect();
            println!(
                "{{\"fn\":{},\"file\":{},\"name\":{},\"line\":{},\"span\":[{},{}],\"body\":{},\"verus\":{},\"mode\":\"{}\",\"trusted\":{},\"exported\":{},\"words\":[{}]}}",
                quoted(&f.path),
                quoted(path),
                quoted(&f.name),
                f.line,
                f.span.0,
                f.span.1,
                f.body.map_or("null".into(), |b| b.to_string()),
                f.verus,
                f.mode,
                f.trusted,
                f.exported,
                words.join(",")
            );
            for m in &f.mutants {
                println!(
                    "{{\"at\":[{},{}],\"line\":{},\"kind\":\"{}\",\"op\":\"{}\",\"to\":{}}}",
                    m.at.0,
                    m.at.1,
                    m.line,
                    m.kind,
                    m.op,
                    quoted(&m.to)
                );
            }
        }
    }
}
