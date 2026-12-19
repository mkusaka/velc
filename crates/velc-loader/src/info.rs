//! The static profile intentionally has no dynamic symbol lookup. The
//! interpreter overrides both weak aliases with real image-aware entries.
use super::dynapi::plugins;
use super::{ACTIVE, binding, layout};
use core::ffi::{c_char, c_int, c_void};
use core::mem::size_of;
use core::ptr;

#[repr(C)]
struct Info {
    address: usize,
    name: *const c_char,
    phdr: usize,
    count: u16,
    additions: u64,
    removals: u64,
    tls_module: usize,
    tls_data: *mut u8,
}

#[repr(C)]
struct Address {
    file: *const c_char,
    base: usize,
    symbol: usize,
    start: usize,
}

const _: () = {
    assert!(size_of::<Info>() == 64);
    assert!(core::mem::offset_of!(Info, tls_data) == 56);
    assert!(size_of::<Address>() == 32);
};

type Callback = unsafe extern "C" fn(*mut Info, usize, *mut c_void) -> c_int;
struct First {
    name: *const c_char,
    callback: Callback,
    payload: *mut c_void,
}
unsafe extern "C" {
    fn __velc_iterate_static(callback: Callback, payload: *mut c_void) -> c_int;
}

// Reuse actual main-image TLS/PHDR values published by the startup code.
unsafe extern "C" fn primary(info: *mut Info, sz: usize, opaque: *mut c_void) -> c_int {
    unsafe {
        let frame = &*opaque.cast::<First>();
        (*info).name = frame.name;
        (frame.callback)(info, sz, frame.payload)
    }
}
pub(super) fn executable(name: usize) -> *const c_char {
    if name == 0 {
        c"/proc/self/exe".as_ptr()
    } else {
        ptr::with_exposed_provenance(name)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn dl_iterate_phdr(callback: Callback, payload: *mut c_void) -> c_int {
    let Some(plan) = (unsafe { ACTIVE }) else {
        return -1;
    };
    let mut data = First {
        name: executable(plan.name),
        callback,
        payload,
    };
    let first = unsafe { __velc_iterate_static(primary, (&raw mut data).cast()) };
    if first != 0 {
        return first;
    }
    let interp = ptr::with_exposed_provenance(plan.app.image.interp.lo);
    let lib = plan.library.image;
    let mut info = Info {
        address: lib.base,
        name: interp,
        phdr: lib.phdr.lo,
        count: lib.count as u16,
        additions: 0,
        removals: 0,
        tls_module: 0,
        tls_data: ptr::null_mut(),
    };
    let second = unsafe { callback(&raw mut info, size_of::<Info>(), payload) };
    if second != 0 {
        return second;
    }
    if let Some(view) = unsafe { layout::vdso(plan.vdso) } {
        let mut page = Info {
            address: view.image.lo,
            name: c"".as_ptr(),
            phdr: view.table.lo,
            count: view.count,
            additions: 0,
            removals: 0,
            tls_module: 0,
            tls_data: ptr::null_mut(),
        };
        let code = unsafe { callback(&raw mut page, size_of::<Info>(), payload) };
        if code != 0 {
            return code;
        }
    }
    let mut i = 0usize;
    while let Some(v) = unsafe { plugins::get(i) } {
        let image = v.image.image;
        let mut obj = Info {
            address: image.base,
            name: ptr::with_exposed_provenance(v.map.name),
            phdr: image.phdr.lo,
            count: image.count as u16,
            additions: 0,
            removals: 0,
            tls_module: v.module,
            tls_data: unsafe { plugins::tls_base(v.module) },
        };
        let code = unsafe { callback(&raw mut obj, size_of::<Info>(), payload) };
        if code != 0 {
            return code;
        }
        i += 1;
    }
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn dladdr(query: usize, output: *mut Address) -> c_int {
    let Some(plan) = (unsafe { ACTIVE }) else {
        return 0;
    };
    let dynamic;
    let (owner, file) = if plan.app.image.owns(query, 1) {
        (&plan.app, executable(plan.name))
    } else if plan.library.image.owns(query, 1) {
        (
            &plan.library,
            ptr::with_exposed_provenance(plan.app.image.interp.lo),
        )
    } else if let Some((_, v)) = unsafe { plugins::by_address(query) } {
        dynamic = v.image;
        (&dynamic, ptr::with_exposed_provenance(v.map.name))
    } else {
        if let Some(view) = unsafe { layout::vdso(plan.vdso) }
            && view.image.has(query, 1)
        {
            unsafe {
                output.write(Address {
                    file: c"".as_ptr(),
                    base: 0,
                    symbol: 0,
                    start: 0,
                })
            };
            return 1;
        }
        return 0;
    };
    let matched = unsafe { binding::location(owner, query) };
    let (symbol, start) = matched.map_or((0, 0), |s| (s.name, s.start));
    unsafe {
        output.write(Address {
            file,
            base: owner.image.base,
            symbol,
            start,
        })
    };
    1
}
