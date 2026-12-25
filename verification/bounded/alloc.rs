//! A class of the pool allocator: every sequence of `STEPS` calls of `acquire`
//! and `release` on a slab of two slots gives aligned blocks that lie in the
//! mapped slab and keep their contents, a header that names the class and the
//! size, and a failure only if the slab is full or the kernel has no memory.
//! Verus proves the choice of the slots for every number of them; this checks
//! the pointers around that proof.
use super::*;
use core::ffi::{c_int, c_void};

const STEPS: usize = 4;
const CAPACITY: usize = 32;
const SLAB: usize = 2 * (CAPACITY + SLOT_OFFSET);

unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

/// The slab that is mapped now.
static mut MAPPED: *mut u8 = ptr::null_mut();

/// `mmap` that may fail.
unsafe fn map_or_not(len: usize) -> Result<*mut u8, c_int> {
    // SAFETY: the harness has one thread.
    unsafe {
        assert!(len == SLAB && MAPPED.is_null());
        if kani::any() {
            return Err(12);
        }
        MAPPED = malloc(SLAB).cast();
        kani::assume(!MAPPED.is_null() && MAPPED.addr() % 16 == 0);
        Ok(MAPPED)
    }
}

unsafe fn unmap_slab(base: *mut u8, len: usize) {
    // SAFETY: the harness has one thread; CBMC checks later uses.
    unsafe {
        assert!(len == SLAB && base == MAPPED && !base.is_null());
        free(base.cast());
        MAPPED = ptr::null_mut();
    }
}

/// `Class::configured` without the slab of whole pages, which would only make
/// the formula larger.
const fn small(trim: bool) -> Class {
    Class {
        locked: Lock::new(),
        state: UnsafeCell::new(State {
            base: ptr::null_mut(),
            ids: SlotStack::empty(),
        }),
        capacity: CAPACITY,
        trim,
        slots: 2,
        slab: SLAB,
    }
}

fn sequence(class: &'static Class) {
    let spread = AtomicUsize::new(0);
    let mut live: [Option<(*mut u8, u64)>; 2] = [None; 2];
    for _ in 0..STEPS {
        let at = usize::from(kani::any::<bool>());
        if let Some((data, mark)) = live[at] {
            // SAFETY: a live block of `CAPACITY` bytes.
            unsafe {
                assert!(data.cast::<u64>().read() == mark);
                assert!(data.add(CAPACITY - 8).cast::<u64>().read() == !mark);
                class.release(data);
            }
            live[at] = None;
            continue;
        }
        let size = kani::any_where(|n: &usize| *n <= CAPACITY);
        // SAFETY: the harness has one thread.
        let mapped = unsafe { !MAPPED.is_null() };
        let Some(data) = class.acquire(size, &spread) else {
            // One slot is free, so the kernel had no memory.
            assert!(!mapped && unsafe { MAPPED.is_null() });
            continue;
        };
        if let Some((other, _)) = live[1 - at] {
            assert!(data.addr().abs_diff(other.addr()) == CAPACITY + SLOT_OFFSET);
        }
        let mark = kani::any();
        // SAFETY: the new block and its header.
        unsafe {
            assert!(data.addr() % 16 == 0);
            let header = data.sub(size_of::<Header>()).cast::<Header>().read();
            assert!(header.base.cast_const().cast() == ptr::from_ref(class));
            assert!(header.mapped_len == 0 && header.requested == size);
            data.cast::<u64>().write(mark);
            data.add(CAPACITY - 8).cast::<u64>().write(!mark);
        }
        live[at] = Some((data, mark));
    }
    // SAFETY: the harness has one thread.
    if class.trim && live[0].is_none() && live[1].is_none() {
        assert!(unsafe { MAPPED.is_null() });
    }
}

#[kani::proof]
#[kani::stub(map, map_or_not)]
#[kani::stub(unmap, unmap_slab)]
#[kani::unwind(6)]
fn keeps_blocks_apart() {
    static CLASS: Class = small(false);
    sequence(&CLASS);
}

#[kani::proof]
#[kani::stub(map, map_or_not)]
#[kani::stub(unmap, unmap_slab)]
#[kani::unwind(6)]
fn trims_only_an_idle_slab() {
    static CLASS: Class = small(true);
    sequence(&CLASS);
}
