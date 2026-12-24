//! Native Linux x86-64 allocator with locked small pools and direct private mappings.
//! ABI functions accept only null and live owned allocation starts unless otherwise specified.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_int, c_void};
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};

pub(super) const ENOMEM: c_int = 12;
use super::resize_tx::MUSL_SIZE_LIMIT;
const EINVAL: c_int = 22;
const BASE_ALIGN: usize = 16;

#[repr(C)]
pub(super) struct Header {
    pub(super) base: *mut u8,
    pub(super) mapped_len: usize,
    pub(super) requested: usize,
}

pub(super) const HEADER: usize = size_of::<Header>();
const _: () = assert!(BASE_ALIGN.is_multiple_of(align_of::<Header>()));
const _: () = assert!(HEADER == 24);
const _: () = assert!(core::mem::offset_of!(Header, requested) == 16);

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

pub(super) fn set_errno(code: c_int) {
    // SAFETY: the native static startup initializes thread-local errno.
    unsafe { __errno_location().write(code) };
}

pub(super) unsafe fn map(len: usize) -> Result<*mut u8, c_int> {
    // SAFETY: Linux x86-64 SYS_mmap(NULL, len, READ|WRITE, PRIVATE|ANONYMOUS, -1, 0).
    let ret: usize = unsafe {
        let result;
        #[cfg(target_arch = "x86_64")]
        asm!(
            "syscall", inlateout("rax") 9usize => result,
            in("rdi") 0usize, in("rsi") len, in("rdx") 3usize,
            in("r10") 0x22usize, in("r8") usize::MAX, in("r9") 0usize,
            lateout("rcx") _, lateout("r11") _, options(nostack),
        );
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(9usize),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(len),
                crate::arch::Word::word(3usize),
                crate::arch::Word::word(0x22usize),
                crate::arch::Word::word(usize::MAX),
                crate::arch::Word::word(0usize),
            ) as _;
        }
        result
    };
    if ret >= usize::MAX - 4094 {
        Err(ret.wrapping_neg() as c_int)
    } else {
        Ok(ptr::with_exposed_provenance_mut(ret))
    }
}

pub(super) unsafe fn unmap(base: *mut u8, len: usize) {
    // SAFETY: exactly the original currently-live private mapping, no references to it retained.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!(
            "syscall", inlateout("rax") 11usize => _,
            in("rdi") base, in("rsi") len, lateout("rcx") _, lateout("r11") _,
            options(nostack),
        );
        #[cfg(target_arch = "aarch64")]
        {
            let _ = crate::arch::syscall(
                crate::arch::Word::word(11usize),
                crate::arch::Word::word(base),
                crate::arch::Word::word(len),
                0,
                0,
                0,
                0,
            );
        }
    }
}

// Up to one detached mapping per exact extent, totaling at most 96 KiB.
static RECYCLED: [AtomicPtr<u8>; 3] = [const { AtomicPtr::new(ptr::null_mut()) }; 3];

unsafe fn allocate(size: usize, align: usize, reuse: bool) -> *mut c_void {
    // This is statically implied by every requesting route, including the
    // verified common aligned classifier. Keep the no-panic ABI defense in
    // ordinary code even when codegen cannot carry its range information.
    if align < BASE_ALIGN {
        set_errno(EINVAL);
        return ptr::null_mut();
    }
    if size >= MUSL_SIZE_LIMIT {
        set_errno(ENOMEM);
        return ptr::null_mut();
    }
    if align == BASE_ALIGN
        && !cfg!(velc_mmap_only)
        && let Some(data) = super::pool::acquire(size)
    {
        return data.cast();
    }
    let Some(len) = super::plan::mapping_len(size, align) else {
        set_errno(ENOMEM);
        return ptr::null_mut();
    };
    let recycled = if reuse && align == BASE_ALIGN && !cfg!(velc_mmap_only) {
        super::pool_logic::recycle_slot(len)
            .and_then(|slot| RECYCLED.get(slot))
            .map_or(ptr::null_mut(), |slot| {
                slot.swap(ptr::null_mut(), Ordering::Acquire)
            })
    } else {
        ptr::null_mut()
    };
    let base = match if recycled.is_null() {
        unsafe { map(len) }
    } else {
        Ok(recycled)
    } {
        Ok(p) => p,
        Err(err) => {
            set_errno(err);
            return ptr::null_mut();
        }
    };
    let Some(placement) = super::plan::place(base.addr(), len, size, align) else {
        // The kernel boundary guarantees this for any valid successful mapping.
        // Do not leak the mapping if defensive address arithmetic rejects it.
        unsafe { unmap(base, len) };
        set_errno(ENOMEM);
        return ptr::null_mut();
    };
    let data = unsafe { base.add(placement.data) };
    let metadata = unsafe { base.add(placement.head).cast::<Header>() };
    unsafe {
        metadata.write(Header {
            base,
            mapped_len: len,
            requested: size,
        });
    }
    data.cast()
}

pub(super) unsafe fn header(p: *mut c_void) -> *mut Header {
    // SAFETY: caller establishes this is an exact live allocation start.
    unsafe { p.cast::<u8>().sub(HEADER).cast() }
}

