use super::*;

#[repr(align(16))]
struct Slot([u8; 8]);

// One thread and one call per harness. These slots model only the C boundary.
static mut RETURNED: *mut u8 = core::ptr::null_mut();
static mut COPY: usize = 0;
// A zero-size null call is not in any of these fixture domains.
static mut CALL: (*mut u8, usize) = (core::ptr::null_mut(), 0);
static mut FREE_CALLS: usize = 0;

extern "C" fn malloc_into(size: usize, _place: Tracked<&mut entry::Place>) -> *mut u8 {
    unsafe {
        CALL = (core::ptr::null_mut(), size);
        RETURNED
    }
}

unsafe extern "C" fn realloc_into(from: *mut c_void, size: usize) -> *mut c_void {
    unsafe {
        let from = from.cast::<u8>();
        CALL = (from, size);
        let result = RETURNED;
        if !result.is_null() && !from.is_null() {
            core::ptr::copy_nonoverlapping(from, result, COPY);
        }
        result.cast()
    }
}

unsafe extern "C" fn record_free(data: *mut u8, _own: Tracked<Option<Own>>) {
    unsafe {
        CALL = (data, 0);
        FREE_CALLS += 1;
    }
}

#[kani::proof]
#[kani::stub(crate::heap::entry::malloc, malloc_into)]
fn check_obtain() {
    let mut storage = Slot([0; 8]);
    let size = kani::any_where(|n: &usize| (1..=8).contains(n));
    let expected = if kani::any() { core::ptr::null_mut() } else { storage.0.as_mut_ptr() };
    unsafe { RETURNED = expected; }
    let (r, _) = obtain::<u8>(size);
    let forwarded = unsafe { CALL } == (core::ptr::null_mut(), size);
    ensures!(obtain);
}

#[kani::proof]
#[kani::stub(crate::heap::realloc, realloc_into)]
#[kani::unwind(9)]
fn check_resize() {
    let before: [u8; 8] = kani::any();
    let mut old = Slot(before);
    let mut new = Slot([0; 8]);
    let cap = kani::any_where(|n: &usize| *n <= 4);
    let size = kani::any_where(|n: &usize| (1..=8).contains(n) && *n >= cap);
    let i = kani::any_where(|i: &usize| *i < cap.max(1));
    let from = if cap == 0 { core::ptr::null_mut() } else { old.0.as_mut_ptr() };
    let expected = if kani::any() { core::ptr::null_mut() } else { new.0.as_mut_ptr() };
    unsafe { RETURNED = expected; COPY = cap; }
    let (r, _) = unsafe { resize(from, size, Ghost::assume_new(), Tracked::assume_new()) };
    let forwarded = unsafe { CALL } == (from, size);
    ensures!(resize);
}

#[kani::proof]
#[kani::stub(crate::heap::entry::free, record_free)]
fn check_release() {
    let mut storage = Slot(kani::any());
    let data = storage.0.as_mut_ptr();
    unsafe { release(data, Ghost::assume_new(), Tracked::assume_new(), Tracked::assume_new()) };
    let forwarded = unsafe { CALL } == (data, 0);
    ensures!(release);
}
