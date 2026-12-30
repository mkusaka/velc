//! Bounded matching over built-in character encodings. No globbing or collation.
use super::{caller, iswctype, lookup, shifted, wctype};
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
verus! {
spec fn mapped(c: u32, delta: i32) -> int {
    if 0 <= c as int + delta as int <= u32::MAX as int { c as int + delta as int } else { c as int }
}

fn fold_row(c: u32, lower: i32, upper: i32) -> (r: u32)
    ensures r as int == if mapped(c, upper) == c as int { mapped(c, lower) } else { mapped(c, upper) },
{
    let up = shifted(c, upper);
    if up == c { shifted(c, lower) } else { up }
}
}
#[inline(never)]
fn case_pair(c: u32) -> u32 {
    // Both public mappings search the same immutable interval table.
    lookup(c).map_or(c, |(_, _, _, lower, upper)| fold_row(c, lower, upper))
}
fn fold(c: i32, flags: i32) -> i32 {
    if flags & FOLD == 0 || c < 0 {
        c
    } else {
        case_pair(c as u32) as i32
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Stop,
    Bad,
    Literal(i32),
    One,
    Star,
    Set,
    NamedClass,
}
verus! {
spec fn named_open(p: Seq<u8>, i: int) -> bool {
    &&& 0 <= i && i + 1 < p.len()
    &&& p[i] == b'['
    &&& (p[i + 1] == b':' || p[i + 1] == b'.' || p[i + 1] == b'=')
}

spec fn named_end(p: Seq<u8>, i: int, j: int) -> bool {
    &&& i + 2 <= j && j + 1 < p.len()
    &&& p[j] == p[i + 1] && p[j + 1] == b']'
}

#[inline(always)]
fn special(p: &[u8], i: usize) -> (r: Option<(u8, usize)>)
    ensures match r {
        Some((k, j)) => named_open(p@, i as int)
            && k == p@[i as int + 1] && named_end(p@, i as int, j as int)
            && forall|a: int| a < j ==> !#[trigger] named_end(p@, i as int, a),
        None => !named_open(p@, i as int)
            || forall|a: int| !#[trigger] named_end(p@, i as int, a),
    },
{
    let n = p.len();
    if i >= n || *caller::at(p, i) != b'[' || n - i < 4 { return None; }
    let k = *caller::at(p, i + 1);
    if k != b':' && k != b'.' && k != b'=' { return None; }
    // The name may be empty: `[::]` is complete.
    let mut j = i + 2;
    while j + 1 < n
        invariant i + 2 <= j < n == p.len(), named_open(p@, i as int), k == p@[i as int + 1],
            forall|a: int| a < j ==> !#[trigger] named_end(p@, i as int, a),
        decreases n - j,
    {
        if *caller::at(p, j) == k && *caller::at(p, j + 1) == b']' { return Some((k, j)); }
        assert(!named_end(p@, i as int, j as int));
        j += 1;
    }
    None
}

spec fn single_class(p: Seq<u8>, n: int) -> bool {
    &&& 6 <= n <= p.len()
    &&& p[0] == b'[' && p[2] == b':' && p[n - 1] == b']'
    &&& named_open(p, 1) && named_end(p, 1, n - 3)
    &&& forall|j: int| j < n - 3 ==> !#[trigger] named_end(p, 1, j)
}

fn set_end(p: &[u8]) -> (r: Option<(usize, bool)>)
    requires 0 < p.len(), p@[0] == b'[',
    ensures match r {
        None => true,
        Some((n, named)) => 2 <= n <= p.len() && p@[n as int - 1] == b']'
            && (named ==> single_class(p@, n as int)),
    },
{
    let mut i = 1;
    if matches!(at(p, i), b'!' | b'^') { i += 1; }
    if at(p, i) == b']' { i += 1; }
    while i < p.len()
        invariant 1 <= i <= p.len(), p@[0] == b'[',
        decreases p.len() - i,
    {
        let b = *caller::at(p, i);
        if b == b']' { return Some((i + 1, false)); }
        if b == b'[' && matches!(at(p, i + 1), b':' | b'.' | b'=') {
            let (kind, j) = special(p, i)?;
            if i == 1 && kind == b':' && at(p, j + 2) == b']' {
                return Some((j + 3, true));
            }
            i = j + 2;
        } else {
            i += 1;
        }
    }
    None
}
}
fn token(p: &[u8], flags: i32) -> (Key, usize) {
    let Some(&b) = p.first() else {
        return (Key::Stop, 0);
    };
    match b {
        b'*' => (Key::Star, 1),
        b'?' => (Key::One, 1),
        b'[' => set_end(p).map_or((Key::Literal(91), 1), |(n, named)| {
            (if named { Key::NamedClass } else { Key::Set }, n)
        }),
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
spec fn padded_byte(p: Seq<u8>, i: int) -> u8 {
    if 0 <= i < p.len() { p[i] } else { 0 }
}

#[inline(always)]
fn at(p: &[u8], i: usize) -> (b: u8)
    ensures b == padded_byte(p@, i as int),
{
    if i < p.len() { *caller::at(p, i) } else { 0 }
}

// Fixed groups let the compiler copy full words without retaining general memcpy.
#[inline(always)]
fn class_word(p: &[u8], base: usize) -> (word: [u8; 4])
    requires base <= 12,
    ensures forall|i: int| 0 <= i < 4 ==> #[trigger] word@[i] == padded_byte(p@, base + i),
{
    if base + 4 <= p.len() {
        [*caller::at(p, base), *caller::at(p, base + 1), *caller::at(p, base + 2), *caller::at(p, base + 3)]
    } else if base < p.len() {
        [at(p, base), at(p, base + 1), at(p, base + 2), 0]
    } else {
        [0; 4]
    }
}

#[inline(always)]
fn class_name(p: &[u8]) -> (name: [u8; 16])
    requires p.len() <= 15,
    ensures forall|i: int| 0 <= i < 16 ==> #[trigger] name@[i] == padded_byte(p@, i),
{
    let [a, b, c, d] = class_word(p, 0);
    let [e, f, g, h] = class_word(p, 4);
    let [i, j, k, l] = class_word(p, 8);
    let [m, n, o, z] = class_word(p, 12);
    [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, z]
}

spec fn range_letter(b: u8) -> bool {
    b'A' <= b <= b'Z' || b'a' <= b <= b'z'
}

#[inline(always)]
fn ascii_range_letter(b: u8) -> (r: bool)
    ensures r == range_letter(b),
{
    let lower = b | 32;
    assert((b'a' <= (b | 32) && (b | 32) <= b'z')
        == (b'A' <= b && b <= b'Z' || b'a' <= b && b <= b'z')) by(bit_vector);
    let bottom = b'a' <= lower;
    let top = lower <= b'z';
    bottom && top
}

spec fn range_start(p: Seq<u8>) -> int {
    if p.len() == 6 { 2 } else { 1 }
}

spec fn simple_range_pattern(p: Seq<u8>) -> bool {
    let i = range_start(p);
    &&& (p.len() == 5 || (p.len() == 6 && (p[1] == b'!' || p[1] == b'^')))
    &&& p[0] == b'[' && p[i + 1] == b'-' && p[i + 3] == b']'
    &&& range_letter(p[i]) && range_letter(p[i + 2]) && p[i] <= p[i + 2]
}

#[inline(always)]
fn simple_range(p: &[u8], c: i32, f: i32) -> (r: Option<bool>)
    ensures r == if simple_range_pattern(p@) {
        let i = range_start(p@);
        let lo = p@[i] as i32;
        let hi = p@[i + 2] as i32;
        Some(((lo <= c <= hi) || (lo <= f <= hi)) != (p.len() == 6))
    } else { None },
{
    let invert = p.len() == 6;
    if !(p.len() == 5 || (invert && matches!(at(p, 1), b'!' | b'^'))) { return None; }
    let i = if invert { 2 } else { 1 };
    let lo = at(p, i);
    let hi = at(p, i + 2);
    if at(p, 0) != b'[' || at(p, i + 1) != b'-' || at(p, i + 3) != b']'
        || !ascii_range_letter(lo) || !ascii_range_letter(hi) || lo > hi
    { return None; }
    // For an ascending range the separate endpoint tests add no matches.
    let hit = in_codepoint_range(c, lo as i32, hi as i32) || in_codepoint_range(f, lo as i32, hi as i32);
    Some(hit != invert)
}
}
#[inline(never)]
fn class(p: &[u8], c: i32, f: i32) -> bool {
    if p.len() > 15 {
        return false;
    }
    let name = class_name(p);
    let (at, cells) = caller::cells_of(&name);
    let tag = unsafe { wctype(at, cells) };
    iswctype(c as u32, tag) != 0 || iswctype(f as u32, tag) != 0
}
#[inline(never)]
fn set(p: &[u8], c: i32, f: i32, named: bool) -> bool {
    if named {
        return class(p.get(3..p.len().saturating_sub(3)).unwrap_or(&[]), c, f);
    }
    if let Some(hit) = simple_range(p, c, f) {
        return hit;
    }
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
        if at(p, i) == b'['
            && let Some((kind, j)) = special(p, i)
        {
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
verus! {
#[inline(always)]
fn direct_literal(w: i32, c: i32, folding: bool) -> (r: Option<bool>)
    ensures r == if w == c { Some(true) } else if !folding || c < 0 { Some(false) } else { None },
{
    if w == c { return Some(true); }
    if !folding || c < 0 { Some(false) } else { None }
}
}
#[inline(always)]
fn accepts(k: Key, p: &[u8], c: i32, flags: i32) -> bool {
    match k {
        Key::One => true,
        Key::Literal(w) => match direct_literal(w, c, flags & FOLD != 0) {
            Some(r) => r,
            None => w == fold(c, flags),
        },
        Key::Set | Key::NamedClass => set(p, c, fold(c, flags), k == Key::NamedClass),
        _ => false,
    }
}
verus! {
spec fn ascii_literal(b: u8) -> bool {
    0 < b < 128 && b != b'*' && b != b'?' && b != b'[' && b != b'\\'
}

spec fn matching_byte(p: Seq<u8>, s: Seq<u8>, i: int) -> bool {
    &&& 0 <= i < p.len() && i < s.len()
    &&& ascii_literal(p[i]) && p[i] == s[i]
}

// Stop before a token or character that must take the locale-aware path.
#[inline(always)]
fn literal_prefix(p: &[u8], s: &[u8], folding: bool) -> (r: (usize, bool))
    ensures r.0 <= p.len() && r.0 <= s.len(),
        forall|i: int| 0 <= i < r.0 ==> #[trigger] matching_byte(p@, s@, i),
        !matching_byte(p@, s@, r.0 as int),
        r.1 == (!folding && r.0 < p.len() && r.0 < s.len()
            && ascii_literal(p@[r.0 as int]) && 0 < s@[r.0 as int] < 128
            && p@[r.0 as int] != s@[r.0 as int]),
{
    let mut i = 0;
    while i < p.len() && i < s.len()
        invariant i <= p.len() && i <= s.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] matching_byte(p@, s@, j),
        decreases p.len() - i,
    {
        let b = *caller::at(p, i);
        if b == 0 || b >= 128 || b == b'*' || b == b'?' || b == b'[' || b == b'\\' {
            return (i, false);
        }
        let c = *caller::at(s, i);
        if b != c {
            return (i, !folding && c != 0 && c < 128);
        }
        assert(matching_byte(p@, s@, i as int));
        i += 1;
    }
    (i, false)
}
}
fn anchored(mut p: &[u8], mut s: &[u8], flags: i32) -> bool {
    let (n, miss) = literal_prefix(p, s, flags & FOLD != 0);
    if miss {
        return false;
    }
    p = p.get(n..).unwrap_or(&[]);
    s = s.get(n..).unwrap_or(&[]);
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
        if j == p.len() && n == s.len() {
            return true;
        }
        p = p.get(j..).unwrap_or(&[]);
        s = s.get(n..).unwrap_or(&[]);
    }
}
/// The length of the match of a piece at the start of `s`. An error is the end of `s`: no later
/// start has more characters, so the piece fits nowhere.
fn interior(mut p: &[u8], s: &[u8], flags: i32) -> Result<Option<usize>, ()> {
    let (mut pos, miss) = literal_prefix(p, s, flags & FOLD != 0);
    if miss {
        return Ok(None);
    }
    p = p.get(pos..).unwrap_or(&[]);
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
    let (n, miss) = literal_prefix(p, s, flags & FOLD != 0);
    if miss {
        return false;
    }
    p = p.get(n..).unwrap_or(&[]);
    s = s.get(n..).unwrap_or(&[]);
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
        if j == p.len() && n == s.len() {
            return true;
        }
        p = p.get(j..).unwrap_or(&[]);
        s = s.get(n..).unwrap_or(&[]);
    }
    // Find the anchored suffix, then fit the intervening pieces in order.
    let (mut pos, mut suffix, mut width) = (0, 0, 0);
    while pos < p.len() {
        (pos, width) = suffix_run(p, pos, width);
        if pos == p.len() {
            break;
        }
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
verus! {
spec fn one_token_byte(b: u8, stop: u8) -> bool {
    b < 128 && b != stop && b != b'[' && b != b'\\'
}

// ASCII tokens that neither start a bracket or escape nor end this scan.
#[inline(always)]
fn plain_tokens(p: &[u8], start: usize, stop: u8) -> (end: usize)
    requires start <= p.len(),
    ensures start <= end <= p.len(),
        end < p.len() ==> !one_token_byte(p@[end as int], stop),
        forall|i: int| start <= i < end ==> one_token_byte(#[trigger] p@[i], stop),
{
    let mut i = start;
    while i < p.len()
        invariant start <= i <= p.len(),
            forall|j: int| start <= j < i ==> one_token_byte(#[trigger] p@[j], stop),
        decreases p.len() - i,
    {
        let b = *caller::at(p, i);
        if b >= 128 || b == stop || b == b'[' || b == b'\\' { return i; }
        i += 1;
    }
    i
}

#[inline(always)]
fn suffix_run(p: &[u8], start: usize, width: usize) -> (r: (usize, usize))
    requires width <= start <= p.len(),
    ensures start <= r.0 <= p.len(), r.1 == width + (r.0 - start), r.1 <= r.0,
        r.0 < p.len() ==> !one_token_byte(p@[r.0 as int], b'*'),
        forall|i: int| start <= i < r.0 ==> one_token_byte(#[trigger] p@[i], b'*'),
{
    let end = plain_tokens(p, start, b'*');
    (end, width + (end - start))
}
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
            pos = plain_tokens(p, pos, b'/');
            let Some(rest) = p.get(pos..) else { break };
            match rest.first() {
                None => break,
                Some(b'/') => {
                    sep = 1;
                    break;
                }
                _ => {}
            }
            let (k, n) = token(rest, flags);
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
verus! {
/// # Safety
/// Both C strings remain readable and unchanged for the returned views.
#[inline(always)]
unsafe fn input_views<'a>(p: *const u8, s: *const u8) -> (r: (&'a [u8], &'a [u8]))
    requires caller::pointing(p as *mut u8), caller::pointing(s as *mut u8),
    ensures
        forall|i: int| 0 <= i < r.0.len() ==> #[trigger] r.0@[i] != 0,
        forall|i: int| 0 <= i < r.1.len() ==> #[trigger] r.1@[i] != 0,
{
    // SAFETY: the caller supplies two live C strings; overlapping reads are allowed.
    unsafe { (caller::measured(p), caller::measured(s)) }
}
}
/// # Safety
/// Both pointers identify complete readable C strings that remain unchanged during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn fnmatch(p: *const c_char, s: *const c_char, flags: i32) -> i32 {
    // SAFETY: the C caller supplies both input strings.
    let (a, b) = unsafe { input_views(p.cast(), s.cast()) };
    i32::from(!run(a, b, flags))
}
