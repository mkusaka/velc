//! Wide calendar formatting uses the same LC_TIME data as strftime.
use super::{Out, Tm, expansion, name_text, slot, terminator};
use core::ffi::{c_char, c_void};
use core::ptr::null_mut;
use vstd::prelude::*;
unsafe extern "C" {
    fn wcstoul(s: *const i32, end: *mut *mut i32, base: i32) -> usize;
    fn __velc_current_zone_name(p: *const c_char) -> *const c_char;
    fn mbstowcs(dst: *mut i32, s: *const c_char, n: usize) -> usize;
}
core::arch::global_asm!(".weak wcsftime_l", ".set wcsftime_l,__wcsftime_l");
verus! {
fn field_width(c:i32, width:usize, consumed:bool)->(r:usize)
    ensures
        r==if c==67||c==70||c==71||c==89 {if width==0&&consumed {1usize}else{width}}else{0usize},
{
    if c==67||c==70||c==71||c==89 {
        if width==0&&consumed {1}else{width}
    }else{0}
}
fn year_prefix(y:i32, plus:bool, width:usize)->(r:(i32,usize))
    requires width>0,
    ensures r.0==if y < -1900 {45i32}else if plus&&y>=8100 {43i32}else{0i32},
        r.1 as int==width as int-if r.0==0 {0int}else{1int},
{
    if y < -1900 {(45,width-1)} else if plus&&y>=8100 {(43,width-1)} else {(0,width)}
}
}
struct WideOut {
    dst: *mut i32,
    cap: usize,
    used: usize,
}
impl WideOut {
    fn push(&mut self, c: i32) -> bool {
        if let Some(i) = slot(self.used, self.cap) {
            unsafe {
                self.dst.add(i).write(c);
            }
            self.used = i + 1;
            true
        } else {
            false
        }
    }
    fn finish(&self) {
        if let Some(i) = terminator(self.used, self.cap) {
            unsafe {
                self.dst.add(i).write(0);
            }
        }
    }
}
/// # Safety
/// Live writable wchar_t[*n*], disjoint NUL-terminated wchar_t format and
/// initialized calendar fields. A zone name used by %Z is validated against runtime-owned names.
/// The locale is null for the calling thread's one, or a live object.
#[unsafe(no_mangle)]
unsafe extern "C" fn __wcsftime_l(
    dst: *mut i32,
    n: usize,
    mut f: *const i32,
    tm: *const Tm,
    loc: *mut c_void,
) -> usize {
    let mut out = WideOut {
        dst,
        cap: n,
        used: 0,
    };
    'format: while out.used < n {
        let ch = unsafe { f.read() };
        if ch == 0 {
            out.finish();
            return out.used;
        }
        f = unsafe { f.add(1) };
        if ch != 37 {
            out.push(ch);
            continue;
        }
        let mut c = unsafe { f.read() };
        let mut pad = 0;
        if matches!(c, 45 | 95 | 48) {
            pad = c as u8;
            f = unsafe { f.add(1) };
            c = unsafe { f.read() };
        }
        let plus = c == 43;
        if plus {
            f = unsafe { f.add(1) };
        }
        let mut next = null_mut();
        let parsed = unsafe { wcstoul(f, &mut next, 10) };
        c = unsafe { next.read() };
        let width = field_width(c, parsed, !core::ptr::eq(f, next));
        f = next;
        if matches!(c, 69 | 79) {
            f = unsafe { f.add(1) };
            c = unsafe { f.read() };
        }
        let Ok(key) = u8::try_from(c) else {
            break;
        };
        let mut bytes = [0u8; 100];
        let source = if key == b'Z' && unsafe { (*tm).dst >= 0 } {
            unsafe { __velc_current_zone_name((*tm).zone) }
        } else if let Some(name) = name_text(tm, key, loc) {
            name
        } else {
            let mut part = Out {
                p: bytes.as_mut_ptr().cast(),
                n: 99,
                u: 0,
            };
            if !expansion(&mut part, tm, key, pad, loc) {
                break;
            }
            bytes.as_ptr().cast()
        };
        let mut wide = [0i32; 100];
        let count = unsafe { mbstowcs(wide.as_mut_ptr(), source, 100) };
        let Some(mut text) = wide.get(..count) else {
            return 0;
        };
        if width != 0 {
            while matches!(text, [43 | 45, ..] | [48, _, ..]) {
                text = &text[1..];
            }
            let (sign, width) = year_prefix(unsafe { (*tm).yr }, plus, width);
            if sign != 0 && !out.push(sign) {
                break;
            }
            for _ in 0..width.saturating_sub(text.len()) {
                if !out.push(48) {
                    break 'format;
                }
            }
        }
        for &w in text {
            if !out.push(w) {
                break 'format;
            }
        }
        f = unsafe { f.add(1) };
    }
    out.finish();
    0
}
/// # Safety
/// Same C buffer and calendar contracts as __wcsftime_l.
#[unsafe(no_mangle)]
unsafe extern "C" fn wcsftime(dst: *mut i32, n: usize, f: *const i32, tm: *const Tm) -> usize {
    unsafe { __wcsftime_l(dst, n, f, tm, null_mut()) }
}
