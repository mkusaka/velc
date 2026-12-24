//! dlopen, symbol and address queries, and object enumeration.
use super::lookup::Query;
use super::object::*;
use super::plan::within;
use super::run;
use super::state::*;
use super::{load, reloc};
use core::ffi::{c_char, c_int, c_void};
use core::ptr;

const LAZY: c_int = 1;
const NOLOAD: c_int = 4;
const GLOBAL: c_int = 256;

unsafe extern "C" {
    fn pthread_setcancelstate(state: c_int, old: *mut c_int) -> c_int;
    fn __velc_ld_publish(last: usize);
    fn __velc_ld_abandon(last: usize);
    fn __velc_ld_hold();
    fn __velc_ld_resume();
    fn __velc_tls_address(id: usize, offset: usize) -> usize;
    fn __velc_dl_register(
        check: unsafe extern "C" fn(usize) -> bool,
        find: unsafe extern "C" fn(usize, *const c_char, usize) -> usize,
    );
}
core::arch::global_asm!(
    ".hidden __velc_ld_publish, __velc_tls_address, __velc_dl_register",
    ".hidden __velc_ld_abandon, __velc_ld_hold, __velc_ld_resume",
);

pub(crate) unsafe fn add_symbols(p: *mut Dso) {
    unsafe {
        if (*p).syms_next.is_null() && STATE.syms_tail != p {
            (*STATE.syms_tail).syms_next = p;
            STATE.syms_tail = p;
        }
    }
}
unsafe fn revert_symbols(tail: *mut Dso) {
    unsafe {
        let mut p = tail;
        while !p.is_null() {
            let next = (*p).syms_next;
            (*p).syms_next = ptr::null_mut();
            p = next;
        }
        STATE.syms_tail = tail;
    }
}

/// Dependencies in the order that a handle searches them.
unsafe fn each_dependency(p: *mut Dso) -> impl Iterator<Item = *mut Dso> {
    let mut at = unsafe { (*p).all };
    core::iter::from_fn(move || {
        if at.is_null() || unsafe { (*at).is_null() } {
            return None;
        }
        let dep = unsafe { *at };
        at = unsafe { at.add(1) };
        Some(dep)
    })
}

unsafe fn open(
    file: *const c_char,
    mode: c_int,
    queue: &mut *mut *mut Dso,
) -> Result<*mut Dso, Stop> {
    unsafe {
        let syms_tail = STATE.syms_tail;
        let p = load::library(file, STATE.head);
        if p.is_null() {
            if STATE.no_load {
                report!(c"Library %s is not already loaded", file);
            } else {
                report!(c"Error loading shared library %s: %m", file);
            }
            return Ok(p);
        }
        load::dependencies(p)?;
        load::breadth_first(p)?;
        if !run::constructed(p) {
            *queue = run::queue(p)?;
        }
        if !(*p).relocated && mode & LAZY != 0 {
            reloc::prepare_lazy(p)?;
            for dep in each_dependency(p) {
                if !(*dep).relocated && (*dep).lazy.is_null() {
                    reloc::prepare_lazy(dep)?;
                }
            }
        }
        if !(*p).relocated || mode & GLOBAL != 0 {
            // Visible at least while relocating; reverted below if local.
            add_symbols(p);
            for dep in each_dependency(p) {
                add_symbols(dep);
            }
        }
        if !(*p).relocated {
            reloc::all(p)?;
        }
        if mode & GLOBAL == 0 {
            revert_symbols(syms_tail);
        }
        // Only committed definitions may satisfy older lazy imports.
        reloc::retry_lazy()?;
        __velc_ld_publish(STATE.tls_count);
        Ok(p)
    }
}

