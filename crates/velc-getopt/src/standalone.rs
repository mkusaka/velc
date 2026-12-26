#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr::{null, null_mut},
};
use vstd::prelude::*;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-mb/src/translate.rs"]
mod translate;
use caller::{Cells, look, string};
#[cfg(verus_keep_ghost)]
use caller::{ends, holds, pointing};
use translate::{LC_MESSAGES, translated};
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
use caller::{Text, at, at_mut};
type S = *mut c_char;
type Av = *const S;
#[repr(C)]
pub struct OptionSpec {
    name: S,
    has_arg: c_int,
    flag: *mut c_int,
    val: c_int,
}
#[unsafe(no_mangle)]
pub static mut optarg: S = null_mut();
#[unsafe(no_mangle)]
pub static mut optind: c_int = 1;
#[unsafe(no_mangle)]
pub static mut opterr: c_int = 1;
#[unsafe(no_mangle)]
pub static mut optopt: c_int = 0;
#[unsafe(no_mangle)]
pub static mut __optpos: c_int = 0;
#[unsafe(no_mangle)]
pub static mut __optreset: c_int = 0;
core::arch::global_asm!(
    ".weak optreset",
    ".set optreset,__optreset",
    ".weak __posix_getopt",
    ".set __posix_getopt,getopt"
);
unsafe extern "C" {
    static stderr: *mut c_void;
    fn flockfile(f: *mut c_void);
    fn funlockfile(f: *mut c_void);
    fn fputs(s: *const c_char, f: *mut c_void) -> c_int;
    fn fwrite(s: *const c_void, size: usize, n: usize, f: *mut c_void) -> usize;
    fn putc(c: c_int, f: *mut c_void) -> c_int;
    fn mbtowc(d: *mut i32, s: *const c_char, n: usize) -> c_int;
}
verus! {
#[inline(always)]
fn required(arity:i32,attached:bool)->(r:bool)
    ensures r == (arity == 1 || arity == 2 && attached)
{ arity == 1 || arity == 2 && attached }
#[inline(always)]
fn error_code(colon:bool,missing:bool)->(r:i32)
    ensures r == if colon && missing {58i32} else {63i32}
{ if colon && missing {58i32} else {63i32} }
#[inline(always)]
fn next_index(i:i32,increment:bool)->(r:i32)
    requires 0 <= i < i32::MAX
    ensures r == i + if increment {1int} else {0int}
{ if increment {i+1} else {i} }
#[inline(always)]
fn rotated_index(index:i32,skipped:i32,resumed:i32)->(r:i32)
    requires 0 <= skipped <= resumed <= index <= i32::MAX
    ensures r == skipped + index - resumed, skipped <= r <= index
{ skipped + (index-resumed) }
#[inline(always)]
fn mode(c:u8)->(r:i32)
    ensures r == if c == 45 {1i32} else if c == 43 {2i32} else {0i32}
{ if c==b'-' {1} else if c==b'+' {2} else {0} }
#[inline(always)]
fn selected(matches:u32,collision:bool)->(r:bool)
    ensures r == (matches == 1 && !collision)
{ matches==1 && !collision }

#[inline(always)]
fn reset_state(index:i32,position:i32,reset:i32)->(r:(i32,i32,i32))
    ensures if index <= 0 || reset != 0 {r == (1i32,0i32,0i32)}
            else {r == (index,position,reset)}
{ if index<=0 || reset!=0 {(1,0,0)} else {(index,position,reset)} }

#[inline(always)]
fn short_position(position:i32,width:i32)->(r:i32)
    requires 0 <= width <= 4
    ensures r == if (if position == 0 {1int} else {position as int}) + width > i32::MAX as int
        { i32::MAX as int } else { (if position == 0 {1int} else {position as int}) + width }
{
    let p=if position==0 {1i32}else{position}; if p>i32::MAX-width {i32::MAX}else{p+width}
}

#[inline(always)]
fn consume_cluster(index:i32,end:i32,more:bool)->(r:(i32,i32))
    requires 0 <= index < i32::MAX
    ensures r == if more {(index,end)} else {((index+1) as i32,0i32)}
{ if more {(index,end)} else {(index+1,0)} }

#[inline(always)]
fn add_match(count:u32,matching:i32)->(r:u32)
    requires count<=2, 0<=matching<=2
    ensures r <= 2, r == if matching==2 {1u32}
        else if matching==1 && count < 2 {(count+1) as u32} else {count}
{ if matching==2 {1} else if matching==1 && count<2 {count+1} else {count} }

#[inline(always)]
fn option_class(first:u8,second:u8,third:u8)->(r:i32)
    ensures r == if first!=45 {0i32} else if second==0 {1i32}
                 else if second==45 && third==0 {2i32} else {3i32}
{ if first!=45 {0} else if second==0 {1} else if second==45 && third==0 {2} else {3} }


/// The rights to a string with `n` characters before its end.
spec fn reads(c:Cells<u8>,p:S,n:int) -> bool {
    holds(c,p as *mut u8,n+1) && ends(c,n) && n<isize::MAX
}
/// Character `k`.
spec fn char_at(c:Cells<u8>,k:int) -> u8 { c.map[k].value() }

#[inline(always)]
fn token_width(p:S,Ghost(len):Ghost<int>,Tracked(c):Tracked<&Cells<u8>>) -> (r:usize)
    requires reads(*c,p,len)
    ensures r <= len, char_at(*c,r as int) == 0 || char_at(*c,r as int) == 61,
        forall |k:int| 0 <= k < r ==> #[trigger] char_at(*c,k) != 0 && char_at(*c,k) != 61
{
    // SAFETY: the contract.
    let p=unsafe {Text::bytes(token)};
    let mut left=p.again();
    let mut i=0;
    loop
        invariant reads(*c,p,len), i <= len,
            forall |k:int| 0 <= k < i ==> #[trigger] char_at(*c,k) != 0 && char_at(*c,k) != 61
        decreases len-i
    {
        let b=*look(p as *const u8,i,Ghost(len+1),Tracked(c));
        if b==0 || b==61 {return i;}
        i+=1;
        proof {assert(left.rest()=~=p.rest().skip(i as int));}
    }
}

spec fn starts(a:Seq<u8>,n:int,b:Seq<u8>)->bool {
    n <= a.len() && n <= b.len() && forall |k:int| 0 <= k < n ==> #[trigger] a[k] == b[k]
}

/// Whether the first `n` bytes of `p` start the name (1) or are all of it (2).
#[inline(always)]
fn prefix_kind(p:S,n:usize,name:S,Ghost(la):Ghost<int>,Ghost(lb):Ghost<int>,
    Tracked(a):Tracked<&Cells<u8>>,Tracked(b):Tracked<&Cells<u8>>) -> (r:i32)
    requires reads(*a,p,la), reads(*b,name,lb), n <= la,
    ensures (r != 0) == (n <= lb && forall |k:int| 0 <= k < n ==> #[trigger] char_at(*a,k) == char_at(*b,k)),
            (r == 2) == (r != 0 && char_at(*b,n as int) == 0), 0 <= r <= 2
{
    let ghost a=p.rest();
    let ghost b=name.rest();
    let mut left=p.again();
    let mut right=name.again();
    let mut j=0;
    while j<n
        invariant reads(*a,p,la), reads(*b,name,lb), j <= n <= la, j <= lb,
            forall |k:int| 0 <= k < j ==> #[trigger] char_at(*a,k) == char_at(*b,k)
        decreases n-j
    {
        if *look(p as *const u8,j,Ghost(la+1),Tracked(a)) != *look(name as *const u8,j,Ghost(lb+1),Tracked(b)) {
            assert(char_at(*a,j as int) != char_at(*b,j as int));
            return 0;
        }
        assert(char_at(*a,j as int) != 0);
        j+=1;
        proof {assert(left.rest()=~=a.skip(j as int)); assert(right.rest()=~=b.skip(j as int));}
    }
    if *look(name as *const u8,j,Ghost(lb+1),Tracked(b))==0 {2}else{1}
}

struct Token<'a> { p:S, n:usize, len:Ghost<int>, cells:Tracked<&'a Cells<u8>> }

spec fn well_formed(t:Token<'_>)->bool {
    reads(*t.cells@,t.p,t.len@) && t.n <= t.len@
}

/// # Safety
/// `name` is a string.
#[inline(always)]
unsafe fn long_match(t:&Token<'_>,name:S)->i32
    requires well_formed(*t), pointing(name as *mut u8),
{
    // SAFETY: the contract.
    let (len,cells)=unsafe {string(name as *const u8)};
    prefix_kind(t.p,t.n,name,t.len,len,t.cells,cells)
}

/// # Safety
/// `token` is a string that nobody changes during `'a`.
#[inline(always)]
unsafe fn token_size<'a>(token:S)->(t:Token<'a>)
    requires pointing(token as *mut u8),
    ensures well_formed(t)
{
    // SAFETY: the contract.
    let (len,cells)=unsafe {string(token as *const u8)};
    let n=token_width(token,len,cells);
    Token {p:token,n,len,cells}
}

}

