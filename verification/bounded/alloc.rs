//! Kani runs `STEPS` calls on a synthetic two-slot slab, outside the layouts
//! admitted by Verus. It checks alignment, headers, saved contents, failed maps
//! and trimming, including the executable lock, cell and raw writes. A separate
//! run holds two blocks at once in the real 32-byte class. Verus reasons about
//! the admitted layouts, not the synthetic slab.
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
static mut MAP_FAILED: bool = false;

/// Give CBMC a constant allocation size, not the symbolic layout lookup.
fn backing(len: usize) -> Result<(*mut u8, Tracked<Mapping>), c_int> {
    // SAFETY: the harness has one thread.
    unsafe {
        assert!(MAPPED.is_null());
        MAPPED = malloc(len).cast();
        kani::assume(!MAPPED.is_null() && MAPPED.addr() % 16 == 0);
        Ok((MAPPED, Tracked::assume_new()))
    }
}

fn map_small(len: usize) -> Result<(*mut u8, Tracked<Mapping>), c_int> {
    // SAFETY: the harness has one thread.
    unsafe {
        assert!(len == SLAB && MAPPED.is_null());
        if kani::any() {
            MAP_FAILED = true;
            return Err(12);
        }
    }
    backing(SLAB)
}

fn map_real(len: usize) -> Result<(*mut u8, Tracked<Mapping>), c_int> {
    assert_eq!(len, SMALL_SLAB);
    backing(SMALL_SLAB)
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
        let mapped = unsafe {
            MAP_FAILED = false;
            !MAPPED.is_null()
        };
        let Some((data, _)) = class.acquire(size, &spread, &layouts) else {
            // At most one slot was live, so this call must have tried and failed to map.
            assert!(!mapped && unsafe { MAP_FAILED && MAPPED.is_null() });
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
        kani::assert(depth == depths[i], "allocator drawer depth");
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
#[kani::stub(map, map_small)]
#[kani::stub(unmap, unmap_slab)]
#[kani::unwind(6)]
fn keeps_blocks_apart() {
    static CLASS: Class = small(false);
    sequence(&CLASS);
}

#[kani::proof]
#[kani::stub(map, map_small)]
#[kani::stub(unmap, unmap_slab)]
#[kani::unwind(6)]
fn trims_only_an_idle_slab() {
    static CLASS: Class = small(true);
    sequence(&CLASS);
}

#[kani::proof]
#[kani::stub(map, map_real)]
#[kani::stub(unmap, unmap_slab)]
#[kani::unwind(6)]
fn production_row() {
    let class = &CLASSES[1];
    let spread = AtomicUsize::new(0);
    let (first, a) = class.acquire(17, &spread, &GEOMETRY).unwrap();
    let (second, b) = class.acquire(32, &spread, &GEOMETRY).unwrap();
    kani::assert(
        second.addr() - first.addr() == CAPACITY + SLOT_OFFSET,
        "allocator production slot spacing",
    );
    class.release(first, a);
    class.release(second, b);
}
