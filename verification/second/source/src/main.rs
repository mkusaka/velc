//! Export executable Rust from the original source. Only recognized proof syntax is erased.
mod erase;

use quote::quote;
use std::{env, fs, process::ExitCode};
use verus_syn::{Attribute, File, Item, ItemFn, ReturnType};

fn item_name(item: &Item) -> Option<&verus_syn::Ident> {
    match item {
        Item::Fn(f) => Some(&f.sig.ident),
        Item::Const(c) => Some(&c.ident),
        Item::Struct(s) => Some(&s.ident),
        _ => None,
    }
}

fn render_item(source: &str, item: Item, verus: bool, prusti: bool) -> Result<String, String> {
    if verus && prusti {
        return Err("the Prusti input must be ordinary Rust with Prusti annotations".into());
    }
    match item {
        Item::Fn(fun) => render(source, fun, verus, prusti),
        Item::Const(ref c)
            if c.attrs.is_empty()
                && c.ensures.is_none()
                && matches!(c.mode, verus_syn::FnMode::Default) =>
        {
            Ok(format!("{}\n", quote!(#item)))
        }
        Item::Struct(ref s)
            if matches!(s.mode, verus_syn::DataMode::Default)
                && s.attrs.iter().all(|a| a.path().is_ident("derive")) =>
        {
            Ok(format!("{}\n", quote!(#item)))
        }
        _ => Err("unsupported context item".into()),
    }
}

fn leaf_attrs(attrs: &[Attribute], prusti: bool) -> bool {
    attrs.iter().all(|a| {
        let path = a.path();
        ["doc", "inline", "allow"]
            .iter()
            .any(|name| path.is_ident(name))
            || (prusti
                && path.leading_colon.is_none()
                && path.segments.len() == 2
                && path.segments[0].ident == "prusti_contracts"
                && matches!(
                    path.segments[1].ident.to_string().as_str(),
                    "requires" | "ensures"
                ))
    })
}

fn render(source: &str, mut fun: ItemFn, verus: bool, prusti: bool) -> Result<String, String> {
    let name = fun.sig.ident.to_string();
    if !leaf_attrs(&fun.attrs, prusti)
        || fun.sig.unsafety.is_some()
        || fun.sig.abi.is_some()
        || fun.sig.spec.with.is_some()
        || fun.sig.inputs.iter().any(|arg| arg.tracked.is_some())
        || !matches!(fun.sig.mode, verus_syn::FnMode::Default)
    {
        return Err(format!("unsupported function header: {name}"));
    }
    let body = erase::body(source, &fun.block, verus, prusti)?;
    fun.sig.erase_spec_fields();
    if let ReturnType::Type(_, tracked, name, _) = &mut fun.sig.output {
        if tracked.is_some() {
            return Err("tracked output".into());
        }
        *name = None;
    }
    let sig = fun.sig;
    let vis = fun.vis;
    Ok(format!("{} {body}\n", quote!(#vis #sig)))
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1).peekable();
    let prusti = args.next_if(|arg| arg == "--prusti").is_some();
    let path = args
        .next()
        .ok_or("usage: velc-second-source [--prusti] FILE FUNCTION...")?;
    let names: Vec<_> = args.collect();
    if names.is_empty() {
        return Err("no functions named".into());
    }
    let source = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let file = verus_syn::parse_file(&source).map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for item in file.items {
        match item {
            Item::Macro(mac) if mac.mac.path.is_ident("verus") => {
                let block = verus_syn::parse2::<File>(mac.mac.tokens).map_err(|e| e.to_string())?;
                for item in block.items {
                    if !mac.attrs.is_empty()
                        && item_name(&item).is_some_and(|id| names.iter().any(|name| id == name))
                    {
                        return Err("attributes on the enclosing verus! block".into());
                    }
                    items.push((item, true));
                }
            }
            _ => items.push((item, false)),
        }
    }
    let mut output = String::new();
    for name in names {
        let named = |(item, _): &&(Item, bool)| item_name(item).is_some_and(|id| id == &name);
        if items.iter().filter(named).count() != 1 {
            return Err(format!("expected one top-level definition of {name}"));
        }
        let slot = items.iter().position(|item| named(&item)).unwrap();
        let (item, verus) = items.swap_remove(slot);
        output.push_str(&render_item(&source, item, verus, prusti)?);
    }
    print!("{output}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("source: {error}");
            ExitCode::FAILURE
        }
    }
}
