use super::*;
use core::mem::MaybeUninit;

// Only the handles are observed; no byte of either stand-in mapping is read.
#[allow(dead_code)]
#[repr(align(4096))]
struct Page([u8; 4096]);

#[kani::proof]
fn check_empty() {
    let drawer = Drawer::empty(Ghost::assume_new());
    ensures!(empty);
}

#[kani::proof]
fn check_take() {
    let mut page = MaybeUninit::<Page>::uninit();
    let before = if kani::any() { ptr::null_mut() } else { page.as_mut_ptr().cast() };
    let drawer = Drawer(AtomicPtr::new(before));
    let (r, _) = drawer.take();
    ensures!(take);
}

#[kani::proof]
fn check_put() {
    let (mut incoming, mut occupied) = (MaybeUninit::<Page>::uninit(), MaybeUninit::<Page>::uninit());
    let base = incoming.as_mut_ptr().cast();
    let before = if kani::any() { ptr::null_mut() } else { occupied.as_mut_ptr().cast() };
    let drawer = Drawer(AtomicPtr::new(before));
    let r = drawer.put(base, Tracked::assume_new());
    let after = drawer.0.load(Ordering::Relaxed);
    ensures!(put);
}
