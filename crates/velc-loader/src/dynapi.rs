//! Persistent link-map identities, only for this interpreter's own process.
//! Plugin access uses an owner-recursive publication lock. No references to mutable
//! global state are retained across callbacks or calls out to user code.
use super::bootstrap::Plan;
use super::space::kernel_image;
use super::{binding, info, layout, space};
use core::ffi::{CStr, c_char};
use vstd::prelude::*;
#[path = "plugins.rs"]
pub(super) mod plugins;

verus! {
/// `struct link_map` of the C interface.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Map {
    pub base: usize,
    pub name: usize,
    pub dynamic: usize,
    pub next: usize,
    pub prev: usize,
}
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

verus! {
#[verifier::external_body]
fn app() -> usize {
    (&raw mut APP).expose_provenance()
}
#[verifier::external_body]
fn lib() -> usize {
    (&raw mut LIB).expose_provenance()
}
#[verifier::external_body]
fn kernel() -> usize {
    (&raw mut VDSO).expose_provenance()
}

/// Tell the C library and the debugger's list about the first images. This is
/// before there is a second thread.
#[verifier::external_body]
pub(super) fn initialize(p: &Plan)
    requires p.valid(),
{
    let mut last = 0;
    if let Some(view) = vdso(p) {
        let map = Map {
            base: view.image.lo,
            name: c"".as_ptr().expose_provenance(),
            dynamic: layout::vdso_dynamic(view),
            prev: lib(),
            next: 0,
        };
        // SAFETY: one thread.
        unsafe { VDSO = map };
        last = kernel();
    }
    // SAFETY: one thread, and the functions have the types that velc-rt expects.
    unsafe {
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

/// The image that the kernel maps into every process, if there is one.
pub(super) fn vdso(p: &Plan) -> (r: Option<layout::Vdso>)
    requires p.valid(),
{
    if p.vdso == 0 { return None; }
    // SAFETY: the kernel gave this address in the auxiliary vector.
    let right = unsafe { kernel_image(p.vdso) };
    layout::vdso(p.vdso, right)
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
        || plugins::handle(h).is_some()
}

unsafe extern "C" fn find(h: usize, raw: *const c_char, caller: usize) -> usize {
    // SAFETY: the caller of dlsym gives a C string, which stays during the call.
    let n = unsafe { CStr::from_ptr(raw) }.to_bytes_with_nul().len();
    let at = raw.expose_provenance();
    search(
        h,
        layout::Span::at(at, 0, n, unsafe { space::string(at, n) }),
        caller,
    )
}

verus! {
/// The address of the name `w` in the images that `h` stands for.
fn search(h: usize, w: layout::Span, caller: usize) -> usize
    requires w.fixed(),
{
    let Some(p) = plugins::registry::active() else { return 0; };
    if h == usize::MAX {
        if let Some((i, _)) = plugins::by_address(caller) {
            return plugins::find_global(i + 1, w);
        }
    } else if let Some(i) = plugins::handle(h) {
        let Some((order, count)) = plugins::scope(i) else { return 0; };
        let mut needs_libc = false;
        let mut k = 0usize;
        while k < count && k < 8
            invariant count <= 8, w.fixed(),
            decreases count - k,
        {
            let Some(dep) = plugins::registry::get(order[k] as usize) else { return 0; };
            let value = plugins::locate(&dep.image, dep.module, w);
            if value != 0 { return value; }
            needs_libc = needs_libc || dep.image.needs_libc;
            k += 1;
        }
        if !needs_libc { return 0; }
        return binding::exported_from(&p.library, w);
    }
    let (exe, provider) = (app(), lib());
    // Two objects of this file.
    if exe == 0 || provider == 0 || exe == provider || exe == usize::MAX || provider == usize::MAX { return 0; }
    let route = scope(h, exe, provider, p.library.image.owns(caller, 1));
    if route == 1 {
        let module = if p.app.image.tls.memory > 0 { 1 } else { 0 };
        let result = plugins::locate(&p.app, module, w);
        if result != 0 { return result; }
    }
    if route != 0 {
        let v = binding::exported_from(&p.library, w);
        if v != 0 || h == provider { return v; }
    }
    if route == 1 || h == usize::MAX {
        return plugins::find_global(0, w);
    }
    0
}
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
    // SAFETY: the caller of dlopen gives a C string.
    let requested = unsafe { CStr::from_ptr(file) };
    // SAFETY: the checked path of PT_INTERP.
    let interp = unsafe { CStr::from_ptr(core::ptr::with_exposed_provenance(LIB.name)) };
    if runtime_name(requested.to_bytes()) || requested == interp {
        return lib();
    }
    if let Some(h) = plugins::open_local(requested.to_bytes_with_nul(), mode) {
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
