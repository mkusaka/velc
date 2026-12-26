//! Where a pointer comes from, as far as one function shows it.
//!
//! This is no type inference. A value whose declaration is not visible stays
//! unknown, and `ledger.py` says so.
use std::collections::HashMap;
use verus_syn::{Expr, ExprMacro, FnArg, FnArgKind, Pat, Type, UnOp};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Raw,
    Reference,
    /// A pointer to an unsafe function.
    Function,
    /// A closure or a pointer to a safe function.
    Callable,
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Value {
    pub kind: Kind,
    /// Pointers to pointers have a depth above one.
    pub depth: usize,
    /// `c` a pointer parameter of an exported function, `param` one of an
    /// internal function, `local` memory of this function, `buffer` a slice or
    /// array, `reference`, `loaded` read through a pointer, `null`, `static`,
    /// `field:NAME`, `call:NAME` or empty.
    pub from: String,
    /// An offset was added.
    pub moved: bool,
}

pub fn value(kind: Kind, from: &str) -> Value {
    Value {
        kind,
        depth: usize::from(kind == Kind::Raw),
        from: from.into(),
        moved: false,
    }
}

#[derive(Default)]
pub struct Scopes(Vec<HashMap<String, Value>>);

const MOVES: [&str; 9] = [
    "add",
    "sub",
    "offset",
    "byte_add",
    "byte_sub",
    "byte_offset",
    "wrapping_add",
    "wrapping_sub",
    "wrapping_offset",
];
const KEEPS: [&str; 4] = ["cast", "cast_mut", "cast_const", "with_addr"];

pub fn depth(ty: &Type) -> usize {
    match ty {
        Type::Ptr(p) => 1 + depth(&p.elem),
        Type::Paren(p) => depth(&p.elem),
        Type::Group(p) => depth(&p.elem),
        _ => 0,
    }
}

fn of_type(ty: &Type, from: &str) -> Value {
    match ty {
        Type::Ptr(_) => Value {
            depth: depth(ty),
            ..value(Kind::Raw, from)
        },
        Type::Reference(_) => value(Kind::Reference, "reference"),
        Type::BareFn(f) if f.unsafety.is_some() => value(Kind::Function, from),
        Type::BareFn(_) => value(Kind::Callable, from),
        Type::Paren(p) => of_type(&p.elem, from),
        _ => value(Kind::Unknown, ""),
    }
}

fn names(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Ident(p) => {
            out.push(p.ident.to_string());
            if let Some((_, inner)) = &p.subpat {
                names(inner, out);
            }
        }
        Pat::Type(p) => names(&p.pat, out),
        Pat::Paren(p) => names(&p.pat, out),
        Pat::Reference(p) => names(&p.pat, out),
        Pat::Tuple(p) => p.elems.iter().for_each(|p| names(p, out)),
        Pat::TupleStruct(p) => p.elems.iter().for_each(|p| names(p, out)),
        Pat::Slice(p) => p.elems.iter().for_each(|p| names(p, out)),
        Pat::Struct(p) => p.fields.iter().for_each(|f| names(&f.pat, out)),
        Pat::Or(p) => p.cases.iter().for_each(|p| names(p, out)),
        _ => {}
    }
}

impl Scopes {
    pub fn enter(&mut self) {
        self.0.push(HashMap::new());
    }
    pub fn leave(&mut self) {
        self.0.pop();
    }
    /// A function sees none of the variables around it.
    pub fn hide(&mut self) -> Self {
        std::mem::take(self)
    }

