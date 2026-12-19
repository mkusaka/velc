//! musl v1.2.6 compatibility: original public-domain fmtmsg by Isaac Dunham (2014).
use core::ffi::{c_char, c_int, c_long};
use vstd::prelude::*;

verus! {
#[inline(always)]
fn boundary(src: &[u8], start: usize) -> (end: usize)
    requires start <= src.len(),
    ensures start <= end <= src.len(), end < src.len() ==> src[end as int] == b':',
        forall |i: int| start <= i < end ==> src[i] != b':',
{
    let mut end = start;
    while end < src.len()
        invariant start <= end <= src.len(),
            forall |i: int| start <= i < end ==> src[i] != b':',
        decreases src.len() - end,
    {
        let Some(b) = src.get(end) else { return end; };
        if *b == b':' { return end; }
        end += 1;
    }
    end
}

spec fn equals(src: &[u8], start: usize, end: usize, k: &[u8]) -> bool {
    end - start == k.len()
        && forall |i: int| 0 <= i < k.len() ==> src[start + i] == k[i]
}

#[inline(always)]
fn word(src: &[u8], start: usize, end: usize, k: &[u8]) -> (yes: bool)
    requires start <= end <= src.len(),
    ensures yes <==> equals(src,start,end,k),
{
    if end - start != k.len() { return false; }
    let mut i = 0;
    while i < k.len()
        invariant start <= end <= src.len(), end - start == k.len(), i <= k.len(),
            forall |j: int| 0 <= j < i ==> src[start + j] == k[j],
        decreases k.len()-i,
    {
        let (Some(x), Some(y)) = (src.get(start + i), k.get(i)) else { return false; };
        if *x != *y { return false; }
        i += 1;
    }
    true
}

#[inline(always)]
fn token(src: &[u8], start: usize, end: usize) -> (r: u8)
    requires start <= end <= src.len(),
    ensures r==0 || r==1 || r==2 || r==4 || r==8 || r==16,
        r == if equals(src,start,end,b"label") {1u8}
            else if equals(src,start,end,b"severity") {2}
            else if equals(src,start,end,b"text") {4}
            else if equals(src,start,end,b"action") {8}
            else if equals(src,start,end,b"tag") {16} else {0},
{
    if word(src,start,end,b"label") {1}
    else if word(src,start,end,b"severity") {2}
    else if word(src,start,end,b"text") {4}
    else if word(src,start,end,b"action") {8}
    else if word(src,start,end,b"tag") {16} else {0}
}

#[inline(always)]
fn merge(mask: u8, field: u8) -> (r: u8)
    requires mask <= 31 && (field==1 || field==2 || field==4 || field==8 || field==16),
    ensures 0 < r <=31 && r==mask|field,
{
    assert((mask|field)>0 && (mask|field)<=31) by(bit_vector)
        requires mask<=31, field==1 || field==2 || field==4 || field==8 || field==16;
    mask|field
}

#[inline(always)]
fn parse(src: &[u8]) -> (r: u8)
    ensures 0 < r <=31 || r==255,
{
    let mut cursor=0;
    let mut mask=0;
    while cursor<src.len()
        invariant cursor<=src.len(), mask<=31,
        decreases src.len()-cursor,
    {
        let end=boundary(src,cursor);
        let found=token(src,cursor,end);
        if found==0 { return 255; }
        mask=merge(mask,found);
        if end==src.len() { break; }
        cursor=end+1;
    }
    if mask==0 { 255 } else { mask }
}

#[inline(always)]
fn route(mc: i64, console: bool) -> (r: bool)
    ensures r <==> (mc & (if console {512i64} else {256i64})) != 0,
{ (mc & if console {512} else {256}) != 0 }

#[inline(always)]
fn select(mask: u8, field: u8, present: bool) -> (r: bool)
    ensures r <==> present && mask & field != 0,
{ present && mask & field != 0 }

#[inline(always)]
fn severity_index(sev: i32) -> (r: usize)
    ensures r <=5, r == if 0<=sev<=4 {sev as usize} else {5},
{ match sev {0..=4 => sev as usize, _ => 5} }

#[inline(always)]
fn failed(result:i32) -> (bad:bool)
    ensures bad <==> result < 1,
{ result < 1 }

#[inline(always)]
fn status(console_bad: bool, print_bad: bool) -> (r: i32)
    ensures r == if console_bad {if print_bad {-1i32} else {4}} else {if print_bad {1} else {0}},
{ if console_bad {if print_bad {-1i32} else {4}} else {if print_bad {1} else {0}} }
}

