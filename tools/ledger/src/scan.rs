//! One file: its trusted places, and the names that `ledger.py` needs.
use crate::{
    json,
    macros::{self, Body, DOLLAR},
    tokens::{ASM, Place, digest, markers, place},
    values::{Kind, Scopes, Value, depth, value},
};
use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use verus_syn::{
    Abi, Attribute, Block, Expr, FnMode, Item, Meta, Signature, Stmt, Type, UnOp, spanned::Spanned,
    visit, visit::Visit,
};

/// Something that an unsafe block does, or may do: the compiler knows the
/// types, this program often does not.
struct Op {
    what: &'static str,
    name: String,
    on: Vec<Value>,
}

struct Row {
    kind: &'static str,
    at: Place,
    path: String,
    cfg: Vec<String>,
    /// Index into `functions`, and into `rows` of the unsafe block around it.
    function: Option<usize>,
    inside: Option<usize>,
    macro_: String,
    verus: bool,
    digest: String,
    condition: String,
    source: &'static str,
    ops: Vec<Op>,
}

struct Function {
    path: String,
    name: String,
    unsafe_: bool,
    exported: bool,
    /// The symbol of a function in an extern block, or empty.
    symbol: String,
    verus: bool,
    ghost: bool,
    trusted: bool,
    /// Has a `requires` clause, the only part of a contract that Verus checks.
    requires: bool,
    raw: bool,
    /// Takes numbers only.
    plain: bool,
    condition: String,
    digest: String,
    /// The signature with its whole contract of a trusted function; all of a specification.
    contract: String,
    cfg: Vec<String>,
    /// Every name in it, so that nothing which it may call is missed.
    mentions: Vec<String>,
    /// The types of the parameters, and of the result.
    types: Vec<String>,
    /// Bindings with a stated type in the signature, excluding destructured arguments.
    parameters: Vec<(String, String)>,
    /// Source ranges erased before Rust execution (only in parsed Verus bodies).
    erased: Vec<[Place; 2]>,
    /// Where `fn` is, and where the block begins and ends. No block is at 0.
    from: Place,
    block: [Place; 2],
}

#[derive(Default)]
pub struct Found {
    rows: Vec<Row>,
    functions: Vec<Function>,
    /// Name, `#[path]`, modules around it, cfg.
    modules: Vec<(String, String, Vec<String>, Vec<String>)>,
    includes: Vec<(String, Vec<String>)>,
    /// Mutable statics, and immutable ones of extern blocks.
    statics: Vec<String>,
    externs: Vec<String>,
    unions: Vec<String>,
    /// Field name and whether it is a raw pointer.
    fields: Vec<(String, bool)>,
    /// Named types and the stated types of their fields; non-structs are opaque.
    named_types: Vec<(String, Vec<(String, String)>)>,
    uses: Vec<(String, String, Vec<String>)>,
    /// Symbols that this file defines for the linker, in Rust or in assembly.
    symbols: Vec<String>,
    /// Imported names, each with its full path.
    imports: Vec<(String, String)>,
    /// The macros defined here.
    macros: Vec<String>,
    cfg: Vec<String>,
    keywords: BTreeMap<&'static str, usize>,
    /// Macro contents that no grammar fitted.
    walked: usize,
}

struct Scan<'a> {
    lines: Vec<&'a str>,
    out: Found,
    seen: BTreeMap<Place, &'static str>,
    errors: Vec<String>,
    cfg: Vec<String>,
    path: Vec<String>,
    modules: Vec<String>,
    macros: Vec<String>,
    verus: bool,
    function: Option<usize>,
    blocks: Vec<usize>,
    trusted: Vec<usize>,
    statement: usize,
    scopes: Scopes,
    places: HashSet<Place>,
}

pub fn file(text: &str) -> Result<Found, String> {
    let show = |e: verus_syn::Error| {
        format!(
            "{}:{}: {e}",
            e.span().start().line,
            e.span().start().column + 1
        )
    };
    let stream: TokenStream = text
        .parse()
        .map_err(|e: proc_macro2::LexError| show(e.into()))?;
    let tree = verus_syn::parse_file(text).map_err(show)?;
    let mut scan = Scan {
        lines: text.lines().collect(),
        out: Found::default(),
        seen: BTreeMap::new(),
        errors: vec![],
        cfg: vec![],
        path: vec![],
        modules: vec![],
        macros: vec![],
        verus: false,
        function: None,
        blocks: vec![],
        trusted: vec![],
        statement: 0,
        scopes: Scopes::default(),
        places: HashSet::new(),
    };
    scan.conditions(&tree.attrs);
    scan.out.cfg = scan.cfg.clone();
    scan.visit_file(&tree);
    let mut expected = BTreeMap::new();
    markers(stream, &mut expected);
    for (at, name) in &expected {
        match scan.seen.get(at) {
            Some(category) if name == "unsafe" => {
                *scan.out.keywords.entry(category).or_default() += 1
            }
            Some(_) => {}
            None => scan.errors.push(format!(
                "{}:{}: `{name}` is in no known construct",
                at.0,
                at.1 + 1
            )),
        }
    }
    for at in scan.seen.keys().filter(|at| !expected.contains_key(at)) {
        scan.errors
            .push(format!("{}:{}: no marker there", at.0, at.1 + 1));
    }
    if scan.errors.is_empty() {
        Ok(scan.out)
    } else {
        Err(scan.errors.join("\n  "))
    }
}

fn squeeze(text: &str) -> String {
    text.replace(DOLLAR, "$")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Types without a pointer, by name. The last ones are complex numbers.
const NUMBERS: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "bool", "c_int", "c_uint", "c_long", "c_ulong", "c_char", "c_double", "c_float", "Pair",
    "Pair64", "C32", "C64", "Lanes",
];

fn plain(sig: &Signature) -> bool {
    sig.inputs.iter().all(|i| match &i.kind {
        verus_syn::FnArgKind::Typed(p) => {
            NUMBERS.contains(&p.ty.to_token_stream().to_string().as_str())
        }
        verus_syn::FnArgKind::Receiver(_) => false,
    })
}

fn exported(attrs: &[Attribute], abi: Option<&Abi>) -> bool {
    abi.is_some()
        && attrs.iter().any(|a| {
            let text = a.meta.to_token_stream().to_string();
            text.contains("no_mangle") || text.contains("export_name")
        })
}