/// # Safety
/// `p` is a string of the C caller, as `Text::bytes` says.
#[inline(always)]
unsafe fn text<'a>(p: S) -> Text<'a, u8> {
    // SAFETY: the contract.
    unsafe { Text::bytes(p.cast()) }
}
#[inline(always)]
unsafe fn byte(p: S, i: usize) -> u8 {
    unsafe { *p.cast::<u8>().add(i) }
}
#[inline(always)]
unsafe fn slot(a: Av, i: i32) -> S {
    unsafe { *a.add(i as usize) }
}
unsafe fn mode_ptr(s: S) -> i32 {
    // SAFETY: the caller passes a string.
    mode(*unsafe { text(s) }.peek())
}
unsafe fn reset() {
    unsafe {
        (optind, __optpos, __optreset) = reset_state(optind, __optpos, __optreset);
    }
}
unsafe fn diagnostics(av: Av, what: &'static CStr, p: S, n: usize) {
    // SAFETY: the caller passes n readable bytes; argv entries and the
    // translated message are C strings.
    unsafe {
        let what = translated(what, LC_MESSAGES, null());
        let a = slot(av, 0);
        flockfile(stderr);
        let _ = (a.is_null() || fputs(a, stderr) >= 0)
            && fputs(what, stderr) >= 0
            && fwrite(p.cast(), 1, n, stderr) == n
            && putc(10, stderr) >= 0;
        funlockfile(stderr);
    }
}
const UNKNOWN: &CStr = c": unrecognized option: ";
const MISSING: &CStr = c": option requires an argument: ";
const EXTRA: &CStr = c": option does not take an argument: ";
const AMBIG: &CStr = c": option is ambiguous: ";
/// One character in the calling thread's encoding. An invalid sequence is a
/// single replacement character, and the terminator has length zero.
unsafe fn character(p: S) -> (i32, usize) {
    let mut c = 0;
    // SAFETY: the caller passes a C string; mbtowc stops at its terminator.
    match unsafe { mbtowc(&mut c, p, 4) } {
        n if n < 0 => (0xfffd, 1),
        n => (c, n as usize),
    }
}
unsafe fn short(argc: i32, av: Av, s: S) -> i32 {
    unsafe {
        if optind >= argc {
            return -1;
        }
        let p = slot(av, optind);
        if p.is_null() {
            return -1;
        }
        let m = mode_ptr(s);
        match kind(text(p)) {
            0 => {
                if m == 1 {
                    optarg = p;
                    optind = next_index(optind, true);
                    return 1;
                }
                return -1;
            }
            1 => return -1,
            2 => {
                optind = next_index(optind, true);
                return -1;
            }
            _ => {}
        }
        let pos = if __optpos == 0 { 1 } else { __optpos };
        let option = p.add(pos as usize);
        let (c, w) = character(option);
        let end = short_position(__optpos, w as i32);
        let more = byte(p, end as usize) != 0;
        (optind, __optpos) = consume_cluster(optind, end, more);
        let spec = s.add(usize::from(m != 0));
        let colon = byte(spec, 0) == b':';
        let mut at = 0;
        // An invalid sequence in the specification names no option.
        let found = loop {
            let mut d = 0;
            let k = mbtowc(&mut d, spec.add(at), 4);
            at += k.max(1) as usize;
            if k == 0 || (k > 0 && c == d) {
                break k != 0;
            }
        };
        if !found || c == b':' as i32 {
            optopt = c;
            if !colon && opterr != 0 {
                diagnostics(av, UNKNOWN, option, w);
            }
            return b'?' as i32;
        }
        if byte(spec, at) == b':' {
            optarg = null_mut();
            let arity = if byte(spec, at + 1) == b':' { 2 } else { 1 };
            if required(arity, more) {
                let arg = slot(av, optind);
                if more {
                    optarg = arg.add(end as usize);
                    __optpos = 0;
                } else {
                    optarg = arg;
                }
                optind = optind.saturating_add(1);
                // The count decides, not the end of the vector.
                if optind > argc {
                    optopt = c;
                    if !colon && opterr != 0 {
                        diagnostics(av, MISSING, option, w);
                    }
                    return error_code(colon, true);
                }
            }
        }
        c
    }
}
/// # Safety
/// C getopt argument and global serialization contracts.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getopt(argc: c_int, av: Av, s: S) -> c_int {
    unsafe {
        reset();
        short(argc, av, s)
    }
}