    fn set(&mut self, name: String, value: Value) {
        if self.0.is_empty() {
            self.enter();
        }
        self.0.last_mut().unwrap().insert(name, value);
    }
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().rev().find_map(|scope| scope.get(name))
    }

    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn parameters<'a>(&mut self, inputs: impl Iterator<Item = &'a FnArg>, exported: bool) {
        for arg in inputs {
            if let FnArgKind::Typed(p) = &arg.kind {
                self.bind(&p.pat, of_type(&p.ty, if exported { "c" } else { "param" }));
            }
        }
    }

    pub fn bind(&mut self, pat: &Pat, value_: Value) {
        match pat {
            Pat::Ident(p) if p.subpat.is_none() => self.set(p.ident.to_string(), value_),
            Pat::Type(p) => {
                let typed = of_type(&p.ty, "");
                let known = match typed.kind {
                    Kind::Unknown => value_,
                    _ if value_.from.is_empty() => typed,
                    _ => Value {
                        from: value_.from,
                        moved: value_.moved,
                        ..typed
                    },
                };
                self.bind(&p.pat, known);
            }
            _ => self.forget(pat),
        }
    }

    pub fn forget(&mut self, pat: &Pat) {
        let mut all = vec![];
        names(pat, &mut all);
        for name in all {
            self.set(name, value(Kind::Unknown, ""));
        }
    }

    /// After `name = new` the variable has either origin.
    pub fn assign(&mut self, left: &Expr, right: &Expr) {
        let Expr::Path(p) = left else { return };
        let Some(name) = p.path.get_ident().map(ToString::to_string) else {
            return;
        };
        let new = self.of(right);
        for scope in self.0.iter_mut().rev() {
            if let Some(old) = scope.get_mut(&name) {
                if old.from != new.from {
                    old.from = if old.from.is_empty() && old.kind == Kind::Unknown {
                        new.from.clone()
                    } else {
                        String::new()
                    };
                }
                if old.kind == Kind::Unknown {
                    *old = Value {
                        from: old.from.clone(),
                        ..new
                    };
                } else {
                    old.moved |= new.moved;
                }
                return;
            }
        }
    }

    /// The place `e` in `&raw e`.
    fn address(&self, e: &Expr) -> Value {
        match e {
            Expr::Field(f) => self.address(&f.base),
            Expr::Index(i) => Value {
                moved: true,
                ..self.address(&i.expr)
            },
            Expr::Paren(p) => self.address(&p.expr),
            Expr::Group(p) => self.address(&p.expr),
            Expr::Unary(u) if matches!(u.op, UnOp::Deref(_)) => Value {
                depth: 1,
                kind: Kind::Raw,
                ..self.of(&u.expr)
            },
            Expr::Path(p) => match p.path.get_ident() {
                Some(name)
                    if self
                        .get(&name.to_string())
                        .is_some_and(|v| v.kind == Kind::Reference) =>
                {
                    value(Kind::Raw, "reference")
                }
                Some(name) if self.get(&name.to_string()).is_some() => value(Kind::Raw, "local"),
                Some(name) if name == "self" => value(Kind::Raw, "reference"),
                _ => value(Kind::Raw, "static"),
            },
            _ => value(Kind::Raw, ""),
        }
    }

    pub fn of_address_macro(&self, m: &ExprMacro) -> Option<Value> {
        let name = m.mac.path.segments.last()?.ident.to_string();
        if name != "addr_of" && name != "addr_of_mut" {
            return None;
        }
        Some(self.address(&m.mac.parse_body::<Expr>().ok()?))
    }

    pub fn of(&self, e: &Expr) -> Value {
        match e {
            Expr::Path(p) => match p.path.get_ident() {
                Some(name) => self
                    .get(&name.to_string())
                    .cloned()
                    .unwrap_or(value(Kind::Unknown, "")),
                None => value(Kind::Unknown, ""),
            },
            Expr::Paren(p) => self.of(&p.expr),
            Expr::Group(p) => self.of(&p.expr),
            Expr::Closure(_) => value(Kind::Callable, "local"),
            Expr::Reference(_) => value(Kind::Reference, "reference"),
            Expr::RawAddr(r) => self.address(&r.expr),
            Expr::Macro(m) => self.of_address_macro(m).unwrap_or(value(Kind::Unknown, "")),
            Expr::Cast(c) if depth(&c.ty) > 0 => Value {
                kind: Kind::Raw,
                depth: depth(&c.ty),
                ..self.of(&c.expr)
            },
            Expr::Unsafe(u) => match u.block.stmts.as_slice() {
                [verus_syn::Stmt::Expr(e, None)] => self.of(e),
                _ => value(Kind::Unknown, ""),
            },
            Expr::Unary(u) if matches!(u.op, UnOp::Deref(_)) => {
                let inner = self.of(&u.expr);
                if inner.kind == Kind::Raw && inner.depth > 1 {
                    Value {
                        depth: inner.depth - 1,
                        ..value(Kind::Raw, "loaded")
                    }
                } else {
                    value(Kind::Unknown, "loaded")
                }
            }
            Expr::Field(f) => match &f.member {
                verus_syn::Member::Named(name) => value(Kind::Unknown, &format!("field:{name}")),
                _ => value(Kind::Unknown, ""),
            },
            Expr::MethodCall(m) => {
                let method = m.method.to_string();
                let on = self.of(&m.receiver);
                if on.kind == Kind::Raw
                    || on.from.starts_with("field:")
                    || on.from.starts_with("call:")
                {
                    if MOVES.contains(&method.as_str()) {
                        return Value {
                            moved: true,
                            kind: Kind::Raw,
                            ..on
                        };
                    }
                    if KEEPS.contains(&method.as_str()) {
                        return Value {
                            kind: Kind::Raw,
                            ..on
                        };
                    }
                    if on.kind == Kind::Raw && method.starts_with("read") {
                        return if on.depth > 1 {
                            Value {
                                depth: on.depth - 1,
                                ..value(Kind::Raw, "loaded")
                            }
                        } else {
                            value(Kind::Unknown, "loaded")
                        };
                    }
                }
                match method.as_str() {
                    "as_ptr" | "as_mut_ptr" | "as_mut_ptr_range" | "as_ptr_range" => {
                        value(Kind::Raw, "buffer")
                    }
                    name if MOVES.contains(&name) || KEEPS.contains(&name) => Value {
                        from: String::new(),
                        ..on
                    },
                    name => value(Kind::Unknown, &format!("call:{name}")),
                }
            }
            Expr::Call(c) => match &*c.func {
                Expr::Path(p) => {
                    let name = p
                        .path
                        .segments
                        .last()
                        .map(|s| s.ident.to_string())
                        .unwrap_or_default();
                    match name.as_str() {
                        "null" | "null_mut" => value(Kind::Raw, "null"),
                        "from_ref" | "from_mut" => value(Kind::Raw, "reference"),
                        _ => value(Kind::Unknown, &format!("call:{name}")),
                    }
                }
                _ => value(Kind::Unknown, ""),
            },
            _ => value(Kind::Unknown, ""),
        }
    }
}
