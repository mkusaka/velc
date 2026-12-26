#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr::{null, null_mut},
};
use vstd::prelude::*;
#[path = "../../velc-mb/src/translate.rs"]
mod translate;
use translate::{LC_MESSAGES, translated};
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


uninterp spec fn bytes(p:S) -> Seq<u8>;
spec fn terminates(v:Seq<u8>) -> bool {
    0 < v.len() <= isize::MAX as int && v[v.len()-1] == 0
    && forall |k:int| 0 <= k < v.len()-1 ==> #[trigger] v[k] != 0
}

#[verifier::external_body]
#[inline(always)]
unsafe fn view(_p:S) -> (r:Ghost<Seq<u8>>)
    ensures r@ == bytes(_p), terminates(r@)
{ Ghost(bytes(_p)) }

#[verifier::external_body]
#[inline(always)]
unsafe fn read_at(p:S,k:usize,Ghost(v):Ghost<Seq<u8>>) -> (r:u8)
    requires v == bytes(p), k < v.len()
    ensures r == v[k as int]
{ unsafe { byte(p,k) } }

#[inline(always)]
unsafe fn token_width(p:S,Ghost(v):Ghost<Seq<u8>>) -> (r:usize)
    requires v == bytes(p), terminates(v)
    ensures r < v.len(), v[r as int] == 0 || v[r as int] == 61,
        forall |k:int| 0 <= k < r ==> #[trigger] v[k] != 0 && v[k] != 61
{
    let mut i=0;
    loop
        invariant v == bytes(p), terminates(v), i < v.len(),
            forall |k:int| 0 <= k < i ==> #[trigger] v[k] != 0 && v[k] != 61
        decreases v.len()-i
    {
        let b=unsafe {read_at(p,i,Ghost(v))};
        if b==0 || b==61 {return i;}
        assert(i+1 < v.len());
        i+=1;
    }
}

#[inline(always)]
unsafe fn prefix_kind(p:S,n:usize,name:S,Ghost(a):Ghost<Seq<u8>>,Ghost(b):Ghost<Seq<u8>>) -> (r:i32)
    requires a == bytes(p), b == bytes(name), terminates(a), terminates(b), n < a.len(),
             forall |k:int| 0 <= k < n ==> #[trigger] a[k] != 0
    ensures (r != 0) == (n < b.len() && forall |k:int| 0 <= k < n ==> #[trigger] a[k] == b[k]),
            (r == 2) == (r != 0 && b[n as int] == 0), 0 <= r <= 2
{
    let mut j=0;
    while j<n
        invariant a == bytes(p), b == bytes(name), terminates(a), terminates(b),
            j <= n < a.len(), j < b.len(),
            forall |k:int| 0 <= k < n ==> #[trigger] a[k] != 0,
            forall |k:int| 0 <= k < j ==> #[trigger] a[k] == b[k]
        decreases n-j
    {
        if unsafe {read_at(p,j,Ghost(a))} != unsafe {read_at(name,j,Ghost(b))} {
            assert(a[j as int] != b[j as int]);
            return 0;
        }
        assert(a[j as int] != 0);
        assert(b[j as int] != 0);
        assert(j+1 < b.len());
        j+=1;
    }
    if unsafe {read_at(name,j,Ghost(b))}==0 {2}else{1}
}

struct Token { p:S, n:usize, model:Ghost<Seq<u8>> }

spec fn well_formed(t:Token)->bool {
    t.model@ == bytes(t.p) && terminates(t.model@) && t.n < t.model@.len() &&
    forall |k:int| 0 <= k < t.n ==> #[trigger] t.model@[k] != 0
}

#[inline(always)]
unsafe fn long_match(t:&Token,name:S)->i32
    requires well_formed(*t)
{
    let Ghost(b)=unsafe {view(name)};
    unsafe { prefix_kind(t.p,t.n,name,t.model,Ghost(b)) }
}

#[inline(always)]
unsafe fn token_size(token:S)->(t:Token)
    ensures well_formed(t)
{
    let Ghost(a)=unsafe {view(token)};
    let n=unsafe { token_width(token,Ghost(a)) };
    Token {p:token,n,model:Ghost(a)}
}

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
    mode(unsafe { byte(s, 0) })
}
unsafe fn reset() {
    unsafe {
        (optind, __optpos, __optreset) = reset_state(optind, __optpos, __optreset);
    }
}
unsafe fn size(p: S) -> usize {
    unsafe {
        let mut i = 0;
        while byte(p, i) != 0 {
            i += 1;
        }
        i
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
        let first = byte(p, 0);
        let second = if first == b'-' { byte(p, 1) } else { 0 };
        let third = if second == b'-' { byte(p, 2) } else { 0 };
        match option_class(first, second, third) {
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
        if !options.is_null() && byte(p, 0) == b'-' && byte(p, 1) != 0 {
            let dbl = byte(p, 1) == b'-';
            if (dbl && byte(p, 2) != 0) || (!dbl && only) {
                let start = p.add(1);
                let token = start.add(usize::from(dbl));
                let colon = byte(s, usize::from(mode_ptr(s) != 0)) == b':';
                let parsed = token_size(token);
                let n = parsed.n;
                let mut count = 0u32;
                let mut pick = 0usize;
                let mut j = 0usize;
                loop {
                    let entry = &*options.add(j);
                    if entry.name.is_null() {
                        break;
                    }
                    let matching = long_match(&parsed, entry.name);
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
                    let mut i = 0;
                    while byte(s, i) != 0 {
                        let mut k = 0;
                        while k < length && byte(start, k) == byte(s, i + k) {
                            k += 1;
                        }
                        if k == length {
                            collision = true;
                            break;
                        }
                        i += 1;
                    }
                }
                if selected(count, collision) {
                    let entry = &*options.add(pick);
                    optind = next_index(optind, true);
                    if byte(token, n) == b'=' {
                        if entry.has_arg == 0 {
                            optopt = entry.val;
                            if !colon && opterr != 0 {
                                diagnostics(av, EXTRA, entry.name, size(entry.name));
                            }
                            return b'?' as i32;
                        }
                        optarg = token.add(n + 1);
                    } else if required(entry.has_arg, false) {
                        optarg = slot(av, optind);
                        if optarg.is_null() {
                            optopt = entry.val;
                            if !colon && opterr != 0 {
                                diagnostics(av, MISSING, entry.name, size(entry.name));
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
                            size(token),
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
                if byte(p, 0) == b'-' && byte(p, 1) != 0 {
                    break;
                }
                i = next_index(i, true);
            }
            optind = i;
        }
        let resume = optind;
        let r = core_long(argc, av, s, options, idx, only);
        if resume > skipped {
            let tail = optind - 1;
            // Missing short operand can set optind one beyond argc; argv[argc]
            // is then its documented NULL sentinel.
            let out = av.cast_mut();
            for _ in resume..optind {
                let last = slot(av, tail);
                for i in (skipped + 1..=tail).rev() {
                    *out.add(i as usize) = slot(av, i - 1);
                }
                *out.add(skipped as usize) = last;
            }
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