unsafe fn discard(after: *mut Dso) {
    unsafe {
        let mut p = (*after).next;
        while !p.is_null() {
            let next = (*p).next;
            if p != libc() {
                release_descriptors((*p).descriptors);
                if (*p).rpath != (*p).rpath_orig {
                    release((*p).rpath.cast_mut());
                }
                release((*p).deps);
                release((*p).all);
                release((*p).lazy);
                load::unmap(&*p);
                release(p);
            } else {
                LIBC.prev = ptr::null_mut();
            }
            p = next;
        }
        (*after).next = ptr::null_mut();
        STATE.tail = after;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn dlopen(file: *const c_char, mode: c_int) -> *mut Dso {
    unsafe {
        if file.is_null() {
            return STATE.head;
        }
        let mut cancel = 0;
        pthread_setcancelstate(1, &raw mut cancel);
        run::exclusive();
        __velc_ld_hold();
        announce(1);
        let mut queue = ptr::null_mut();
        let mut opened = ptr::null_mut();
        if STATE.leaving {
            report!(c"Cannot dlopen while program is exiting.");
        } else {
            let (tail, syms_tail, lazy) = (STATE.tail, STATE.syms_tail, STATE.lazy_head);
            let tls = STATE.tls_count;
            STATE.no_load = mode & NOLOAD != 0;
            match open(file, mode, &mut queue) {
                Ok(p) => opened = p,
                Err(Stop) => {
                    revert_symbols(syms_tail);
                    discard(tail);
                    release(queue);
                    queue = ptr::null_mut();
                    __velc_ld_abandon(STATE.tls_count);
                    STATE.tls_count = tls;
                    STATE.lazy_head = lazy;
                }
            }
        }
        announce(0);
        if !opened.is_null() {
            STATE.loads += 1;
        }
        __velc_ld_resume();
        run::unlock();
        if !queue.is_null() {
            run::constructors(queue);
            release(queue);
        }
        pthread_setcancelstate(cancel, ptr::null_mut());
        opened
    }
}

unsafe extern "C" fn known(handle: usize) -> bool {
    unsafe {
        run::shared();
        let r = Chain(STATE.head).any(|p| p.addr() == handle);
        run::unlock();
        r
    }
}

/// The object whose segments contain `at`.
unsafe fn owner(at: usize) -> *mut Dso {
    unsafe {
        for p in Chain(STATE.head) {
            let d = &*p;
            for h in d.headers() {
                if h.kind == PT_LOAD && within(at, d.base.wrapping_add(h.vaddr), h.memsz) {
                    return p;
                }
            }
            if within(at, d.map, d.map_len) {
                return ptr::null_mut();
            }
        }
    }
    ptr::null_mut()
}

unsafe extern "C" fn find(handle: usize, name: *const c_char, caller: usize) -> usize {
    unsafe {
        run::shared();
        let query = Query::new(name, false);
        let head = STATE.head;
        let def = if handle == 0 || handle == head.addr() {
            query.global(head)
        } else if handle == usize::MAX {
            let from = owner(caller);
            query.global(if from.is_null() {
                (*head).next
            } else {
                (*from).next
            })
        } else {
            query.tree(ptr::with_exposed_provenance_mut(handle))
        };
        let value = if !def.found() {
            0
        } else if (*def.sym).kind() == STT_TLS {
            __velc_tls_address((*def.dso).tls_id, (*def.sym).value)
        } else {
            def.address()
        };
        run::unlock();
        value
    }
}

pub(crate) unsafe fn register() {
    unsafe { __velc_dl_register(known, find) }
}

#[repr(C)]
struct Address {
    file: *const c_char,
    base: usize,
    name: *const c_char,
    start: usize,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn dladdr(at: usize, out: *mut Address) -> c_int {
    unsafe {
        run::shared();
        let p = owner(at);
        run::unlock();
        if p.is_null() {
            return 0;
        }
        let d = &*p;
        let (mut best, mut start) = (ptr::null::<Sym>(), 0);
        for i in 0..d.symbol_count() {
            let s = d.syms.add(i);
            if (*s).value == 0 || !(*s).visible() {
                continue;
            }
            let here = d.base.wrapping_add((*s).value);
            if here > at || here <= start {
                continue;
            }
            (best, start) = (s, here);
            if here == at {
                break;
            }
        }
        // A symbol without a size extends to the next one.
        let found = !best.is_null() && at - start <= (*best).size.wrapping_sub(1);
        out.write(Address {
            file: d.name,
            base: d.map,
            name: if found {
                d.string((*best).name as usize)
            } else {
                ptr::null()
            },
            start: if found { start } else { 0 },
        });
        1
    }
}

#[repr(C)]
struct Info {
    base: usize,
    name: *const c_char,
    phdr: *const Phdr,
    count: u16,
    loads: u64,
    unloads: u64,
    tls_id: usize,
    tls_data: *mut c_void,
}
const _: () = assert!(size_of::<Info>() == 64);

#[unsafe(no_mangle)]
unsafe extern "C" fn dl_iterate_phdr(
    callback: unsafe extern "C" fn(*mut Info, usize, *mut c_void) -> c_int,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let mut p = STATE.head;
        while !p.is_null() {
            let d = &*p;
            let mut info = Info {
                base: d.base,
                name: d.name,
                phdr: d.phdr,
                count: d.phnum as u16,
                loads: STATE.loads,
                unloads: 0,
                tls_id: d.tls_id,
                tls_data: if d.tls_id == 0 {
                    ptr::null_mut()
                } else {
                    ptr::with_exposed_provenance_mut(__velc_tls_address(d.tls_id, 0))
                },
            };
            let r = callback(&raw mut info, size_of::<Info>(), data);
            if r != 0 {
                return r;
            }
            run::shared();
            p = (*p).next;
            run::unlock();
        }
        0
    }
}