unsafe fn core_long(
    argc: i32,
    av: Av,
    s: S,
    options: *const OptionSpec,
    idx: *mut i32,
    only: bool,
) -> i32 {
    unsafe {
        optarg = null_mut();
        let p = slot(av, optind);
        if !options.is_null() && kind(text(p)) > 1 {
            let dbl = byte(p, 1) == b'-';
            if (dbl && byte(p, 2) != 0) || (!dbl && only) {
                let start = p.add(1);
                let token = start.add(usize::from(dbl));
                let colon = byte(s, usize::from(mode_ptr(s) != 0)) == b':';
                let (parsed, n) = token_width(token.cast());
                let mut count = 0u32;
                let mut pick = 0usize;
                let mut j = 0usize;
                loop {
                    let entry = &*options.add(j);
                    if entry.name.is_null() {
                        break;
                    }
                    let matching = prefix_kind(&parsed, n, &text(entry.name));
                    if matching != 0 {
                        pick = j;
                        count = add_match(count, matching);
                        if matching == 2 {
                            break;
                        }
                    }
                    j += 1;
                }
                let mut collision = false;
                // As in musl the name may include the second dash.
                let length = n + usize::from(dbl);
                if count == 1
                    && only
                    && mbtowc(null_mut(), start, 4) == length.min(i32::MAX as usize) as i32
                {
                    collision = occurs(&text(start), length, &text(s));
                }
                if selected(count, collision) {
                    let entry = &*options.add(pick);
                    optind = next_index(optind, true);
                    if byte(token, n) == b'=' {
                        if entry.has_arg == 0 {
                            optopt = entry.val;
                            if !colon && opterr != 0 {
                                diagnostics(av, EXTRA, entry.name, text(entry.name).slice().len());
                            }
                            return b'?' as i32;
                        }
                        optarg = token.add(n + 1);
                    } else if required(entry.has_arg, false) {
                        optarg = slot(av, optind);
                        if optarg.is_null() {
                            optopt = entry.val;
                            if !colon && opterr != 0 {
                                diagnostics(
                                    av,
                                    MISSING,
                                    entry.name,
                                    text(entry.name).slice().len(),
                                );
                            }
                            return error_code(colon, true);
                        }
                        optind = next_index(optind, true);
                    }
                    if !idx.is_null() {
                        *idx = pick as i32;
                    }
                    if !entry.flag.is_null() {
                        *entry.flag = entry.val;
                        return 0;
                    }
                    return entry.val;
                }
                if dbl {
                    optopt = 0;
                    if !colon && opterr != 0 {
                        diagnostics(
                            av,
                            if count != 0 { AMBIG } else { UNKNOWN },
                            token,
                            text(token).slice().len(),
                        );
                    }
                    optind = next_index(optind, true);
                    return b'?' as i32;
                }
            }
        }
        short(argc, av, s)
    }
}

