//! Persistent link-map identities, only for this interpreter's own process.
//! Plugin access uses an owner-recursive publication lock. No references to mutable
//! global state are retained across callbacks or calls out to user code.
use super::{ACTIVE, Plan, binding, info, layout};
use core::ffi::{CStr, c_char};
use core::ptr;
use vstd::prelude::*;
#[path = "plugins.rs"]
pub(super) mod plugins;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Map {
    base: usize,
    pub(super) name: usize,
    dynamic: usize,
    next: usize,
    prev: usize,
}
const EMPTY: Map = Map {
    base: 0,
    name: 0,
    dynamic: 0,
    next: 0,
    prev: 0,
};
static mut APP: Map = EMPTY;
static mut LIB: Map = EMPTY;
static mut VDSO: Map = EMPTY;

type Check = unsafe extern "C" fn(usize) -> bool;
type Find = unsafe extern "C" fn(usize, *const c_char, usize) -> usize;
unsafe extern "C" {
    fn __velc_dl_register(check: Check, find: Find);
    fn __velc_dl_error(fmt: *const c_char, arg: *const c_char);
}

fn app() -> usize {
    (&raw mut APP).expose_provenance()
}
fn lib() -> usize {
    (&raw mut LIB).expose_provenance()
}
fn kernel() -> usize {
    (&raw mut VDSO).expose_provenance()
}

pub(super) unsafe fn initialize(p: &Plan) {
    unsafe {
        let mut last = 0;
        if let Some(view) = layout::vdso(p.vdso) {
            VDSO = Map {
                base: view.image.lo,
                name: c"".as_ptr().expose_provenance(),
                dynamic: layout::vdso_dynamic(view),
                prev: lib(),
                next: 0,
            };
            last = kernel();
        }
        LIB = Map {
            base: p.library.image.base,
            name: p.app.image.interp.lo,
            dynamic: p.library.image.dynamic.lo,
            prev: app(),
            next: last,
        };
        APP = Map {
            base: p.app.image.base,
            name: info::executable(p.name).expose_provenance(),
            dynamic: p.app.image.dynamic.lo,
            prev: 0,
            next: lib(),
        };
        __velc_dl_register(valid, find);
    }
}

verus! {
// The executable is first, followed by this runtime. RTLD_NEXT starts
// strictly after the calling image. Passing the provider as a handle
// excludes symbols owned only by the application.
fn scope(h:usize,exe:usize,provider:usize,from_library:bool)->(r:u8)
    requires 0<exe<usize::MAX,0<provider<usize::MAX,exe!=provider
    ensures
        (r==1) == (h==0||h==exe),
        (r==2) == (h==provider || (h==usize::MAX && !from_library)),
        (r==0) == (h!=0 && h!=exe && h!=provider && (h!=usize::MAX || from_library))
{
    if h==0 || h==exe {1} else if h==provider || (h==usize::MAX&&!from_library) {2} else {0}
}
}

unsafe extern "C" fn valid(h: usize) -> bool {
    h == app()
        || h == lib()
        || (h == kernel() && unsafe { VDSO.base } != 0)
        || unsafe { plugins::handle(h) }.is_some()
}

unsafe extern "C" fn find(h: usize, raw: *const c_char, caller: usize) -> usize {
    let Some(p) = (unsafe { ACTIVE }) else {
        return 0;
    };
    let bytes = unsafe { CStr::from_ptr(raw) }.to_bytes_with_nul();
    let w = layout::Span::at(raw.expose_provenance(), 0, bytes.len());
    if h == usize::MAX {
        if let Some((i, _)) = unsafe { plugins::by_address(caller) } {
            return unsafe { plugins::find_global(i + 1, w) };
        }
    } else if let Some(i) = unsafe { plugins::handle(h) } {
        let Some((order, count)) = (unsafe { plugins::scope(i) }) else {
            return 0;
        };
        let mut needs_libc = false;
        for &id in order.iter().take(count) {
            let Some(dep) = (unsafe { plugins::get(usize::from(id)) }) else {
                return 0;
            };
            let value = unsafe { plugins::locate(&dep.image, dep.module, w) };
            if value != 0 {
                return value;
            }
            needs_libc |= dep.image.needs_libc;
        }
        if !needs_libc {
            return 0;
        }
        return unsafe { binding::exported_from(&p.library, w) };
    }
    let route = scope(h, app(), lib(), p.library.image.owns(caller, 1));
    if route == 1 {
        let result = unsafe { plugins::locate(&p.app, usize::from(p.app.image.tls.memory > 0), w) };
        if result != 0 {
            return result;
        }
    }
    if route != 0 {
        let v = unsafe { binding::exported_from(&p.library, w) };
        if v != 0 || h == lib() {
            return v;
        }
    }
    if route == 1 || h == usize::MAX {
        return unsafe { plugins::find_global(0, w) };
    }
    0
}

fn runtime_name(bytes: &[u8]) -> bool {
    [
        b"libc.".as_slice(),
        b"libpthread.",
        b"librt.",
        b"libm.",
        b"libdl.",
        b"libutil.",
        b"libxnet.",
    ]
    .iter()
    .any(|p| bytes.starts_with(p))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn dlopen(file: *const c_char, mode: i32) -> usize {
    if file.is_null() {
        return app();
    }
    let requested = unsafe { CStr::from_ptr(file) }.to_bytes();
    let interp = ptr::with_exposed_provenance(unsafe { LIB.name });
    if runtime_name(requested) || requested == unsafe { CStr::from_ptr(interp) }.to_bytes() {
        return lib();
    }
    if let Some(h) = unsafe { plugins::open_local(file, mode) } {
        return h;
    }
    if plugins::no_load(mode) {
        unsafe {
            __velc_dl_error(c"Library %s is not already loaded".as_ptr(), file);
        }
    } else {
        unsafe {
            __velc_dl_error(c"Unsupported library: %s".as_ptr(), file);
        }
    }
    0
}
