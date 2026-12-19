//! Native BSD diagnostic frontends over the existing formatter and stderr.
use super::{__velc_raw_fputc, __velc_raw_fwrite, ERROR};
use core::{ffi::CStr, ffi::c_void, ptr, sync::atomic::Ordering};
use vstd::prelude::*;

unsafe extern "C" {
    static __progname: *const u8;
    fn vfprintf(stream: *const c_void, fmt: *const u8, args: *const c_void) -> i32;
    fn exit(status: i32) -> !;
}

verus! {
fn next_action(step:u8,format:bool,reason:bool)->(r:u8)
 ensures r == match step {
     0=>1, 1=>if format{2u8}else{4u8}, 2=>if reason{3u8}else{4u8}, 3=>4, _=>5,
 }, r<=5, step<5 ==> r>step
{
    match step {
       0=>1,
       1=>if format {2}else{4},
       2=>if reason {3}else{4},
       3=>4,
       _=>5,
    }
}
}

fn emit(fmt: *const u8, args: *const c_void, reason: bool) {
    let f = &ERROR;
    let _guard = f.lock.hold();
    // These diagnostics emit narrow bytes while keeping a preexisting
    // orientation intact, like the stderr perror adapter.
    let old = f.orientation.swap(-1, Ordering::Relaxed);
    let raw = ptr::from_ref(f).cast::<c_void>();
    let mut action = 0;
    while action < 5 {
        unsafe {
            match action {
                0 => {
                    let p = __progname;
                    let name = if p.is_null() {
                        b"(null)"
                    } else {
                        CStr::from_ptr(p.cast()).to_bytes()
                    };
                    __velc_raw_fwrite(name.as_ptr().cast(), 1, name.len(), raw);
                }
                1 | 3 => {
                    __velc_raw_fwrite(c": ".as_ptr().cast(), 1, 2, raw);
                }
                2 => {
                    vfprintf(raw, fmt, args);
                }
                _ if reason => {
                    // Pinned musl samples errno here, after the formatter.
                    super::perror::perror(ptr::null());
                }
                _ => {
                    __velc_raw_fputc(i32::from(b'\n'), raw);
                }
            }
        }
        action = next_action(action, !fmt.is_null(), reason);
    }
    f.orientation
        .store(if old == 0 { -1 } else { old }, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "C" fn vwarn(fmt: *const u8, args: *const c_void) {
    emit(fmt, args, true);
}
#[unsafe(no_mangle)]
extern "C" fn vwarnx(fmt: *const u8, args: *const c_void) {
    emit(fmt, args, false);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn verr(status: i32, fmt: *const u8, args: *const c_void) -> ! {
    vwarn(fmt, args);
    unsafe { exit(status) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn verrx(status: i32, fmt: *const u8, args: *const c_void) -> ! {
    vwarnx(fmt, args);
    unsafe { exit(status) }
}

unsafe extern "C" {
    fn __h_errno_location() -> *mut i32;
    fn hstrerror(code: i32) -> *const core::ffi::c_char;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn herror(prefix: *const core::ffi::c_char) {
    let f = &ERROR;
    let _guard = f.lock.hold();
    let old = f.orientation.swap(-1, Ordering::Relaxed);
    let raw = ptr::from_ref(f).cast::<c_void>();
    let render = |p: *const core::ffi::c_char| unsafe {
        let s = CStr::from_ptr(p).to_bytes();
        __velc_raw_fwrite(s.as_ptr().cast(), 1, s.len(), raw);
    };
    if !prefix.is_null() {
        render(prefix);
        render(c": ".as_ptr());
    }
    render(unsafe { hstrerror(__h_errno_location().read()) });
    unsafe { __velc_raw_fputc(i32::from(b'\n'), raw) };
    f.orientation
        .store(if old == 0 { -1 } else { old }, Ordering::Relaxed);
}

unsafe extern "C" {
    fn strsignal(number: i32) -> *const core::ffi::c_char;
    fn fprintf(f: *const c_void, format: *const core::ffi::c_char, ...) -> i32;
}
verus! {
fn signal_prefix(present:bool)->(r:u8)
 ensures r==if present{1u8}else{0u8}
{if present{1}else{0}}
fn signal_errno(result:i32,old:i32,current:i32)->(r:i32)
 ensures r==if result<0{current}else{old}
{if result<0{current}else{old}}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn psignal(number: i32, prefix: *const core::ffi::c_char) {
    let message = unsafe { strsignal(number) };
    let f = &ERROR;
    let _guard = f.lock.hold();
    let e = unsafe { super::__errno_location() };
    let saved = unsafe { e.read() };
    let old = f.orientation.swap(-1, Ordering::Relaxed);
    let (prefix, separator) = if signal_prefix(!prefix.is_null()) != 0 {
        (prefix, c": ".as_ptr())
    } else {
        (c"".as_ptr(), c"".as_ptr())
    };
    let r = unsafe {
        fprintf(
            ptr::from_ref(f).cast(),
            c"%s%s%s\n".as_ptr(),
            prefix,
            separator,
            message,
        )
    };
    unsafe { e.write(signal_errno(r, saved, e.read())) };
    f.orientation.store(old, Ordering::Relaxed);
}

// On Linux x86-64 siginfo_t starts with a signed 32-bit si_signo.
// The other fields are intentionally not inspected (pinned musl wrapper).
#[unsafe(no_mangle)]
unsafe extern "C" fn psiginfo(info: *const i32, prefix: *const core::ffi::c_char) {
    unsafe { psignal(info.read(), prefix) };
}