unsafe fn long_impl(
    argc: i32,
    av: Av,
    s: S,
    options: *const OptionSpec,
    idx: *mut i32,
    only: bool,
) -> i32 {
    unsafe {
        reset();
        if optind >= argc || slot(av, optind).is_null() {
            return -1;
        }
        let skipped = optind;
        if mode_ptr(s) == 0 {
            let mut i = skipped;
            loop {
                if i >= argc {
                    return -1;
                }
                let p = slot(av, i);
                if p.is_null() {
                    return -1;
                }
                if kind(text(p)) > 1 {
                    break;
                }
                i = next_index(i, true);
            }
            optind = i;
        }
        let resume = optind;
        let r = core_long(argc, av, s, options, idx, only);
        if resume > skipped {
            // Missing short operand can set optind one beyond argc; argv[argc]
            // is then its documented NULL sentinel.
            // SAFETY: the caller lets this function change the vector.
            let list = core::slice::from_raw_parts_mut(av.cast_mut(), optind as usize);
            permute(list, skipped as usize, resume as usize);
            optind = rotated_index(optind, skipped, resume);
        }
        r
    }
}
/// # Safety
/// C getopt_long argument and global serialization contracts; argv writable for permutation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getopt_long(
    argc: c_int,
    av: Av,
    s: S,
    options: *const OptionSpec,
    idx: *mut c_int,
) -> c_int {
    unsafe { long_impl(argc, av, s, options, idx, false) }
}
/// # Safety
/// C getopt_long_only argument and global serialization contracts; argv writable for permutation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getopt_long_only(
    argc: c_int,
    av: Av,
    s: S,
    options: *const OptionSpec,
    idx: *mut c_int,
) -> c_int {
    unsafe { long_impl(argc, av, s, options, idx, true) }
}
