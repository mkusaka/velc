//! A class of the pool allocator: every sequence of `STEPS` calls of `acquire`
//! and `release` on a slab of two slots gives aligned blocks that lie in the
//! mapped slab and keep their contents, a header that names the class and the
//! size, and a failure only if the slab is full or the kernel has no memory.
//! Verus proves the same for every number of slots and calls. This runs the code
//! that Verus believes as well: the lock, the cell and the raw writes.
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
fn map_or_not(len: usize) -> Result<(*mut u8, Tracked<Mapping>), c_int> {
    // SAFETY: the harness has one thread.
    unsafe {
        assert!(len == SLAB && MAPPED.is_null());
        if kani::any() {
            return Err(12);
        }
        MAPPED = malloc(SLAB).cast();
        kani::assume(!MAPPED.is_null() && MAPPED.addr() % 16 == 0);
        Ok((MAPPED, Tracked::assume_new()))
    }
}

fn unmap_slab(base: *mut u8, len: usize, _: Tracked<Mapping>) {
    // SAFETY: the harness has one thread; CBMC checks later uses.
    unsafe {
        assert!(len == SLAB && base == MAPPED && !base.is_null());
        free(base.cast());
        MAPPED = ptr::null_mut();
    }
}

/// The slab has no whole pages, which would only make the formula larger.
const fn small(trim: bool) -> Class {
    Class::configured(CAPACITY, 2, SLAB, trim)
}

fn sequence(class: &'static Class) {
    let spread = AtomicUsize::new(0);
    let layouts = [Geometry::new(CAPACITY, SLAB); 9];
    let mut live: [Option<(*mut u8, u64)>; 2] = [None; 2];
    for _ in 0..STEPS {
        let at = usize::from(kani::any::<bool>());
        if let Some((data, mark)) = live[at] {
            // SAFETY: a live block of `CAPACITY` bytes.
            unsafe {
                assert!(data.cast::<u64>().read() == mark);
                assert!(data.add(CAPACITY - 8).cast::<u64>().read() == !mark);
                class.release(data, Tracked::assume_new());
            }
            live[at] = None;
            continue;
        }
        let size = kani::any_where(|n: &usize| *n <= CAPACITY);
        // SAFETY: the harness has one thread.
        let mapped = unsafe { !MAPPED.is_null() };
        let Some((data, _)) = class.acquire(size, &spread, &layouts) else {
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
            assert!(header.mapped_len == CAPACITY + SLOT_OFFSET && header.requested == size);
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

// Independently check the executable routing for every length and offset.
#[kani::proof]
fn drawer_limits() {
    let (base, data, len): (usize, usize, usize) = kani::any();
    let slot = pool_logic::recycle_slot(len);
    let published = pool_logic::recycle_publish(data, base, len);
    assert_eq!(
        published,
        if base.checked_add(32) == Some(data) {
            slot
        } else {
            None
        }
    );
    let extents = [8192, 20480, 69632, 36864, 135168];
    let depths = [64, 64, 8, 32, 4];
    if let Some(i) = slot {
        assert_eq!(len, extents[i]);
        let depth = pool_logic::recycle_depth(i);
        assert_eq!(depth, depths[i]);
        let (lane, a, b): (usize, usize, usize) = kani::any();
        kani::assume(lane < 8 && a < depth && b < depth);
        let x = pool_logic::recycle_index(lane, depth, a);
        let y = pool_logic::recycle_index(lane, depth, b);
        assert!(x < depth && (a == b || x != y));
    } else {
        assert!(!matches!(len, 8192 | 20480 | 69632 | 36864 | 135168));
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
