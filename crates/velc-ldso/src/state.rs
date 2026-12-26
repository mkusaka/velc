//! Process-wide loader state. It is written before the program starts, and
//! afterwards only while the loader lock is held exclusively.
use super::machine::TLS_START;
use super::object::{Descriptor, Dso};
use super::shelf::Shelf;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;

pub(crate) struct State {
    pub head: *mut Dso,
    pub tail: *mut Dso,
    pub syms_tail: *mut Dso,
    pub lazy_head: *mut Dso,
    pub fini_head: *mut Dso,
    pub env_path: *const c_char,
    pub sys_path: *const c_char,
    pub page: usize,
    pub loads: u64,
    pub tls_count: usize,
    pub tls_used: usize,
    pub tls_align: usize,
    /// Modules in the static block; larger ids are created on demand.
    pub tls_startup: usize,
    pub main_queue: Shelf<*mut Dso>,
    pub entry: usize,
    pub runtime: bool,
    pub listing: bool,
    pub failed: bool,
    pub no_load: bool,
    pub secure: bool,
    pub leaving: bool,
}
pub(crate) static mut STATE: State = State {
    head: ptr::null_mut(),
    tail: ptr::null_mut(),
    syms_tail: ptr::null_mut(),
    lazy_head: ptr::null_mut(),
    fini_head: ptr::null_mut(),
    env_path: ptr::null(),
    sys_path: ptr::null(),
    page: 4096,
    loads: 0,
    tls_count: 0,
    tls_used: TLS_START,
    tls_align: 16,
    tls_startup: 0,
    main_queue: Shelf::none(),
    entry: 0,
    runtime: false,
    listing: false,
    failed: false,
    no_load: false,
    secure: false,
    leaving: false,
};
/// The interpreter itself, the program and the kernel's object.
pub(crate) static mut LIBC: Dso = Dso::EMPTY;
pub(crate) static mut APP: Dso = Dso::EMPTY;
pub(crate) static mut VDSO: Dso = Dso::EMPTY;

pub(crate) fn libc() -> *mut Dso {
    &raw mut LIBC
}

#[repr(C)]
pub(crate) struct Debug {
    version: c_int,
    head: *mut Dso,
    notify: Option<unsafe extern "C" fn()>,
    state: c_int,
    base: usize,
}
#[unsafe(no_mangle)]
pub(crate) static mut _dl_debug_addr: *mut Debug = &raw mut DEBUG;
pub(crate) static mut DEBUG: Debug = Debug {
    version: 0,
    head: ptr::null_mut(),
    notify: None,
    state: 0,
    base: 0,
};
core::arch::global_asm!(
    ".hidden __velc_dl_debug_state",
    ".weak _dl_debug_state",
    ".type _dl_debug_state,%function",
    ".set _dl_debug_state, __velc_dl_debug_state",
);
#[unsafe(export_name = "__velc_dl_debug_state")]
pub(crate) extern "C" fn _dl_debug_state() {
    // Debuggers stop here; the call must not be removed.
    unsafe { core::arch::asm!("", options(nostack, preserves_flags)) };
}
pub(crate) unsafe fn announce(state: c_int) {
    unsafe {
        DEBUG.state = state;
        _dl_debug_state();
    }
}
pub(crate) unsafe fn publish_debug() {
    unsafe {
        DEBUG = Debug {
            version: 1,
            head: STATE.head,
            notify: Some(_dl_debug_state),
            state: 0,
            base: LIBC.base,
        };
        _dl_debug_state();
    }
}

/// A run-time failure that has been reported and must be rolled back.
pub(crate) struct Stop;

unsafe extern "C" {
    pub(crate) fn __velc_malloc(size: usize) -> *mut c_void;
    pub(crate) fn __velc_free(p: *mut c_void);
    pub(crate) fn dprintf(fd: c_int, format: *const c_char, ...) -> c_int;
    pub(crate) fn asprintf(out: *mut *mut c_char, format: *const c_char, ...) -> c_int;
    pub(crate) fn __velc_dl_error(format: *const c_char, argument: *const c_char);
    pub(crate) fn __errno_location() -> *mut c_int;
}
core::arch::global_asm!(".hidden __velc_malloc, __velc_free, __velc_dl_error");

pub(crate) fn errno() -> c_int {
    unsafe { __errno_location().read() }
}
pub(crate) fn set_errno(value: c_int) {
    unsafe { __errno_location().write(value) }
}

/// Zeroed storage from the library's own allocator, whichever one the
/// program supplies.
pub(crate) unsafe fn zeroed<T>(count: usize) -> *mut T {
    let Some(bytes) = count.checked_mul(size_of::<T>()) else {
        set_errno(12);
        return ptr::null_mut();
    };
    unsafe {
        let p = __velc_malloc(bytes);
        if !p.is_null() {
            ptr::write_bytes(p.cast::<u8>(), 0, bytes);
        }
        p.cast()
    }
}
pub(crate) unsafe fn release<T>(p: *mut T) {
    unsafe { __velc_free(p.cast()) }
}
pub(crate) unsafe fn release_descriptors(mut at: *mut Descriptor) {
    while !at.is_null() {
        let next = unsafe { (*at).next };
        unsafe { release(at) };
        at = next;
    }
}

/// Report a failure. Before the program starts it is written to standard
/// error and loading continues, so that every problem is listed; afterwards
/// it becomes the dlerror text.
macro_rules! report {
    ($format:literal $(, $argument:expr)* $(,)?) => {{
        #[allow(unused_unsafe)]
        unsafe {
            use $crate::state::{STATE, __velc_dl_error, asprintf, dprintf, release};
            if STATE.runtime {
                let mut text = core::ptr::null_mut();
                if asprintf(&raw mut text, $format.as_ptr() $(, $argument)*) < 0 {
                    text = core::ptr::null_mut();
                }
                if text.is_null() {
                    __velc_dl_error(
                        c"Dynamic linker failed to allocate memory for error message".as_ptr(),
                        core::ptr::null(),
                    );
                } else {
                    __velc_dl_error(c"%s".as_ptr(), text);
                    release(text);
                }
            } else {
                dprintf(2, $format.as_ptr() $(, $argument)*);
                dprintf(2, c"\n".as_ptr());
                STATE.failed = true;
            }
        }
    }};
}
/// Report, and abandon the operation when it can be rolled back.
macro_rules! stop {
    ($($all:tt)*) => {{
        $crate::state::report!($($all)*);
        #[allow(unused_unsafe)]
        if unsafe { $crate::state::STATE.runtime } {
            return Err($crate::state::Stop);
        }
    }};
}
pub(crate) use {report, stop};
