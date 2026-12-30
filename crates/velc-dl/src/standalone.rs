#![no_std]
//! Error channel and static/dynamic dispatch for each native thread.
//! Only the native interpreter registers image operations, before user code.
//! A static program gets the static musl policy, never a host loader.
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_lock::alone::{Alone, Settled};
use vstd::prelude::*;

verus! {
#[repr(C)]
#[derive(Clone, Copy)]
struct ErrorState { allocated:usize, pending:bool }
#[inline(always)]
fn publish(old:ErrorState, ptr:usize)->(r:(ErrorState,usize))
    ensures r.0.pending, r.0.allocated==ptr, r.1==old.allocated
{
    (ErrorState {allocated:ptr,pending:true},old.allocated)
}
#[inline(always)]
fn consume(old:ErrorState, fallback:usize)->(r:(ErrorState,usize))
    ensures !r.0.pending, r.0.allocated==old.allocated,
        r.1==(if !old.pending {0} else if old.allocated==0 {fallback} else {old.allocated}),
        fallback!=0 ==> (r.1!=0)==old.pending
{
    let p=if !old.pending {0} else if old.allocated==0 {fallback} else {old.allocated};
    (ErrorState {allocated:old.allocated,pending:false},p)
}
#[inline(always)]
fn close_status(valid:bool)->(r:i32)
    ensures r==if valid {0i32} else {1i32}
{ if valid {0} else {1} }
#[inline(always)]
fn info_route(valid:bool, req:i32)->(r:i32)
    ensures r==(if !valid {-1} else if req==2 {0} else {1})
{
    if !valid {-1} else if req==2 {0} else {1}
}
#[allow(clippy::manual_range_contains)]
/// The bytes for a text of `length` and its end. Zero if printf cannot make it.
#[inline(always)]
fn bytes(length:i32)->(r:usize)
    ensures r==(if 0<=length<i32::MAX {length+1} else {0})
{
    if 0<=length && length<i32::MAX {length as usize+1} else {0}
}
#[inline(always)]
fn symbol_route(dynamic:bool, handle:usize, valid:bool)->(r:i32)
    ensures
        (r == 0) == (dynamic && (handle==0 || handle==usize::MAX || valid)),
        (r == 1) == !dynamic,
        (r == 2) == (dynamic && handle!=0 && handle!=usize::MAX && !valid)
{
    if !dynamic {1} else if handle==0 || handle==usize::MAX || valid {0} else {2}
}
}

unsafe extern "C" {
    fn snprintf(to: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
}
use velc_alloc::private::{free, malloc};
/// Record a message. Its memory is the library's own, as in musl: a malloc of
/// the program may itself look up symbols.
macro_rules! record {
    ($format:expr, $argument:expr) => {{
        let size = bytes(snprintf(ptr::null_mut(), 0, $format, $argument));
        let text: *mut c_char = if size != 0 {
            malloc(size).cast()
        } else {
            ptr::null_mut()
        };
        if !text.is_null() {
            snprintf(text, size, $format, $argument);
        }
        __velc_dl_post(text);
    }};
}

type Check = unsafe extern "C" fn(usize) -> bool;
type Find = unsafe extern "C" fn(usize, *const c_char, usize) -> usize;
// The interpreter registers both before it runs any code of the program.
static CHECK: Settled<Option<Check>> = Settled::new(None);
static FIND: Settled<Option<Find>> = Settled::new(None);
const _: () = {
    assert!(core::mem::size_of::<ErrorState>() == 16);
    assert!(core::mem::offset_of!(ErrorState, allocated) == 0);
};
fn diagnostic() -> *mut ErrorState {
    let tp: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("mov {}, fs:[0]",out(reg)tp,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tp = crate::arch::thread_record();
        }
        tp.add(272).cast()
    }
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".hidden __velc_dl_static",
    ".weak dlopen",
    ".set dlopen, __velc_dl_static",
    ".hidden __velc_dl_register",
    ".hidden __velc_dl_post",
    ".hidden __velc_dlsym",
    ".pushsection .text.dlsym,\"ax\",@progbits",
    ".globl dlsym",
    ".type dlsym,@function",
    "dlsym:",
    "mov rdx, [rsp]",
    "jmp __velc_dlsym",
    ".size dlsym, .-dlsym",
    ".popsection"
);
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".hidden __velc_dl_static",
    ".weak dlopen",
    ".set dlopen, __velc_dl_static",
    ".hidden __velc_dl_register",
    ".hidden __velc_dl_post",
    ".hidden __velc_dlsym",
    ".pushsection .text.dlsym,\"ax\",%progbits",
    ".globl dlsym",
    ".type dlsym,%function",
    "dlsym:",
    "mov x2, x30",
    "b __velc_dlsym",
    ".size dlsym, .-dlsym",
    ".popsection"
);

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_dl_register(check: Check, find: Find) {
    // SAFETY: the interpreter calls this while it is the only thread.
    let mut alone = unsafe { Alone::claim() };
    CHECK.set(&mut alone, Some(check));
    FIND.set(&mut alone, Some(find));
}

