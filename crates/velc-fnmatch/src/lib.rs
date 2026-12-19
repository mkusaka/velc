//! C-locale byte fnmatch. No backtracking stack, heap, or external libc.
#![cfg_attr(test, allow(dead_code))]
#![allow(
    clippy::manual_range_contains,
    clippy::cmp_null,
    clippy::collapsible_if
)]
use vstd::prelude::*;
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_ascii_fnmatch");
const PATH: i32 = 1;
const NOESC: i32 = 2;
const PERIOD: i32 = 4;
const LEAD: i32 = 8;
const FOLD: i32 = 16;
verus! {
#[inline(always)]
fn fold(c:u8)->(r:u8)
    ensures r == if 65<=c<=90 {(c+32) as u8} else if 97<=c<=122 {(c-32) as u8} else {c}
{if c>=65 && c<=90 {c+32}else if c>=97 && c<=122 {c-32}else{c}}
#[inline(always)]
fn matches(c:u8,k:u8,insensitive:bool)->(r:bool)
    ensures r == (c==k || insensitive && c == (if 65<=k<=90 {(k+32) as u8} else if 97<=k<=122 {(k-32) as u8} else {k}))
{c==k || insensitive && c==fold(k)}
#[inline(always)]
fn inside(c:u8,lo:u8,hi:u8)->(r:bool) ensures r==(lo<=c<=hi) {lo<=c&&c<=hi}
#[inline(always)]
fn next(i:usize,n:usize)->(r:usize) requires i<n ensures r==i+1,r<=n {let _=n;i+1}
#[inline(always)]
fn leading_ok(period:bool,text_dot:bool,pattern_dot:bool)->(r:bool)
    ensures r == (!period || !text_dot || pattern_dot)
{!period || !text_dot || pattern_dot}
// Model only the bytes after the opening class marker; parser orchestration
// supplies the verified search start and bounds.
#[verifier::external_body]
#[inline(always)]
fn observed(p:&[u8],i:usize)->(r:u8)
    requires i<p@.len()
    ensures r==p@[i as int]
{at(p,i)}
#[inline(always)]
fn find_closing(p:&[u8],start:usize,k:u8)->(r:usize)
    requires start<=p@.len()
    ensures start<=r<=p@.len(),
        r<p@.len() ==> r+1<p@.len() && p@[r as int]==k && p@[r+1]==93,
        forall |j:int| start<=j<r && j+1<p@.len() ==> !(#[trigger] p@[j]==k && p@[j+1]==93)
{
    let mut j=start;
    let n=p.len();
    while j<n && n-j>=2
        invariant start<=j<=n,n==p@.len(),
            forall |j0:int| start<=j0<j && j0+1<n ==> !(#[trigger] p@[j0]==k && p@[j0+1]==93)
        decreases n-j
    {
        if observed(p,j)==k && observed(p,j+1)==93{return j;}
        proof {assert(!(p@[j as int]==k && p@[j+1]==93));}
        j+=1;
    }
    n
}
#[inline(always)]
fn matched(end:usize, j:usize, slen:usize)->(r:(usize,usize))
    requires j<slen
    ensures r.0==end, r.1==j+1, r.1<=slen
{(end,next(j,slen))}
#[inline(always)]
fn retry_star(pattern_after_star:usize,prev:usize,slen:usize)->(r:(usize,usize))
    requires prev<slen
    ensures r.0==pattern_after_star, r.1==prev+1, prev<r.1<=slen
{(pattern_after_star,next(prev,slen))}

}
#[inline(always)]
fn at(p: &[u8], i: usize) -> u8 {
    p.get(i).copied().unwrap_or(0)
}
#[derive(Clone, Copy)]
enum Tok {
    Lit(u8),
    Any,
    Star,
    Bracket(usize),
}
fn special(p: &[u8], i: usize) -> Option<(u8, usize)> {
    if p.get(i) != Some(&b'[') {
        return None;
    }
    let kind = *p.get(i + 1)?;
    if !matches!(kind, b':' | b'.' | b'=') {
        return None;
    }
    // Skip the first contents byte before searching the two-byte ending.
    let start = i + 3;
    if start > p.len() {
        return None;
    }
    let j = find_closing(p, start, kind);
    if j < p.len() {
        Some((kind, j))
    } else {
        None
    }
}
fn token(p: &[u8], i: usize, flags: i32) -> (Tok, usize) {
    let inc = next(i, p.len());
    match at(p, i) {
        b'\\' if flags & NOESC == 0 && inc < p.len() => (Tok::Lit(at(p, inc)), inc + 1),
        b'*' => (Tok::Star, inc),
        b'?' => (Tok::Any, inc),
        b'[' => {
            let mut j = inc;
            if matches!(p.get(j), Some(b'!' | b'^')) {
                j += 1;
            }
            if p.get(j) == Some(&b']') {
                j += 1;
            }
            while j < p.len() {
                if at(p, j) == b']' {
                    return (Tok::Bracket(j), j + 1);
                }
                if at(p, j) == b'[' && matches!(p.get(j + 1), Some(b':' | b'.' | b'=')) {
                    if let Some((_, e)) = special(p, j) {
                        j = e + 2;
                        continue;
                    } else {
                        break;
                    }
                }
                j += 1;
            }
            (Tok::Lit(b'['), inc)
        }
        c => (Tok::Lit(c), inc),
    }
}
fn category(name: &[u8], k: u8) -> bool {
    let alpha = k.is_ascii_alphabetic();
    let digit = k.is_ascii_digit();
    let graph = inside(k, 33, 126);
    match name {
        b"alnum" => alpha || digit,
        b"alpha" => alpha,
        b"blank" => matches!(k, b' ' | b'\t'),
        b"cntrl" => k.is_ascii_control(),
        b"digit" => digit,
        b"graph" => graph,
        b"lower" => k.is_ascii_lowercase(),
        b"print" => inside(k, 32, 126),
        b"punct" => graph && !alpha && !digit,
        b"space" => matches!(k, 9..=13 | 32),
        b"upper" => k.is_ascii_uppercase(),
        b"xdigit" => k.is_ascii_hexdigit(),
        _ => false,
    }
}
fn bracket(p: &[u8], start: usize, end: usize, k: u8, flags: i32) -> bool {
    let mut i = start + 1;
    let invert = matches!(at(p, i), b'!' | b'^');
    if invert {
        i += 1;
    }
    if matches!(at(p, i), b']' | b'-') {
        if k == at(p, i) {
            return !invert;
        }
        i += 1;
    }
    let use_fold = flags & FOLD != 0;
    let kfold = if use_fold { fold(k) } else { k };
    let mut prev = at(p, i - 1);
    while i < end {
        match at(p, i) {
            b'-' if i + 1 < end => {
                let hi = at(p, i + 1);
                if inside(k, prev, hi) || inside(kfold, prev, hi) {
                    return !invert;
                }
                i += 1; // Endpoint is also visited as a standalone element.
            }
            b'[' if matches!(p.get(i + 1), Some(b':' | b'.' | b'=')) => {
                if let Some((kind, e)) = special(p, i) {
                    if kind == b':'
                        && (category(p.get(i + 2..e).unwrap_or(&[]), k)
                            || category(p.get(i + 2..e).unwrap_or(&[]), kfold))
                    {
                        return !invert;
                    }
                    i = e + 2;
                } else {
                    i += 1;
                }
            }
            c => {
                if matches(c, k, use_fold) {
                    return !invert;
                }
                prev = c;
                i += 1;
            }
        }
    }
    invert
}
fn part(p: &[u8], s: &[u8], flags: i32, leading: bool) -> bool {
    if !leading_ok(
        flags & PERIOD != 0,
        s.first() == Some(&b'.'),
        p.first() == Some(&b'.'),
    ) {
        return false;
    }
    let (mut i, mut j) = (0, 0);
    // Most recently encountered star's next token and current end in the text.
    let mut retry = None;
    loop {
        if i == p.len() {
            if j == s.len() || leading && s.get(j) == Some(&b'/') {
                return true;
            }
        } else {
            let (t, end) = token(p, i, flags);
            if matches!(t, Tok::Star) {
                retry = Some((end, j));
                i = end;
                continue;
            }
            if let Some(&value) = s.get(j) {
                let accepted = match t {
                    Tok::Lit(c) => matches(c, value, flags & FOLD != 0),
                    Tok::Any => true,
                    Tok::Bracket(e) => bracket(p, i, e, value, flags),
                    Tok::Star => false,
                };
                if accepted {
                    (i, j) = matched(end, j, s.len());
                    continue;
                }
            }
        }
        if let Some((to, prev)) = retry {
            if prev < s.len() {
                (i, j) = retry_star(to, prev, s.len());
                retry = Some((to, j));
                continue;
            }
        }
        return false;
    }
}
fn run(mut p: &[u8], mut s: &[u8], flags: i32) -> bool {
    if flags & PATH == 0 {
        return part(p, s, flags, flags & LEAD != 0);
    }
    loop {
        let mut pi = 0;
        let mut after = 0;
        while pi < p.len() {
            let (t, end) = token(p, pi, flags);
            if matches!(t, Tok::Lit(b'/')) {
                after = end;
                break;
            }
            pi = end;
        }
        let si = s.iter().position(|&b| b == b'/').unwrap_or(s.len());
        if after != 0 && si == s.len() {
            return false;
        }
        if after == 0 && si != s.len() && flags & LEAD == 0 {
            return false;
        }
        if !part(
            p.get(..pi).unwrap_or(&[]),
            s.get(..si).unwrap_or(&[]),
            flags,
            false,
        ) {
            return false;
        }
        if after == 0 {
            return true;
        }
        p = p.get(after..).unwrap_or(&[]);
        s = s.get(si + 1..).unwrap_or(&[]);
    }
}

/// # Safety
/// Both arguments must be pointers to NUL-terminated C byte strings.
#[cfg_attr(not(test), unsafe(export_name = "__velc_ascii_fnmatch"))]
pub unsafe extern "C" fn fnmatch(
    p: *const core::ffi::c_char,
    s: *const core::ffi::c_char,
    flags: i32,
) -> i32 {
    let a = unsafe { core::ffi::CStr::from_ptr(p) }.to_bytes();
    let b = unsafe { core::ffi::CStr::from_ptr(s) }.to_bytes();
    if run(a, b, flags) {
        0
    } else {
        1
    }
}
