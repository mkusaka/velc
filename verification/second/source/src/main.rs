//! Export safe leaves from their original source. Nothing inside a body is rewritten.
use quote::quote;
use std::{env, fs, process::ExitCode};
use verus_syn::{Attribute, File, Item, ItemFn, ReturnType};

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

fn render(source: &str, mut fun: ItemFn, prusti: bool) -> Result<String, String> {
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
    let body = &source[fun.block.brace_token.span.join().byte_range()];
    if !body.starts_with('{') || !body.ends_with('}') {
        return Err(format!("unusable body span: {name}"));
    }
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
    let mut functions = Vec::new();
    for item in file.items {
        match item {
            Item::Fn(fun) => functions.push(fun),
            Item::Macro(mac) if mac.mac.path.is_ident("verus") => {
                let block = verus_syn::parse2::<File>(mac.mac.tokens).map_err(|e| e.to_string())?;
                for item in block.items {
                    if let Item::Fn(fun) = item {
                        if !mac.attrs.is_empty() && names.iter().any(|name| fun.sig.ident == name) {
                            return Err("attributes on the enclosing verus! block".into());
                        }
                        functions.push(fun);
                    }
                }
            }
            _ => {}
        }
    }
    let mut output = String::new();
    for name in names {
        if functions.iter().filter(|fun| fun.sig.ident == name).count() != 1 {
            return Err(format!("expected one top-level definition of {name}"));
        }
        let slot = functions
            .iter()
            .position(|fun| fun.sig.ident == name)
            .unwrap();
        output.push_str(&render(&source, functions.swap_remove(slot), prusti)?);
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
