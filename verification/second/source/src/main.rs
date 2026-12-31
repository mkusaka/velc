//! Export executable Rust from the original source. Only recognized proof syntax is erased.
mod erase;

use quote::quote;
use std::{env, fs, process::ExitCode};
use verus_syn::{
    Attribute, File, GenericArgument, GenericParam, ImplItem, Item, ItemFn, PathArguments,
    ReturnType, Type,
};

fn item_name(item: &Item) -> Option<&verus_syn::Ident> {
    match item {
        Item::Fn(f) => Some(&f.sig.ident),
        Item::Const(c) => Some(&c.ident),
        Item::Struct(s) => Some(&s.ident),
        Item::Enum(e) => Some(&e.ident),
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
            if c.attrs.iter().all(|a| a.path().is_ident("doc"))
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
        Item::Enum(ref e)
            if matches!(e.mode, verus_syn::DataMode::Default)
                && e.attrs.iter().all(|a| a.path().is_ident("doc"))
                && e.variants.iter().all(|v| {
                    v.discriminant.is_none()
                        && v.attrs.iter().all(|a| a.path().is_ident("doc"))
                        && v.fields.iter().all(|f| f.attrs.is_empty())
                }) =>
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
                    "requires" | "ensures" | "pure"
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

fn render_method(
    source: &str,
    items: &[(Item, bool)],
    owner: &str,
    name: &str,
    prusti: bool,
) -> Result<String, String> {
    let mut found = None;
    for (item, verus) in items {
        let Item::Impl(imp) = item else { continue };
        let Type::Path(ty) = &*imp.self_ty else {
            continue;
        };
        if ty.qself.is_some()
            || ty.path.leading_colon.is_some()
            || ty.path.segments.len() != 1
            || ty.path.segments[0].ident != owner
        {
            continue;
        }
        for item in &imp.items {
            let ImplItem::Fn(f) = item else { continue };
            if f.sig.ident != name {
                continue;
            }
            // The harness transplants a method into a plain inherent impl.
            let params = &imp.generics.params;
            let plain_receiver = match &ty.path.segments[0].arguments {
                PathArguments::None => params.is_empty(),
                PathArguments::AngleBracketed(args) => {
                    args.colon2_token.is_none()
                        && args.args.len() == params.len()
                        && params.iter().zip(&args.args).all(|(p, a)| {
                            matches!((p, a), (GenericParam::Lifetime(p), GenericArgument::Lifetime(a))
                                if p.attrs.is_empty() && p.bounds.is_empty() && p.lifetime.ident == a.ident)
                        })
                }
                PathArguments::Parenthesized(_) => false,
            };
            if found.is_some()
                || !plain_receiver
                || !imp.attrs.is_empty()
                || imp.trait_.is_some()
                || imp.defaultness.is_some()
                || imp.unsafety.is_some()
                || imp.constness.is_some()
                || imp.generics.where_clause.is_some()
                || f.defaultness.is_some()
            {
                return Err(format!(
                    "ambiguous or unsupported implementation of {owner}::{name}"
                ));
            }
            let fun = ItemFn {
                attrs: f.attrs.clone(),
                vis: f.vis.clone(),
                sig: f.sig.clone(),
                block: Box::new(f.block.clone()),
                semi_token: f.semi_token,
            };
            found = Some(render(source, fun, *verus, prusti)?);
        }
    }
    found.ok_or_else(|| format!("no implementation of {owner}::{name}"))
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
                        && (item_name(&item).is_some_and(|id| names.iter().any(|name| id == name))
                            || matches!(item, Item::Impl(_))
                                && names.iter().any(|n| n.contains("::")))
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
        if let Some((owner, method)) = name.split_once("::") {
            output.push_str(&render_method(&source, &items, owner, method, prusti)?);
            continue;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_context_keeps_fields_and_rejects_conditional_variants() {
        let plain = "enum Set<'a> { /// A payload.\n Listed(&'a [i32], bool), All }";
        let item = |src| verus_syn::parse_str::<Item>(src).unwrap();
        let plain = render_item(plain, item(plain), true, false).unwrap();
        assert!(plain.contains("Listed (& 'a [i32] , bool)"));
        let cfg = "enum Set { #[cfg(any())] Listed, All }";
        assert!(render_item(cfg, item(cfg), true, false).is_err());
    }

    #[test]
    fn method_requires_the_original_receiver_and_unique_body() {
        let text = "impl A { fn parse() -> u8 {1} } impl B { fn parse() -> u8 {2} }";
        let mut items: Vec<_> = verus_syn::parse_file(text)
            .unwrap()
            .items
            .into_iter()
            .map(|i| (i, false))
            .collect();
        assert!(
            render_method(text, &items, "B", "parse", false)
                .unwrap()
                .contains("{2}")
        );
        assert!(render_method(text, &items, "C", "parse", false).is_err());
        items.push(items[1].clone());
        assert!(render_method(text, &items, "B", "parse", false).is_err());
    }

    #[test]
    fn method_rejects_lifetime_constraints_and_specialized_receivers() {
        for (head, accepted) in [
            ("impl<'a> A<'a>", true),
            ("impl<'a: 'static> A<'a>", false),
            ("impl A<'static>", false),
            ("impl<'a, 'b> A<'b, 'a>", false),
        ] {
            let text = format!("{head} {{ fn parse() -> u8 {{ 1 }} }}");
            let items = [(verus_syn::parse_str::<Item>(&text).unwrap(), false)];
            let result = render_method(&text, &items, "A", "parse", false);
            if accepted {
                assert!(result.unwrap().contains("{ 1 }"));
            } else {
                assert_eq!(
                    result.unwrap_err(),
                    "ambiguous or unsupported implementation of A::parse"
                );
            }
        }
    }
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