fn imports(tree: &verus_syn::UseTree, before: String, out: &mut Vec<(String, String)>) {
    use verus_syn::UseTree;
    match tree {
        UseTree::Path(p) => imports(&p.tree, format!("{before}{}::", p.ident), out),
        UseTree::Name(n) => out.push((n.ident.to_string(), format!("{before}{}", n.ident))),
        UseTree::Rename(r) => out.push((r.rename.to_string(), format!("{before}{}", r.ident))),
        UseTree::Group(g) => g.items.iter().for_each(|t| imports(t, before.clone(), out)),
        UseTree::Glob(_) => out.push(("*".into(), format!("{before}*"))),
    }
}

/// Every name of the tokens: `f`, `.f` for a method and `m::f` with a path.
fn identifiers(stream: &TokenStream) -> Vec<String> {
    fn walk(stream: TokenStream, out: &mut BTreeSet<String>) {
        let trees: Vec<_> = stream.into_iter().collect();
        let is = |i: Option<usize>, c| matches!(i.and_then(|i| trees.get(i)), Some(TokenTree::Punct(p)) if p.as_char() == c);
        for (i, tree) in trees.iter().enumerate() {
            match tree {
                TokenTree::Group(g) => walk(g.stream(), out),
                TokenTree::Ident(name) => {
                    let before = |n| i.checked_sub(n);
                    out.insert(if is(before(1), ':') && is(before(2), ':') {
                        match before(3).map(|k| &trees[k]) {
                            Some(TokenTree::Ident(module)) => format!("{module}::{name}"),
                            // `<T>::f`
                            _ => format!(".{name}"),
                        }
                    } else if is(before(1), '.') && !is(before(2), '.') {
                        format!(".{name}")
                    } else {
                        name.to_string()
                    });
                }
                _ => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(stream.clone(), &mut out);
    out.into_iter()
        .map(|name| name.replace(DOLLAR, "$"))
        .collect()
}

#[derive(Default)]
struct Erased(Vec<[Place; 2]>);

impl Erased {
    fn range(&mut self, node: &impl Spanned) {
        let span = node.span();
        let end = span.end();
        self.0.push([place(span), (end.line, end.column)]);
    }
}

macro_rules! erased_nodes {
    ($($visit:ident: $kind:ident),* $(,)?) => {$ (
        fn $visit(&mut self, node: &'ast verus_syn::$kind) {
            self.range(node);
        }
    )*};
}

impl<'ast> Visit<'ast> for Erased {
    fn visit_local(&mut self, local: &'ast verus_syn::Local) {
        if local.ghost.is_some() || local.tracked.is_some() {
            self.range(local);
        } else {
            visit::visit_local(self, local);
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        let erased = match expr {
            Expr::Assert(_) | Expr::AssertForall(_) | Expr::Assume(_) | Expr::RevealHide(_) => true,
            Expr::Unary(u) => matches!(u.op, UnOp::Proof(_)),
            Expr::Call(c) => {
                matches!(&*c.func, Expr::Path(p) if p.path.is_ident("Ghost") || p.path.is_ident("Tracked"))
            }
            _ => false,
        };
        if erased {
            self.range(expr);
        } else {
            visit::visit_expr(self, expr);
        }
    }

    erased_nodes!(
        visit_requires: Requires,
        visit_ensures: Ensures,
        visit_decreases: Decreases,
        visit_invariant: Invariant,
        visit_invariant_ensures: InvariantEnsures,
        visit_invariant_except_break: InvariantExceptBreak,
        visit_broadcast_use: BroadcastUse,
    );
}

fn types(sig: &Signature) -> Vec<String> {
    let text = |ty: &Type| squeeze(&ty.to_token_stream().to_string()).replace(DOLLAR, "$");
    let mut out: Vec<_> = sig
        .inputs
        .iter()
        .map(|p| match &p.kind {
            verus_syn::FnArgKind::Typed(p) => text(&p.ty),
            verus_syn::FnArgKind::Receiver(_) => "self".into(),
        })
        .collect();
    if sig.variadic.is_some() {
        out.push("...".into());
    }
    out.push(match &sig.output {
        verus_syn::ReturnType::Type(_, _, _, ty) => text(ty),
        verus_syn::ReturnType::Default => "()".into(),
    });
    out
}

/// The symbols of `#[no_mangle]` and `#[export_name]`.
fn symbols(attrs: &[Attribute], name: &str) -> Vec<String> {
    let mut out = vec![];
    for a in attrs {
        let text = a.meta.to_token_stream().to_string();
        if text.contains("no_mangle") {
            out.push(name.to_owned());
        }
        if text.contains("export_name") {
            let mut all = String::new();
            literals(a.meta.to_token_stream(), &mut all);
            out.extend(all.lines().map(|l| l.trim_matches('"').to_owned()));
        }
    }
    out
}

fn verifier(attrs: &[Attribute], mark: &str) -> Option<Span> {
    attrs.iter().find_map(|a| {
        let segments = &a.path().segments;
        (segments.len() == 2 && segments[0].ident == "verifier" && segments[1].ident == mark)
            .then(|| segments[1].ident.span())
    })
}

/// The text after a heading `# Safety`, up to the next heading.
fn documented(attrs: &[Attribute]) -> Option<String> {
    let lines = documentation(attrs);
    let start = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case("# safety"))?
        + 1;
    let text = lines[start..]
        .iter()
        .take_while(|l| !l.trim_start().starts_with('#'));
    Some(squeeze(&text.cloned().collect::<Vec<_>>().join(" ")))
}

fn documentation(attrs: &[Attribute]) -> Vec<String> {
    let mut lines = vec![];
    for a in attrs.iter().filter(|a| a.path().is_ident("doc")) {
        if let Meta::NameValue(v) = &a.meta
            && let Expr::Lit(l) = &v.value
            && let verus_syn::Lit::Str(s) = &l.lit
        {
            lines.extend(s.value().lines().map(str::to_owned));
        }
    }
    lines
}

/// The attributes of an expression, or none for the kinds that have none.
fn attributes(e: &Expr) -> &[Attribute] {
    macro_rules! of {
        ($($kind:ident)*) => { match e { $(Expr::$kind(x) => &x.attrs,)* _ => &[] } };
    }
    of!(Array Assign Async Await Binary Block Break Call Cast Closure Const Continue Field ForLoop Group If Index Infer
        Let Lit Loop Macro Match MethodCall Paren Path Range RawAddr Reference Repeat Return Struct Try TryBlock Tuple
        Unary Unsafe While Yield)
}

/// The parser leaves `safe fn` in an extern block as text. Read it without the word.
fn declaration(item: &verus_syn::ForeignItem) -> (verus_syn::ForeignItem, bool) {
    if let verus_syn::ForeignItem::Verbatim(text) = item {
        let mut found = false;
        let rest = text.clone().into_iter().filter(|t| {
            let word = !found && matches!(t, TokenTree::Ident(i) if i == "safe");
            found |= word;
            !word
        });
        if let Ok(read) = verus_syn::parse2(rest.collect()) {
            return (read, found);
        }
    }
    (item.clone(), false)
}

/// Attributes before a statement end up at its leftmost expression.
fn leading<'e>(mut e: &'e Expr, out: &mut Vec<&'e Attribute>) {
    loop {
        out.extend(attributes(e));
        e = match e {
            Expr::Assign(x) => &x.left,
            Expr::Binary(x) => &x.left,
            Expr::Cast(x) => &x.expr,
            _ => return,
        };
    }
}

fn type_name(ty: &Type) -> String {
    match ty {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default(),
        other => squeeze(&other.to_token_stream().to_string()).replace(' ', ""),
    }
}

fn mentions(stream: TokenStream, wanted: &dyn Fn(&str) -> bool) -> bool {
    stream.into_iter().any(|t| match t {
        TokenTree::Group(g) => mentions(g.stream(), wanted),
        TokenTree::Ident(i) => wanted(&i.to_string()),
        _ => false,
    })
}

fn literals(stream: TokenStream, out: &mut String) {
    for t in stream {
        match t {
            TokenTree::Group(g) => literals(g.stream(), out),
            TokenTree::Literal(l) => {
                *out += &l.to_string();
                out.push('\n');
            }
            _ => {}
        }
    }
}

impl Scan<'_> {
    fn error(&mut self, span: Span, text: &str) {
        let (line, column) = place(span);
        self.errors.push(format!("{line}:{}: {text}", column + 1));
    }

    fn account(&mut self, span: Span, category: &'static str) {
        self.seen.insert(place(span), category);
    }

    /// Adds the `cfg` of these attributes. The caller restores the old length.
    fn conditions<'b>(&mut self, attrs: impl IntoIterator<Item = &'b Attribute>) {
        for a in attrs {
            match &a.meta {
                Meta::List(l) if l.path.is_ident("cfg") => {
                    self.cfg.push(squeeze(&l.tokens.to_string()))
                }
                Meta::List(l)
                    if l.path.is_ident("cfg_attr")
                        && mentions(l.tokens.clone(), &|w| {
                            matches!(w, "verifier" | "path" | "cfg")
                        }) =>
                {
                    self.error(
                        a.span(),
                        "cfg_attr with cfg, path or verifier is not supported",
                    );
                }
                _ => {}
            }
        }
    }

    fn scoped<'b>(
        &mut self,
        attrs: impl IntoIterator<Item = &'b Attribute>,
        then: impl FnOnce(&mut Self),
    ) {
        let old = self.cfg.len();
        self.conditions(attrs);
        then(self);
        self.cfg.truncate(old);
    }

    /// The comment that ends on the line before `line`; attributes may follow it.
    fn above(&self, line: usize) -> Option<String> {
        let mut text = vec![];
        for l in self.lines[..line.saturating_sub(1).min(self.lines.len())]
            .iter()
            .rev()
        {
            let l = l.trim();
            if let Some(comment) = l.strip_prefix("//") {
                text.push(comment.trim_start_matches(['/', '!']).trim());
            } else if !(l.starts_with("#[") && text.is_empty()) {
                break;
            }
        }
        text.reverse();
        marked(&text.join(" "))
    }

    /// The `SAFETY:` comment of what stands at `span`: before it, before its
    /// statement, at the end of its line or first in its block.
    fn comment(&self, span: Span) -> Option<String> {
        let (line, column) = place(span);
        let here = self
            .lines
            .get(line - 1)
            .and_then(|l| l.get(column..))
            .unwrap_or("");
        let trailing = here.rfind("//").and_then(|at| marked(&here[at + 2..]));
        let inner = || {
            let first = self.lines[line.min(self.lines.len())..]
                .iter()
                .take_while(|l| l.trim_start().starts_with("//"));
            marked(
                &first
                    .map(|l| l.trim().trim_start_matches('/').trim())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        self.above(line)
            .or_else(|| {
                (self.statement > 0)
                    .then(|| self.above(self.statement))
                    .flatten()
            })
            .or(trailing)
            .or_else(inner)
    }

    fn row(&mut self, kind: &'static str, span: Span, stream: &TokenStream) -> usize {
        if matches!(
            kind,
            "unsafe-block" | "unsafe-fn" | "unsafe-impl" | "unsafe-trait" | "unsafe-extern"
        ) {
            self.account(span, kind);
        }
        let comment = self.comment(span);
        self.out.rows.push(Row {
            kind,
            at: place(span),
            path: self.path.join("::").replace(DOLLAR, "$"),
            cfg: self.cfg.clone(),
            function: self.function,
            inside: self.blocks.last().copied(),
            macro_: self.macros.last().cloned().unwrap_or_default(),
            verus: self.verus,
            digest: digest(stream),
            source: if comment.is_some() {
                "SAFETY comment"
            } else {
                ""
            },
            condition: comment.unwrap_or_default(),
            ops: vec![],
        });
        self.out.rows.len() - 1
    }

    /// What happens outside an unsafe block is no operation of it. A trusted
    /// body collects those of all its blocks.
    fn op(&mut self, what: &'static str, name: impl Into<String>, on: Vec<Value>) {
        let Some(&block) = self.blocks.last() else {
            return;
        };
        let name = name.into().replace(DOLLAR, "$");
        for row in self.trusted.iter().copied().chain([block]) {
            self.out.rows[row].ops.push(Op {
                what,
                name: name.clone(),
                on: on.clone(),
            });
        }
    }

    /// Rows for the marks of the verifier on one item.
    fn marks(&mut self, attrs: &[Attribute], whole: &TokenStream, contract: &str) -> Option<usize> {
        let mut body = None;
        for (mark, kind) in [
            ("external_body", "external-body"),
            ("external", "external-body"),
            ("external_fn_specification", "external-spec"),
            ("external_type_specification", "external-spec"),
            ("exec_allows_no_decreases_clause", "no-decreases"),
            ("assume_unsupported_attributes", "unchecked-attribute"),
        ] {
            if let Some(span) = verifier(attrs, mark) {
                if mark != "external" {
                    self.account(span, kind);
                }
                let row = self.row(kind, span, whole);
                if kind == "external-body" {
                    body = Some(row);
                }
                let place = &mut self.out.rows[row];
                if kind != "no-decreases" && kind != "unchecked-attribute" && !contract.is_empty() {
                    place.condition = [place.condition.as_str(), contract].join(" ").trim().into();
                    place.source = "contract";
                }
            }
        }
        body
    }

    fn function(
        &mut self,
        attrs: &[Attribute],
        sig: &Signature,
        block: Option<&Block>,
        whole: TokenStream,
    ) {
        let spec = &sig.spec;
        let requires = spec
            .requires
            .as_ref()
            .map(|r| squeeze(&r.to_token_stream().to_string()));
        let ensures = spec
            .ensures
            .as_ref()
            .map(|r| squeeze(&r.to_token_stream().to_string()));
        let doc = documented(attrs);
        let condition = [doc.clone(), requires.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        let raw = matches!(&sig.output, verus_syn::ReturnType::Type(_, _, _, ty) if depth(ty) > 0);
        self.path.push(sig.ident.to_string());
        self.out
            .symbols
            .extend(symbols(attrs, &sig.ident.to_string()));
        let mut erased = Erased::default();
        if self.verus
            && let Some(block) = block
        {
            erased.visit_block(block);
        }
        self.out.functions.push(Function {
            path: self.path.join("::").replace(DOLLAR, "$"),
            name: sig.ident.to_string().replace(DOLLAR, "$"),
            unsafe_: sig.unsafety.is_some(),
            exported: exported(attrs, sig.abi.as_ref()),
            symbol: String::new(),
            verus: self.verus,
            ghost: !matches!(sig.mode, FnMode::Default | FnMode::Exec(_)),
            trusted: verifier(attrs, "external_body")
                .or(verifier(attrs, "external"))
                .is_some(),
            requires: requires.is_some(),
            raw,
            plain: plain(sig),
            condition: condition.clone(),
            digest: digest(&whole),
            contract: if verifier(attrs, "external_body").is_some() {
                squeeze(&sig.to_token_stream().to_string())
            } else if matches!(sig.mode, FnMode::Spec(_) | FnMode::SpecChecked(_)) {
                squeeze(&whole.to_string())
            } else {
                String::new()
            },
            cfg: self.cfg.clone(),
            mentions: identifiers(&whole),
            types: types(sig),
            parameters: sig
                .inputs
                .iter()
                .filter_map(|arg| {
                    if let verus_syn::FnArgKind::Typed(arg) = &arg.kind
                        && let verus_syn::Pat::Ident(name) = &*arg.pat
                    {
                        Some((
                            name.ident.to_string(),
                            squeeze(&arg.ty.to_token_stream().to_string()),
                        ))
                    } else {
                        None
                    }
                })
                .collect(),
            erased: erased.0,
            from: place(sig.fn_token.span),
            block: block.map_or([(0, 0); 2], |b| {
                let end = b.brace_token.span.close().end();
                [place(b.brace_token.span.open()), (end.line, end.column)]
            }),
        });
        let old = (
            self.function.replace(self.out.functions.len() - 1),
            std::mem::take(&mut self.blocks),
            self.scopes.hide(),
        );
        let statement = std::mem::replace(&mut self.statement, 0);
        let first = attrs.iter().map(|a| place(a.span()).0).min();
        if let Some(token) = &sig.unsafety {
            let row = self.row("unsafe-fn", token.span, &sig.to_token_stream());
            if !condition.is_empty() {
                self.out.rows[row].source = if doc.is_some() {
                    "Safety section"
                } else {
                    "requires"
                };
                self.out.rows[row].condition = condition;
            } else if self.out.rows[row].source.is_empty()
                && let Some(text) = first.and_then(|l| self.above(l))
            {
                self.out.rows[row].source = "SAFETY comment";
                self.out.rows[row].condition = text;
            }
        }
        if let FnMode::ProofAxiom(mode) = &sig.mode {
            self.row("axiom", mode.span(), &whole);
        }
        let contract = [doc, requires, ensures.map(|e| format!("trusted: {e}"))];
        let body = self.marks(
            attrs,
            &whole,
            &contract.into_iter().flatten().collect::<Vec<_>>().join(" "),
        );
        self.trusted.extend(body);
        self.scopes.enter();
        self.visit_signature(sig);
        self.scopes
            .parameters(sig.inputs.iter(), exported(attrs, sig.abi.as_ref()));
        if let Some(block) = block {
            self.visit_block(block);
        }
        if body.is_some() {
            self.trusted.pop();
        }
        (self.function, self.blocks, self.scopes) = old;
        self.statement = statement;
        self.path.pop();
    }

    fn inside(&mut self, name: String, then: impl FnOnce(&mut Self)) {
        self.path.push(name);
        then(self);
        self.path.pop();
    }

    fn body(&mut self, body: &Body) {
        match body {
            Body::Items(file) => {
                let old = self.cfg.len();
                self.conditions(&file.attrs);
                self.visit_file(file);
                self.cfg.truncate(old);
            }
            Body::Statements(list) => list.iter().for_each(|s| self.visit_stmt(s)),
            Body::Expressions(list) => list.iter().for_each(|e| self.visit_expr(e)),
        }
    }

    /// The contents of a macro whose grammar is not known.
    fn unknown(&mut self, stream: TokenStream) {
        let mut found = BTreeMap::new();
        markers(stream.clone(), &mut found);
        // A safe function made by a macro can still call proved code. Keep
        // those edges even when there are no trust markers in the arm.
        if found.is_empty()
            && (self.macros.is_empty()
                || !stream
                    .clone()
                    .into_iter()
                    .any(|t| matches!(t, TokenTree::Ident(i) if i == "fn")))
        {
            self.used(stream);
            return;
        }
        if let Some(body) = macros::read(stream.clone()) {
            self.body(&body);
            return;
        }
        // Verus' `invariant => name => { statements }` and the like.
        self.walk(stream);
    }

    /// Macros that are used in tokens which nobody parses.
    fn used(&mut self, stream: TokenStream) {
        let trees: Vec<_> = stream.into_iter().collect();
        for (i, t) in trees.iter().enumerate() {
            match t {
                TokenTree::Group(g) => self.used(g.stream()),
                TokenTree::Ident(name) if matches!(trees.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!') =>
                {
                    self.note_use(name.to_string());
                }
                _ => {}
            }
        }
    }

    fn note_use(&mut self, name: String) {
        self.out.uses.push((
            name,
            self.macros.last().cloned().unwrap_or_default(),
            self.cfg.clone(),
        ));
    }

    fn walk(&mut self, stream: TokenStream) {
        self.out.walked += 1;
        let trees: Vec<_> = stream.into_iter().collect();
        if mentions(trees.iter().cloned().collect(), &|w| w == "cfg") {
            let span = trees.first().map_or(Span::call_site(), TokenTree::span);
            self.error(span, "cfg in a macro that cannot be parsed");
        }
        let mut i = 0;
        while i < trees.len() {
            let next = trees.get(i + 1);
            match (&trees[i], next) {
                (TokenTree::Ident(word), Some(TokenTree::Group(g)))
                    if *word == "unsafe" && g.delimiter() == Delimiter::Brace =>
                {
                    let row = self.row("unsafe-block", word.span(), &g.stream());
                    self.blocks.push(row);
                    match macros::read(g.stream()) {
                        Some(body) => self.body(&body),
                        None => {
                            self.op("unparsed", "", vec![]);
                            self.walk(g.stream());
                        }
                    }
                    self.blocks.pop();
                    i += 1;
                }
                (TokenTree::Ident(word), Some(TokenTree::Group(g)))
                    if *word == "unsafe" && g.delimiter() == Delimiter::Parenthesis =>
                {
                    self.account(word.span(), "attribute");
                }
                (TokenTree::Ident(word), Some(TokenTree::Punct(p)))
                    if p.as_char() == '!' && ASM.contains(&word.to_string().as_str()) =>
                {
                    let Some(TokenTree::Group(g)) = trees.get(i + 2) else {
                        break;
                    };
                    self.assembly(&word.to_string(), word.span(), g.stream());
                    i += 2;
                }
                (TokenTree::Group(g), _) => self.unknown(g.stream()),
                _ => {}
            }
            i += 1;
        }
    }

    fn assembly(&mut self, name: &str, span: Span, stream: TokenStream) {
        let kind = match name {
            "asm" => "asm",
            "naked_asm" => "naked-asm",
            _ => "global-asm",
        };
        self.account(span, kind);
        let mut text = String::new();
        literals(stream.clone(), &mut text);
        let files: Vec<_> = text
            .lines()
            .filter(|l| l.ends_with(".S\""))
            .map(|l| l.trim_matches('"').to_owned())
            .collect();
        let words: Vec<_> = text
            .split(|c: char| c.is_whitespace() || "\",;\\".contains(c))
            .filter(|w| !w.is_empty())
            .collect();
        for pair in words
            .windows(2)
            .filter(|w| matches!(w[0].trim_start_matches('n'), ".globl" | ".global" | ".weak"))
        {
            self.out.symbols.push(pair[1].to_owned());
        }
        let code = |word: &str| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|w| w == word)
        };
        let detail = if !files.is_empty() {
            files.join(" ")
        } else if code("syscall") || code("svc") {
            "syscall".into()
        } else {
            String::new()
        };
        self.op("asm", detail.clone(), vec![]);
        let row = self.row(kind, span, &stream);
        self.out.rows[row].ops.push(Op {
            what: "asm",
            name: detail,
            on: vec![],
        });
        self.used(stream);
    }

    fn deref_places(&mut self, e: &Expr) {
        match e {
            Expr::Field(f) => self.deref_places(&f.base),
            Expr::Index(i) => self.deref_places(&i.expr),
            Expr::Paren(p) => self.deref_places(&p.expr),
            Expr::Group(p) => self.deref_places(&p.expr),
            Expr::Unary(u) => {
                self.places.insert(place(u.span()));
            }
            _ => {}
        }
    }

    fn type_item(&mut self, attrs: &[Attribute], whole: TokenStream) {
        let text = squeeze(&documentation(attrs).join(" "));
        self.marks(attrs, &whole, &text);
    }
}

fn marked(text: &str) -> Option<String> {
    let at = text.to_ascii_lowercase().find("safety:")?;
    Some(squeeze(&text[at + 7..])).filter(|t| !t.is_empty())
}

impl<'ast> Visit<'ast> for Scan<'_> {
    fn visit_attribute(&mut self, a: &'ast Attribute) {
        let mut found = BTreeMap::new();
        markers(a.to_token_stream(), &mut found);
        for (at, _) in found.into_iter().filter(|(_, name)| name == "unsafe") {
            self.seen.insert(at, "attribute");
        }
    }

    fn visit_item(&mut self, item: &'ast Item) {
        macro_rules! attrs {
            ($($kind:ident)*) => { match item { $(Item::$kind(x) => &x.attrs[..],)* _ => &[] } };
        }
        let attrs = attrs!(Const Enum ExternCrate Fn ForeignMod Impl Macro Mod Static Struct Trait TraitAlias Type Union Use
            BroadcastGroup AssumeSpecification);
        self.scoped(attrs, |s| {
            let name = match item {
                Item::Struct(x) => Some(&x.ident),
                Item::Enum(x) => Some(&x.ident),
                Item::Union(x) => Some(&x.ident),
                Item::Type(x) => Some(&x.ident),
                Item::Const(x) => Some(&x.ident),
                Item::Static(x) => Some(&x.ident),
                _ => None,
            };
            if let Some(name) = name {
                s.inside(name.to_string(), |s| {
                    s.type_item(attrs, item.to_token_stream());
                    visit::visit_item(s, item);
                });
            } else {
                visit::visit_item(s, item);
            }
        });
    }

    fn visit_item_fn(&mut self, f: &'ast verus_syn::ItemFn) {
        f.attrs.iter().for_each(|a| self.visit_attribute(a));
        self.function(&f.attrs, &f.sig, Some(&f.block), f.to_token_stream());
    }

    fn visit_impl_item(&mut self, item: &'ast verus_syn::ImplItem) {
        use verus_syn::ImplItem as I;
        let attrs: &[Attribute] = match item {
            I::Const(x) => &x.attrs,
            I::Fn(x) => &x.attrs,
            I::Type(x) => &x.attrs,
            I::Macro(x) => &x.attrs,
            _ => &[],
        };
        self.scoped(attrs, |s| visit::visit_impl_item(s, item));
    }

    fn visit_impl_item_fn(&mut self, f: &'ast verus_syn::ImplItemFn) {
        f.attrs.iter().for_each(|a| self.visit_attribute(a));
        self.function(&f.attrs, &f.sig, Some(&f.block), f.to_token_stream());
    }

    fn visit_trait_item(&mut self, item: &'ast verus_syn::TraitItem) {
        use verus_syn::TraitItem as T;
        let attrs: &[Attribute] = match item {
            T::Const(x) => &x.attrs,
            T::Fn(x) => &x.attrs,
            T::Type(x) => &x.attrs,
            T::Macro(x) => &x.attrs,
            _ => &[],
        };
        self.scoped(attrs, |s| visit::visit_trait_item(s, item));
    }

    fn visit_trait_item_fn(&mut self, f: &'ast verus_syn::TraitItemFn) {
        f.attrs.iter().for_each(|a| self.visit_attribute(a));
        self.function(&f.attrs, &f.sig, f.default.as_ref(), f.to_token_stream());
    }

    fn visit_item_struct(&mut self, item: &'ast verus_syn::ItemStruct) {
        let fields = item
            .fields
            .iter()
            .filter_map(|field| {
                let name = field.ident.as_ref()?.to_string();
                let ty = if field
                    .attrs
                    .iter()
                    .any(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
                {
                    String::new()
                } else {
                    squeeze(&field.ty.to_token_stream().to_string())
                };
                Some((name, ty))
            })
            .collect();
        self.out.named_types.push((item.ident.to_string(), fields));
        visit::visit_item_struct(self, item);
    }

    fn visit_item_type(&mut self, item: &'ast verus_syn::ItemType) {
        self.out.named_types.push((item.ident.to_string(), vec![]));
        visit::visit_item_type(self, item);
    }

    fn visit_item_impl(&mut self, i: &'ast verus_syn::ItemImpl) {
        let mut name = type_name(&i.self_ty);
        if let Some(t) = &i.trait_ {
            let of =
                t.1.segments
                    .last()
                    .map(|s| s.ident.to_string())
                    .unwrap_or_default();
            name = format!("<{name} as {of}>");
        }
        self.inside(name, |s| {
            if let Some(token) = &i.unsafety {
                s.row("unsafe-impl", token.span, &i.to_token_stream());
            }
            s.marks(&i.attrs, &i.to_token_stream(), "");
            visit::visit_item_impl(s, i);
        });
    }

    fn visit_item_trait(&mut self, i: &'ast verus_syn::ItemTrait) {
        self.inside(i.ident.to_string(), |s| {
            if let Some(token) = &i.unsafety {
                let row = s.row("unsafe-trait", token.span, &i.to_token_stream());
                if let Some(text) = documented(&i.attrs) {
                    s.out.rows[row].condition = text;
                    s.out.rows[row].source = "Safety section";
                }
            }
            s.marks(&i.attrs, &i.to_token_stream(), "");
            visit::visit_item_trait(s, i);
        });
    }

    fn visit_item_foreign_mod(&mut self, i: &'ast verus_syn::ItemForeignMod) {
        let mut names = vec![];
        for item in &i.items {
            use verus_syn::ForeignItem as F;
            let (item, safe) = declaration(item);
            match &item {
                F::Fn(f) => {
                    let link = f.attrs.iter().find_map(|a| {
                        let mut text = String::new();
                        a.meta
                            .to_token_stream()
                            .to_string()
                            .contains("link_name")
                            .then(|| literals(a.to_token_stream(), &mut text));
                        text.lines().next().map(|l| l.trim_matches('"').to_owned())
                    });
                    let name = f.sig.ident.to_string();
                    let symbol = link.unwrap_or_else(|| name.clone());
                    names.push(symbol.clone());
                    if let Some(token) = &f.sig.unsafety {
                        self.account(token.span, "foreign fn");
                    }
                    self.scoped(&f.attrs, |s| {
                        s.out.functions.push(Function {
                            path: [s.path.as_slice(), std::slice::from_ref(&name)].concat().join("::"),
                            name,
                            unsafe_: !safe,
                            exported: false,
                            symbol,
                            verus: s.verus,
                            ghost: false,
                            trusted: false,
                            requires: false,
                            raw: matches!(&f.sig.output, verus_syn::ReturnType::Type(_, _, _, ty) if depth(ty) > 0),
                            plain: false,
                            condition: String::new(),
                            digest: String::new(),
                            contract: String::new(),
                            cfg: s.cfg.clone(),
                            erased: vec![],
                            parameters: vec![],
                            mentions: vec![],
                            types: types(&f.sig),
                            from: place(f.sig.fn_token.span),
                            block: [(0, 0); 2],
                        });
                    });
                }
                F::Static(x) => {
                    names.push(x.ident.to_string());
                    if matches!(x.mutability, verus_syn::StaticMutability::Mut(_)) {
                        self.out.statics.push(x.ident.to_string());
                    } else {
                        self.out.externs.push(x.ident.to_string());
                    }
                }
                _ => self.error(item.span(), "a declaration that cannot be read"),
            }
        }
        if let Some(token) = &i.unsafety {
            let row = self.row("unsafe-extern", token.span, &i.to_token_stream());
            for name in names {
                self.out.rows[row].ops.push(Op {
                    what: "declares",
                    name: name.replace(DOLLAR, "$"),
                    on: vec![],
                });
            }
        }
        visit::visit_item_foreign_mod(self, i);
    }

    fn visit_item_mod(&mut self, m: &'ast verus_syn::ItemMod) {
        let name = m.ident.to_string();
        if m.content.is_none() {
            let path = m.attrs.iter().find(|a| a.path().is_ident("path")).map(|a| {
                let mut text = String::new();
                literals(a.to_token_stream(), &mut text);
                text.trim().trim_matches('"').to_owned()
            });
            self.out.modules.push((
                name.clone(),
                path.unwrap_or_default(),
                self.modules.clone(),
                self.cfg.clone(),
            ));
        }
        self.modules.push(name.clone());
        self.inside(name, |s| visit::visit_item_mod(s, m));
        self.modules.pop();
    }

    fn visit_item_static(&mut self, i: &'ast verus_syn::ItemStatic) {
        self.out
            .symbols
            .extend(symbols(&i.attrs, &i.ident.to_string()));
        if matches!(i.mutability, verus_syn::StaticMutability::Mut(_)) {
            self.out.statics.push(i.ident.to_string());
        }
        visit::visit_item_static(self, i);
    }

    fn visit_item_union(&mut self, i: &'ast verus_syn::ItemUnion) {
        let names = i
            .fields
            .named
            .iter()
            .filter_map(|f| f.ident.as_ref())
            .map(ToString::to_string);
        self.out.unions.extend(names);
        visit::visit_item_union(self, i);
    }

    fn visit_field(&mut self, f: &'ast verus_syn::Field) {
        if let Some(name) = &f.ident {
            self.out.fields.push((name.to_string(), depth(&f.ty) > 0));
        }
        self.scoped(&f.attrs, |s| visit::visit_field(s, f));
    }

    fn visit_item_use(&mut self, i: &'ast verus_syn::ItemUse) {
        imports(&i.tree, String::new(), &mut self.out.imports);
        visit::visit_item_use(self, i);
    }

    fn visit_type_bare_fn(&mut self, t: &'ast verus_syn::TypeBareFn) {
        if let Some(token) = &t.unsafety {
            self.account(token.span, "function type");
        }
        visit::visit_type_bare_fn(self, t);
    }

    fn visit_assume_specification(&mut self, i: &'ast verus_syn::AssumeSpecification) {
        self.account(i.assume_specification.span(), "assume-specification");
        let row = self.row(
            "assume-specification",
            i.assume_specification.span(),
            &i.to_token_stream(),
        );
        self.out.rows[row].condition = squeeze(&i.to_token_stream().to_string());
        self.out.rows[row].source = "contract";
        visit::visit_assume_specification(self, i);
    }

    fn visit_assume(&mut self, i: &'ast verus_syn::Assume) {
        self.account(i.assume_token.span, "assume");
        self.row("assume", i.assume_token.span, &i.to_token_stream());
        visit::visit_assume(self, i);
    }

    fn visit_block(&mut self, b: &'ast Block) {
        self.scopes.enter();
        visit::visit_block(self, b);
        self.scopes.leave();
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        let old = std::mem::replace(&mut self.statement, place(stmt.span()).0);
        let mut attrs = vec![];
        match stmt {
            Stmt::Local(l) => attrs.extend(&l.attrs),
            Stmt::Macro(m) => attrs.extend(&m.attrs),
            Stmt::Expr(e, _) => leading(e, &mut attrs),
            Stmt::Item(_) => {}
        }
        self.scoped(attrs, |s| visit::visit_stmt(s, stmt));
        self.statement = old;
    }

    fn visit_local(&mut self, l: &'ast verus_syn::Local) {
        visit::visit_local(self, l);
        let new = l
            .init
            .as_ref()
            .map_or(value(Kind::Unknown, ""), |i| self.scopes.of(&i.expr));
        self.scopes.bind(&l.pat, new);
    }

    fn visit_pat_ident(&mut self, p: &'ast verus_syn::PatIdent) {
        self.scopes.forget(&verus_syn::Pat::Ident(p.clone()));
        visit::visit_pat_ident(self, p);
    }

    fn visit_arm(&mut self, arm: &'ast verus_syn::Arm) {
        self.scopes.enter();
        self.scoped(&arm.attrs, |s| visit::visit_arm(s, arm));
        self.scopes.leave();
    }

    fn visit_field_value(&mut self, f: &'ast verus_syn::FieldValue) {
        self.scoped(&f.attrs, |s| visit::visit_field_value(s, f));
    }

    fn visit_variant(&mut self, v: &'ast verus_syn::Variant) {
        self.scoped(&v.attrs, |s| visit::visit_variant(s, v));
    }

    fn visit_expr(&mut self, e: &'ast Expr) {
        self.scoped(attributes(e), |s| visit::visit_expr(s, e));
    }

    fn visit_expr_closure(&mut self, c: &'ast verus_syn::ExprClosure) {
        self.scopes.enter();
        visit::visit_expr_closure(self, c);
        self.scopes.leave();
    }

    fn visit_expr_unsafe(&mut self, u: &'ast verus_syn::ExprUnsafe) {
        let row = self.row("unsafe-block", u.unsafe_token.span, &u.to_token_stream());
        self.blocks.push(row);
        visit::visit_expr_unsafe(self, u);
        self.blocks.pop();
    }

    fn visit_expr_raw_addr(&mut self, r: &'ast verus_syn::ExprRawAddr) {
        self.deref_places(&r.expr);
        visit::visit_expr_raw_addr(self, r);
    }

    fn visit_expr_unary(&mut self, u: &'ast verus_syn::ExprUnary) {
        if matches!(u.op, UnOp::Deref(_)) {
            let on = self.scopes.of(&u.expr);
            if !matches!(on.kind, Kind::Reference | Kind::Callable) {
                let what = if self.places.contains(&place(u.span())) {
                    "place"
                } else {
                    "deref"
                };
                self.op(what, "", vec![on]);
            }
        }
        visit::visit_expr_unary(self, u);
    }

    fn visit_expr_assign(&mut self, a: &'ast verus_syn::ExprAssign) {
        visit::visit_expr_assign(self, a);
        self.scopes.assign(&a.left, &a.right);
    }

    fn visit_expr_call(&mut self, c: &'ast verus_syn::ExprCall) {
        if let Expr::Path(p) = &*c.func {
            let name = squeeze(&p.path.to_token_stream().to_string()).replace(' ', "");
            let bare = name.split("::<").next().unwrap_or(&name).to_owned();
            let name = if name.contains(">::") { name } else { bare };
            if name == "admit" || name.ends_with("::admit") {
                let span = p.path.segments.last().unwrap().ident.span();
                self.account(span, "admit");
                self.row("admit", span, &c.to_token_stream());
            }
            if matches!(p.path.get_ident(), Some(i) if self.scopes.contains(&i.to_string())) {
                self.op("pointer call", "", vec![self.scopes.of(&c.func)]);
            } else {
                self.op(
                    "call",
                    name,
                    c.args.iter().map(|a| self.scopes.of(a)).collect(),
                );
            }
        } else {
            self.op("pointer call", "", vec![self.scopes.of(&c.func)]);
        }
        visit::visit_expr_call(self, c);
    }

    fn visit_expr_method_call(&mut self, m: &'ast verus_syn::ExprMethodCall) {
        let on = [&*m.receiver]
            .into_iter()
            .chain(m.args.iter())
            .map(|a| self.scopes.of(a))
            .collect();
        self.op("method", m.method.to_string(), on);
        visit::visit_expr_method_call(self, m);
    }

    fn visit_expr_path(&mut self, p: &'ast verus_syn::ExprPath) {
        if let Some(last) = p.path.segments.last() {
            let name = last.ident.to_string();
            if name.starts_with("assume_new") {
                let owner = p
                    .path
                    .segments
                    .iter()
                    .rev()
                    .nth(1)
                    .map(|s| s.ident.to_string())
                    .unwrap_or_default();
                let kind = match owner.as_str() {
                    "Tracked" => "tracked-assume-new",
                    "Ghost" => "ghost-assume-new",
                    _ => "assume-new",
                };
                self.account(last.ident.span(), kind);
                self.row(kind, last.ident.span(), &p.to_token_stream());
            }
            self.op("name", name, vec![]);
        }
        visit::visit_expr_path(self, p);
    }

    fn visit_expr_field(&mut self, f: &'ast verus_syn::ExprField) {
        if let verus_syn::Member::Named(name) = &f.member {
            self.op("member", name.to_string(), vec![]);
        }
        visit::visit_expr_field(self, f);
    }

    fn visit_item_macro(&mut self, m: &'ast verus_syn::ItemMacro) {
        m.attrs.iter().for_each(|a| self.visit_attribute(a));
        if !m.mac.path.is_ident("macro_rules") {
            self.visit_macro(&m.mac);
            return;
        }
        let name = m
            .ident
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        let Some(arms) = macros::arms(m.mac.tokens.clone()) else {
            self.error(m.mac.path.span(), "macro_rules that cannot be parsed");
            return;
        };
        self.out.macros.push(name.clone());
        self.macros.push(name.clone());
        self.inside(format!("{name}!"), |s| {
            for arm in arms {
                let mut found = BTreeMap::new();
                markers(arm.matcher, &mut found);
                s.seen
                    .extend(found.into_keys().map(|at| (at, "macro matcher")));
                let old = s.scopes.hide();
                s.unknown(arm.body);
                s.scopes = old;
            }
        });
        self.macros.pop();
    }

    fn visit_macro(&mut self, m: &'ast verus_syn::Macro) {
        let last = m.path.segments.last().unwrap().ident.clone();
        let name = last.to_string();
        self.note_use(name.clone());
        match name.as_str() {
            "verus" | "verus_" => match m.parse_body::<verus_syn::File>() {
                Ok(file) => {
                    let old = std::mem::replace(&mut self.verus, true);
                    self.body(&Body::Items(Box::new(file)));
                    self.verus = old;
                }
                Err(e) => self.error(e.span(), &format!("in verus!: {e}")),
            },
            name if ASM.contains(&name) => self.assembly(name, last.span(), m.tokens.clone()),
            "include" => {
                let mut text = String::new();
                literals(m.tokens.clone(), &mut text);
                self.out
                    .includes
                    .push((text.trim().trim_matches('"').to_owned(), self.cfg.clone()));
            }
            "stringify" => {
                let mut found = BTreeMap::new();
                markers(m.tokens.clone(), &mut found);
                self.seen.extend(found.into_keys().map(|at| (at, "text")));
            }
            "addr_of" | "addr_of_mut" => match m.parse_body::<Expr>() {
                Ok(e) => {
                    self.deref_places(&e);
                    self.visit_expr(&e);
                }
                Err(e) => self.error(e.span(), &e.to_string()),
            },
            _ => {
                if self.blocks.is_empty() {
                    self.unknown(m.tokens.clone());
                } else if let Some(body) = macros::read(m.tokens.clone()) {
                    // The arguments may contain operations of the block.
                    self.op("macro", name, vec![]);
                    self.body(&body);
                } else {
                    self.op("macro", name, vec![]);
                    self.unknown(m.tokens.clone());
                }
            }
        }
    }
}

impl Found {
    pub fn json(&self, path: &str) -> String {
        let shown = |v: &Value| {
            let kind = match v.kind {
                Kind::Raw => "raw",
                Kind::Reference => "ref",
                Kind::Function => "fn",
                Kind::Callable => "safe",
                Kind::Unknown => "",
            };
            format!("[{},{},{}]", json::text(kind), json::text(&v.from), v.moved)
        };
        let op = |o: &Op| {
            format!(
                "[{},{},{}]",
                json::text(o.what),
                json::text(&o.name),
                json::list(&o.on, shown)
            )
        };
        let index = |i: Option<usize>| i.map_or("null".into(), |i| i.to_string());
        let rows = json::list(&self.rows, |r| {
            format!(
                "{{\"kind\":{},\"line\":{},\"column\":{},\"path\":{},\"cfg\":{},\"function\":{},\"inside\":{},\"macro\":{},\
                 \"verus\":{},\"digest\":{},\"condition\":{},\"source\":{},\"ops\":{}}}",
                json::text(r.kind),
                r.at.0,
                r.at.1 + 1,
                json::text(&r.path),
                json::texts(&r.cfg),
                index(r.function),
                index(r.inside),
                json::text(&r.macro_),
                r.verus,
                json::text(&r.digest),
                json::text(&r.condition),
                json::text(r.source),
                json::list(&r.ops, op)
            )
        });
        let functions = json::list(&self.functions, |f| {
            format!(
                "{{\"path\":{},\"name\":{},\"unsafe\":{},\"exported\":{},\"symbol\":{},\"verus\":{},\"ghost\":{},\
                 \"trusted\":{},\"requires\":{},\"raw\":{},\"plain\":{},\"condition\":{},\"digest\":{},\"contract\":{},\"cfg\":{},\"mentions\":{},\"types\":{},\"parameters\":{},\"erased\":{},\"place\":[{},{},{},{},{},{}]}}",
                json::text(&f.path),
                json::text(&f.name),
                f.unsafe_,
                f.exported,
                json::text(&f.symbol),
                f.verus,
                f.ghost,
                f.trusted,
                f.requires,
                f.raw,
                f.plain,
                json::text(&f.condition),
                json::text(&f.digest),
                json::text(&f.contract),
                json::texts(&f.cfg),
                json::texts(&f.mentions),
                json::texts(&f.types),
                json::list(&f.parameters, |(name, ty)| format!(
                    "[{},{}]",
                    json::text(name),
                    json::text(ty)
                )),
                json::list(&f.erased, |[a, b]| format!(
                    "[{},{},{},{}]",
                    a.0, a.1, b.0, b.1
                )),
                f.from.0,
                f.from.1,
                f.block[0].0,
                f.block[0].1,
                f.block[1].0,
                f.block[1].1
            )
        });
        let modules = json::list(&self.modules, |(name, path, around, cfg)| {
            format!(
                "[{},{},{},{}]",
                json::text(name),
                json::text(path),
                json::texts(around),
                json::texts(cfg)
            )
        });
        let pair = |(name, cfg): &(String, Vec<String>)| {
            format!("[{},{}]", json::text(name), json::texts(cfg))
        };
        let keywords = self
            .keywords
            .iter()
            .map(|(k, n)| format!("{}:{n}", json::text(k)))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"file\":{},\"cfg\":{},\"rows\":{rows},\"functions\":{functions},\"modules\":{modules},\"includes\":{},\
             \"statics\":{},\"externs\":{},\"unions\":{},\"fields\":{},\"named_types\":{},\"uses\":{},\"symbols\":{},\"macros\":{},\"imports\":{},\"keywords\":{{{keywords}}},\"walked\":{}}}",
            json::text(path),
            json::texts(&self.cfg),
            json::list(&self.includes, pair),
            json::texts(&self.statics),
            json::texts(&self.externs),
            json::texts(&self.unions),
            json::list(&self.fields, |(n, raw)| format!(
                "[{},{raw}]",
                json::text(n)
            )),
            json::list(&self.named_types, |(name, fields)| format!(
                "[{},{}]",
                json::text(name),
                json::list(fields, |(field, ty)| format!(
                    "[{},{}]",
                    json::text(field),
                    json::text(ty)
                ))
            )),
            json::list(&self.uses, |(n, m, c)| format!(
                "[{},{},{}]",
                json::text(n),
                json::text(m),
                json::texts(c)
            )),
            json::texts(&self.symbols),
            json::texts(&self.macros),
            json::list(&self.imports, |(a, b)| format!(
                "[{},{}]",
                json::text(a),
                json::text(b)
            )),
            self.walked
        )
    }
}