unsafe extern "C" {
    fn getenv(s: *const c_char) -> *mut c_char;
    fn strlen(s: *const c_char) -> usize;
    fn open(s: *const c_char, flags: c_int, ...) -> c_int;
    fn dprintf(fd: c_int, f: *const c_char, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn __velc_cancel_mode_metadata(request: c_int, old: *mut c_int) -> c_int;
}

struct Message {
    label: *const c_char,
    severity: c_int,
    text: *const c_char,
    action: *const c_char,
    tag: *const c_char,
}

fn print(fd: c_int, m: &Message, mask: u8) -> bool {
    let label = select(mask, 1, !m.label.is_null());
    let severity = select(mask, 2, m.severity != 0);
    let text = select(mask, 4, !m.text.is_null());
    let action = select(mask, 8, !m.action.is_null());
    let tag = select(mask, 16, !m.tag.is_null());
    let empty = c"".as_ptr();
    let severity_text = match severity_index(m.severity) {
        0 => c"",
        1 => c"HALT: ",
        2 => c"ERROR: ",
        3 => c"WARNING: ",
        4 => c"INFO: ",
        _ => c"(null)",
    };
    failed(unsafe {
        dprintf(
            fd,
            c"%s%s%s%s%s%s%s%s\n".as_ptr(),
            if label { m.label } else { empty },
            if label { c": ".as_ptr() } else { empty },
            if severity {
                severity_text.as_ptr()
            } else {
                empty
            },
            if text { m.text } else { empty },
            if action {
                c"\nTO FIX: ".as_ptr()
            } else {
                empty
            },
            if action { m.action } else { empty },
            if action { c" ".as_ptr() } else { empty },
            if tag { m.tag } else { empty },
        )
    })
}

/// # Safety
/// Nonnull message fields and the getenv view are live C strings during the
/// call. Callers must not concurrently mutate any such storage. The optional
/// console side effects and formatting/descriptor errors follow the native
/// C routines; the fixture never opens a real console.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn fmtmsg(
    classification: c_long,
    label: *const c_char,
    severity: c_int,
    text: *const c_char,
    action: *const c_char,
    tag: *const c_char,
) -> c_int {
    let verb = unsafe { getenv(c"MSGVERB".as_ptr()) };
    let mut prior = 0;
    if unsafe { __velc_cancel_mode_metadata(1, &raw mut prior) } != 0 {
        return -1;
    }
    let m = Message {
        label,
        severity,
        text,
        action,
        tag,
    };
    let mut console_bad = false;
    if route(classification, true) {
        let fd = unsafe { open(c"/dev/console".as_ptr(), 1) };
        console_bad = if fd < 0 {
            true
        } else {
            let error = print(fd, &m, 255);
            unsafe { close(fd) };
            error
        };
    }
    let print_bad = if route(classification, false) {
        let mask = if verb.is_null() {
            255
        } else {
            let n = unsafe { strlen(verb) };
            parse(unsafe { core::slice::from_raw_parts(verb.cast::<u8>(), n) })
        };
        print(2, &m, mask)
    } else {
        false
    };
    let result = status(console_bad, print_bad);
    // The saved value is native metadata and therefore always admissible.
    // Pinned musl's state setter does not implicitly cancel on restoration.
    unsafe { __velc_cancel_mode_metadata(prior, core::ptr::null_mut()) };
    result
}