// Every public name is a weak alias, so a program may supply its own allocator.
// As in musl the derived entries then go through the public names again.
#[cfg(not(test))]
mod public {
    use super::c_void;
    unsafe extern "C" {
        pub fn malloc(size: usize) -> *mut c_void;
        pub fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
        pub fn aligned_alloc(align: usize, size: usize) -> *mut c_void;
    }
}
#[cfg(test)]
use self as public;
/// Whether another definition of `malloc` won over the weak alias.
#[inline(always)]
fn replaced() -> bool {
    // The compiler may assume that two names never share one address.
    core::hint::black_box(public::malloc as *const () as usize) != malloc as *const () as usize
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_malloc"))]
pub unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    unsafe { allocate(size, BASE_ALIGN, true) }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_free"))]
pub unsafe extern "C" fn free(p: *mut c_void) {
    if !p.is_null() {
        let h = unsafe { header(p).read() };
        if h.mapped_len == 0 {
            unsafe { (&*h.base.cast::<super::pool::Class>()).release(p.cast()) };
        } else {
            if !cfg!(velc_mmap_only)
                && let Some(slot) =
                    super::pool_logic::recycle_publish(p.addr(), h.base.addr(), h.mapped_len)
                        .and_then(|i| RECYCLED.get(i))
                && slot
                    .compare_exchange(
                        ptr::null_mut(),
                        h.base,
                        Ordering::Release,
                        Ordering::Relaxed,
                    )
                    .is_ok()
            {
                return;
            }
            unsafe { unmap(h.base, h.mapped_len) };
        }
    }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_calloc"))]
pub unsafe extern "C" fn calloc(count: usize, size: usize) -> *mut c_void {
    match super::pool_logic::product(count, size) {
        Some(n) if replaced() => {
            // SAFETY: the replacement returns n writable bytes or null.
            unsafe {
                // A visible malloc followed by zeroing would be rewritten into a
                // call of calloc, that is of this function.
                let replacement: unsafe extern "C" fn(usize) -> *mut c_void =
                    core::hint::black_box(public::malloc);
                let p = replacement(n);
                if !p.is_null() {
                    p.cast::<u8>().write_bytes(0, n);
                }
                p
            }
        }
        Some(n) => {
            let p = unsafe { allocate(n, BASE_ALIGN, false) };
            // Raw anonymous mappings are already zeroed. Recycled slots are not.
            if n > 0 && !p.is_null() && unsafe { (*header(p)).mapped_len == 0 } {
                unsafe { p.cast::<u8>().write_bytes(0, n) };
            }
            p
        }
        None => {
            set_errno(ENOMEM);
            ptr::null_mut()
        }
    }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_realloc"))]
pub unsafe extern "C" fn realloc(p: *mut c_void, size: usize) -> *mut c_void {
    if p.is_null() {
        return unsafe { malloc(size) };
    }
    unsafe { super::resize_tx::reallocate_live(p.cast(), size).cast() }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_reallocarray"))]
pub unsafe extern "C" fn reallocarray(p: *mut c_void, count: usize, size: usize) -> *mut c_void {
    match super::pool_logic::product(count, size) {
        Some(n) => unsafe { public::realloc(p, n) },
        None => {
            set_errno(ENOMEM);
            ptr::null_mut()
        }
    }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_aligned_alloc"))]
pub unsafe extern "C" fn aligned_alloc(align: usize, size: usize) -> *mut c_void {
    // Match musl 1.2.6's lenient extension for align=0 and size not a multiple.
    match super::plan::requested_alignment(align, size, MUSL_SIZE_LIMIT) {
        // The caller would pass this memory to the replacement's free.
        Ok(_) if replaced() => {
            set_errno(ENOMEM);
            ptr::null_mut()
        }
        Ok(request) => unsafe { allocate(size, request, true) },
        Err(e) => {
            set_errno(e);
            ptr::null_mut()
        }
    }
}

// musl exposes distinct C symbols but uses the same aligned-allocation
// semantics, including zero alignment and non-multiple byte lengths.
#[cfg_attr(not(test), unsafe(export_name = "__velc_memalign"))]
#[unsafe(link_section = ".text.velc.memalign")]
pub unsafe extern "C" fn memalign(align: usize, size: usize) -> *mut c_void {
    unsafe { public::aligned_alloc(align, size) }
}
#[cfg_attr(not(test), unsafe(export_name = "__velc_valloc"))]
pub unsafe extern "C" fn valloc(size: usize) -> *mut c_void {
    // Linux/x86-64 LP64 native PAGE_SIZE; the verified mapping envelope and
    // runtime SDK use the same 4096-byte base page throughout.
    unsafe { public::aligned_alloc(4096, size) }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_posix_memalign"))]
pub unsafe extern "C" fn posix_memalign(out: *mut *mut c_void, align: usize, size: usize) -> c_int {
    if align < size_of::<*mut c_void>() {
        return EINVAL;
    }
    let p = unsafe { public::aligned_alloc(align, size) };
    if p.is_null() {
        return unsafe { __errno_location().read() };
    }
    unsafe { out.write(p) };
    0
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_malloc_usable_size"))]
pub unsafe extern "C" fn malloc_usable_size(p: *mut c_void) -> usize {
    unsafe { super::usable::lookup(p.cast()) }
}
