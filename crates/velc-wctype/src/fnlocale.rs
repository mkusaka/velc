//! Bounded matching over built-in character encodings. No globbing or collation.
use super::{caller, descriptor, iswctype, towlower, towupper};
use core::ffi::c_char;
use vstd::prelude::*;
unsafe extern "C" {
    fn mbtowc(d: *mut i32, s: *const u8, n: usize) -> i32;
    fn __ctype_get_mb_cur_max() -> usize;
}
const PATH: i32 = 1;
const NOESC: i32 = 2;
const PERIOD: i32 = 4;
const LEAD: i32 = 8;
const FOLD: i32 = 16;
verus! {
fn char_step(reported:i32,available:usize)->(r:usize)
    requires available>0,
    ensures 1<=r<=available,
        (0<reported && reported<=available) ==> r==reported,
        (reported<=0 || reported>available) ==> r==1,
{
    if reported>0 && reported as usize<=available {reported as usize}else{1}
}
fn in_codepoint_range(c:i32,first:i32,last:i32)->(r:bool)
 ensures r==(first<=c<=last),
{ first<=c&&c<=last }
fn advance_cursor(at:usize,n:usize,step:usize)->(r:Option<usize>)
    requires at<=n,
    ensures match r {Some(next)=>at<next<=n&&next==at+step,None=>step==0||step>n-at},
{if step==0||step>n-at{None}else{Some(at+step)}}
fn continuation(c:u8)->(r:bool) ensures r==(128<=c<=191) {(128..=191).contains(&c)}
fn backward_marker(t:&[u8],end:usize,unicode:bool)->(r:usize)
    requires 0<end<=t.len(),
    ensures r<end,
        !unicode ==> r+1==end,
        unicode ==> (t@[end as int-1]<128 ==> r+1==end),
        unicode ==> forall|i:int| r<i<end ==> 128<=#[trigger] t@[i]<=191,
{
    let mut q=end-1;
    if unicode{
        while q>0
            invariant q<end<=t.len(), forall|i:int|q<i<end ==> 128<=#[trigger] t@[i]<=191,
            decreases q
        {
            let Some(&v)=t.get(q) else {proof{assert(false);}return q;};
            if !continuation(v){break;}
            q-=1;
        }
    }
    proof {r_proof(t,end,q,unicode);}
    q
}
proof fn r_proof(t:&[u8],end:usize,q:usize,unicode:bool)
    requires q<end<=t.len(),
        unicode ==> forall|i:int|q<i<end ==> 128<=#[trigger] t@[i]<=191,
    ensures unicode ==> (t@[end as int-1]<128 ==> q+1==end),
{
    if unicode && q+1<end { assert(128<=t@[end as int-1]<=191); }
}
}
fn decode(s: &[u8]) -> (i32, usize) {
    let Some(&b) = s.first() else {
        return (0, 0);
    };
    if b < 128 {
        return (i32::from(b), 1);
    }
    let mut c = 0;
    let n = unsafe { mbtowc(&mut c, s.as_ptr(), s.len()) };
    if n <= 0 || n as usize > s.len() {
        c = -1;
    }
    (c, char_step(n, s.len()))
}
fn fold(c: i32, flags: i32) -> i32 {
    if flags & FOLD == 0 || c < 0 {
        return c;
    }
    let v = towupper(c as u32) as i32;
    if v == c { towlower(c as u32) as i32 } else { v }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Stop,
    Bad,
    Literal(i32),
    One,
    Star,
    Set,
}
fn at(p: &[u8], i: usize) -> u8 {
    p.get(i).copied().unwrap_or(0)
}
fn special(p: &[u8], i: usize) -> Option<(u8, usize)> {
    let k = at(p, i + 1);
    if at(p, i) != b'[' || !matches!(k, b':' | b'.' | b'=') {
        return None;
    }
    // The name may be empty: `[::]` is complete.
    let data = p.get(i + 2..)?;
    let offset = data.windows(2).position(|pair| pair == [k, b']'])?;
    Some((k, i + 2 + offset))
}
fn set_end(p: &[u8]) -> Option<usize> {
    let mut i = 1;
    if matches!(at(p, i), b'!' | b'^') {
        i += 1;
    }
    if at(p, i) == b']' {
        i += 1;
    }
    while i < p.len() {
        if at(p, i) == b']' {
            return Some(i + 1);
        }
        if at(p, i) == b'[' && matches!(at(p, i + 1), b':' | b'.' | b'=') {
            let (_, k) = special(p, i)?;
            i = k + 2;
        } else {
            i += 1;
        }
    }
    None
}
fn token(p: &[u8], flags: i32) -> (Key, usize) {
    let Some(&b) = p.first() else {
        return (Key::Stop, 0);
    };
    match b {
        b'*' => (Key::Star, 1),
        b'?' => (Key::One, 1),
        b'[' => set_end(p).map_or((Key::Literal(91), 1), |k| (Key::Set, k)),
        _ => {
            let skip = usize::from(b == b'\\' && flags & NOESC == 0 && p.len() > 1);
            let (c, n) = decode(p.get(skip..).unwrap_or(&[]));
            if c < 0 {
                (Key::Bad, 0)
            } else {
                (Key::Literal(c), n + skip)
            }
        }
    }
}
verus! {
fn same_name(a: &[u8], b: &[u8], n: usize) -> (r: bool)
    requires n <= a.len(),
    ensures r == (a@.take(n as int) =~= b@),
{
    if n != b.len() { return false; }
    let mut i = 0;
    while i < n
        invariant i <= n <= a.len(), n == b.len(),
            forall|j: int| 0 <= j < i ==> a@[j] == #[trigger] b@[j],
        decreases n - i,
    {
        if *caller::at(a, i) != *caller::at(b, i) { return false; }
        i += 1;
    }
    assert(a@.take(n as int) =~= b@);
    true
}

// Match the same name as the former zero-padded C-string lookup.
spec fn name_extent(p: Seq<u8>, n: int) -> bool {
    &&& 0 <= n <= p.len()
    &&& n < p.len() ==> p[n] == 0
    &&& forall|i: int| 0 <= i < n ==> #[trigger] p[i] != 0
}

fn name_length(p: &[u8]) -> (n: usize)
    ensures name_extent(p@, n as int),
{
    let mut n = 0;
    while n < p.len()
        invariant n <= p.len(), forall|i: int| 0 <= i < n ==> #[trigger] p@[i] != 0,
        decreases p.len() - n,
    {
        if *caller::at(p, n) == 0 { return n; }
        n += 1;
    }
    n
}

fn first_class(table: &[(&[u8], usize)], p: &[u8], n: usize) -> (r: Option<usize>)
    requires n <= p.len(),
    ensures match r {
        Some(i) => i < table.len() && (table@[i as int].0@ =~= p@.take(n as int))
            && forall|j: int| 0 <= j < i ==> !((#[trigger] table@[j]).0@ =~= p@.take(n as int)),
        None => forall|j: int| 0 <= j < table.len()
            ==> !((#[trigger] table@[j]).0@ =~= p@.take(n as int)),
    },
{
    let mut i = 0;
    while i < table.len()
        invariant i <= table.len(), n <= p.len(),
            forall|j: int| 0 <= j < i ==> !((#[trigger] table@[j]).0@ =~= p@.take(n as int)),
        decreases table.len() - i,
    {
        if same_name(p, caller::at(table, i).0, n) { return Some(i); }
        i += 1;
    }
    None
}

spec fn class_answer(p: Seq<u8>, n: int, r: usize) -> bool {
    exists|t: Seq<(&[u8], usize)>| descriptor::classes(t) && #[trigger] descriptor::answer(t, p.take(n), r)
}

fn class_tag(p: &[u8]) -> (r: usize)
    ensures
        p.len() > 15 ==> r == 0,
        p.len() <= 15 ==> forall|n: int| #[trigger] name_extent(p@, n) ==> class_answer(p@, n, r),
{
    if p.len() > 15 { return 0; }
    let n = name_length(p);
    let table: &[(&[u8], usize)] = &descriptor::CLASS;
    let ghost name = p@.take(n as int);
    let r = if let Some(i) = first_class(table, p, n) {
        let row = caller::at(table, i);
        assert forall|j: int| 0 <= j < table.len() && ((#[trigger] table@[j]).0@ =~= name)
            && (forall|k: int| 0 <= k < j ==> !((#[trigger] table@[k]).0@ =~= name))
            implies row.1 == table@[j].1 by {
            if j < i { assert(!(table@[j].0@ =~= name)); }
            if i < j { assert(!(table@[i as int].0@ =~= name)); }
            assert(j == i);
        }
        assert(descriptor::answer(table@, name, row.1));
        row.1
    } else {
        assert(descriptor::answer(table@, name, 0));
        0
    };
    assert(descriptor::classes(table@));
    assert forall|k: int| #[trigger] name_extent(p@, k) implies class_answer(p@, k, r) by {
        if k < n { assert(p@[k] != 0); }
        if n < k { assert(p@[n as int] != 0); }
        assert(k == n);
        assert(descriptor::classes(table@) && descriptor::answer(table@, p@.take(k), r));
    }
    r
}
}
fn class(p: &[u8], c: i32, f: i32) -> bool {
    let tag = class_tag(p);
    tag != 0 && (iswctype(c as u32, tag) != 0 || iswctype(f as u32, tag) != 0)
}
fn set(p: &[u8], c: i32, f: i32) -> bool {
    let invert = matches!(at(p, 1), b'!' | b'^');
    let mut i = 1 + usize::from(invert);
    if matches!(at(p, i), b']' | b'-') {
        if c == i32::from(at(p, i)) {
            return !invert;
        }
        i += 1;
    }
    let mut prev = i32::from(at(p, i - 1));
    let end = p.len().saturating_sub(1);
    while i < end {
        if at(p, i) == b'-' && i + 1 < end {
            let (hi, n) = decode(p.get(i + 1..end).unwrap_or(&[]));
            if hi <= 0 {
                return false;
            }
            if in_codepoint_range(c, prev, hi) || in_codepoint_range(f, prev, hi) {
                return !invert;
            }
            // Preserve the pinned adjacent range traversal: its end byte
            // is visited again, except for preceding bytes of a wide end.
            i += n;
            continue;
        }
        if let Some((kind, j)) = special(p, i) {
            if kind == b':' && class(p.get(i + 2..j).unwrap_or(&[]), c, f) {
                return !invert;
            }
            i = j + 2;
            continue;
        }
        let (key, n) = decode(p.get(i..end).unwrap_or(&[]));
        if key <= 0 {
            return false;
        }
        if key == c || key == f {
            return !invert;
        }
        prev = key;
        i += n;
    }
    invert
}
fn accepts(k: Key, p: &[u8], c: i32, flags: i32) -> bool {
    let f = fold(c, flags);
    match k {
        Key::One => true,
        Key::Literal(w) => w == c || w == f,
        Key::Set => set(p, c, f),
        _ => false,
    }
}
fn anchored(mut p: &[u8], mut s: &[u8], flags: i32) -> bool {
    loop {
        let (k, j) = token(p, flags);
        if k == Key::Bad {
            return false;
        }
        let (c, n) = decode(s);
        if c <= 0 {
            return k == Key::Stop;
        }
        if !accepts(k, p.get(..j).unwrap_or(&[]), c, flags) {
            return false;
        }
        p = p.get(j..).unwrap_or(&[]);
        s = s.get(n..).unwrap_or(&[]);
    }
}
/// The length of the match of a piece at the start of `s`. An error is the end of `s`: no later
/// start has more characters, so the piece fits nowhere.
fn interior(mut p: &[u8], s: &[u8], flags: i32) -> Result<Option<usize>, ()> {
    let mut pos = 0;
    while !p.is_empty() {
        let (k, j) = token(p, flags);
        let (c, n) = decode(s.get(pos..).unwrap_or(&[]));
        if c == 0 {
            return Err(());
        }
        if !accepts(k, p.get(..j).unwrap_or(&[]), c, flags) {
            return Ok(None);
        }
        pos += n;
        p = p.get(j..).unwrap_or(&[]);
    }
    Ok(Some(pos))
}
fn part(mut p: &[u8], mut s: &[u8], flags: i32) -> bool {
    if flags & PERIOD != 0 && s.first() == Some(&b'.') && p.first() != Some(&b'.') {
        return false;
    }
    loop {
        let (k, j) = token(p, flags);
        if k == Key::Star {
            p = p.get(j..).unwrap_or(&[]);
            break;
        }
        if k == Key::Bad {
            return false;
        }
        let (c, n) = decode(s);
        if c <= 0 {
            return k == Key::Stop;
        }
        if !accepts(k, p.get(..j).unwrap_or(&[]), c, flags) {
            return false;
        }
        p = p.get(j..).unwrap_or(&[]);
        s = s.get(n..).unwrap_or(&[]);
    }
    // Find the anchored suffix, then fit the intervening pieces in order.
    let (mut pos, mut suffix, mut width) = (0, 0, 0);
    while pos < p.len() {
        let (k, n) = token(p.get(pos..).unwrap_or(&[]), flags);
        if k == Key::Bad || n == 0 {
            return false;
        }
        let Some(next) = advance_cursor(pos, p.len(), n) else {
            return false;
        };
        pos = next;
        if k == Key::Star {
            suffix = pos;
            width = 0;
        } else {
            width += 1;
        }
    }
    let unicode = unsafe { __ctype_get_mb_cur_max() } > 1;
    let mut cut = s.len();
    for _ in 0..width {
        if cut == 0 {
            return false;
        }
        cut = backward_marker(s, cut, unicode);
    }
    if !anchored(
        p.get(suffix..).unwrap_or(&[]),
        s.get(cut..).unwrap_or(&[]),
        flags,
    ) {
        return false;
    }
    let mut text = s.get(..cut).unwrap_or(&[]);
    let mut region = p.get(..suffix).unwrap_or(&[]);
    while !region.is_empty() {
        let mut end = 0;
        while end < region.len() {
            let (k, n) = token(region.get(end..).unwrap_or(&[]), flags);
            if k == Key::Star {
                break;
            }
            if n == 0 {
                return false;
            }
            let Some(next) = advance_cursor(end, region.len(), n) else {
                return false;
            };
            end = next;
        }
        if end != 0 {
            let piece = region.get(..end).unwrap_or(&[]);
            loop {
                match interior(piece, text, flags) {
                    Err(()) => return false,
                    Ok(Some(n)) => {
                        text = text.get(n..).unwrap_or(&[]);
                        break;
                    }
                    Ok(None) => {}
                }
                let (c, n) = decode(text);
                text = text.get(n..).unwrap_or(&[]);
                if c < 0 {
                    while decode(text).0 < 0 {
                        text = text.get(1..).unwrap_or(&[]);
                    }
                }
            }
        }
        region = region.get(end + 1..).unwrap_or(&[]);
    }
    true
}
fn run(mut p: &[u8], mut s: &[u8], flags: i32) -> bool {
    if flags & PATH == 0 {
        if flags & LEAD != 0 {
            for (i, &b) in s.iter().enumerate() {
                if b == b'/' && part(p, s.get(..i).unwrap_or(&[]), flags) {
                    return true;
                }
            }
        }
        return part(p, s, flags);
    }
    loop {
        let mut pos = 0;
        let mut sep = 0;
        while pos < p.len() {
            let (k, n) = token(p.get(pos..).unwrap_or(&[]), flags);
            if k == Key::Bad || n == 0 {
                return false;
            }
            if k == Key::Literal(47) {
                sep = n;
                break;
            }
            pos += n;
        }
        let j = s.iter().position(|&v| v == b'/').unwrap_or(s.len());
        if (j == s.len() && sep != 0) || (j != s.len() && sep == 0 && flags & LEAD == 0) {
            return false;
        }
        if !part(
            p.get(..pos).unwrap_or(&[]),
            s.get(..j).unwrap_or(&[]),
            flags,
        ) {
            return false;
        }
        if sep == 0 {
            return true;
        }
        p = p.get(pos + sep..).unwrap_or(&[]);
        s = s.get(j + 1..).unwrap_or(&[]);
    }
}
/// # Safety
/// Both pointers identify complete readable C strings.
#[unsafe(no_mangle)]
unsafe extern "C" fn fnmatch(p: *const c_char, s: *const c_char, flags: i32) -> i32 {
    let a = unsafe { core::ffi::CStr::from_ptr(p) }.to_bytes();
    let b = unsafe { core::ffi::CStr::from_ptr(s) }.to_bytes();
    i32::from(!run(a, b, flags))
}