// Rendering must finish before releasing the previous diagnostic: a caller
// may pass an old error string as the next file or symbol argument.
// The text belongs to the thread now; null stands for the lack of memory.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_dl_post(p: *mut c_char) {
    // This is the publisher of the thread-local buffer. A static link that
    // includes it must also include the strong exit hook.
    core::hint::black_box(__velc_dl_thread_cleanup as *const ());
    unsafe {
        let (next, old) = publish(diagnostic().read(), p.expose_provenance());
        diagnostic().write(next);
        if old != 0 {
            free(ptr::with_exposed_provenance_mut(old));
        }
    }
}

/// # Safety
/// The exiting thread owns this private diagnostic allocation and will not use it again.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_dl_thread_cleanup(allocated: *mut c_void) {
    // SAFETY: the caller passes the last allocation published for this thread.
    unsafe { free(allocated) };
}
core::arch::global_asm!(".hidden __velc_dl_thread_cleanup");

#[unsafe(no_mangle)]
unsafe extern "C" fn dlerror() -> *mut c_char {
    let fallback = c"Dynamic linker failed to allocate memory for error message".as_ptr();
    unsafe {
        let (next, answer) = consume(diagnostic().read(), fallback.expose_provenance());
        diagnostic().write(next);
        ptr::with_exposed_provenance_mut(answer)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_dl_static(_file: *const c_char, _mode: c_int) -> usize {
    unsafe {
        record!(c"Dynamic loading not supported".as_ptr(), 0);
    }
    0
}

fn valid(handle: usize) -> bool {
    // SAFETY: the interpreter's function takes any number.
    CHECK.get().is_some_and(|test| unsafe { test(handle) })
}

unsafe fn invalid(handle: usize) {
    unsafe {
        record!(
            c"Invalid library handle %p".as_ptr(),
            ptr::with_exposed_provenance::<c_void>(handle)
        );
    }
}

// There is no unload operation in the target ABI. A successful close
// validates the descriptor but does not retire any image or callback.
#[unsafe(no_mangle)]
unsafe extern "C" fn dlclose(handle: usize) -> c_int {
    let status = close_status(valid(handle));
    if status != 0 {
        unsafe {
            invalid(handle);
        }
    }
    status
}

#[unsafe(no_mangle)]
unsafe extern "C" fn dlinfo(handle: usize, req: c_int, out: *mut *mut c_void) -> c_int {
    match info_route(valid(handle), req) {
        0 => {
            unsafe {
                out.write(ptr::with_exposed_provenance_mut(handle));
            }
            0
        }
        -1 => {
            unsafe {
                invalid(handle);
            }
            -1
        }
        _ => {
            unsafe { record!(c"Unsupported request %d".as_ptr(), req) }
            -1
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_dlsym(handle: usize, name: *const c_char, caller: usize) -> usize {
    let find = FIND.get();
    let route = symbol_route(find.is_some(), handle, valid(handle));
    if route == 2 {
        unsafe {
            invalid(handle);
        }
        return 0;
    }
    if let Some(lookup) = find {
        let result = unsafe { lookup(handle, name, caller) };
        if result != 0 {
            return result;
        }
    }
    unsafe {
        record!(c"Symbol not found: %s".as_ptr(), name);
    }
    0
}
