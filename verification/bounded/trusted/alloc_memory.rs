use super::*;

#[kani::proof]
fn check_map() {
    let (base, _) = crate::alloc_model::pages();
    let len = kani::any_where(|n: &usize| *n >= 1 && *n <= 4096);
    let error = kani::any_where(|e: &i32| *e >= 0 && *e <= 4095);
    unsafe { crate::alloc_model::REPLY = if error == 0 { base.expose_provenance() } else { (-(error as isize)) as usize }; }
    let args = [0, len, 3, 0x22, usize::MAX, 0];
    let j = kani::any_where(|i: &usize| *i < 6);
    let r = map(len);
    let seen = unsafe { crate::alloc_model::SEEN };
    ensures!(map);
}

#[kani::proof]
fn check_unmap() {
    let (base, _) = crate::alloc_model::pages();
    let len = kani::any_where(|n: &usize| *n >= 1 && *n <= 4096);
    let args = [base.addr(), len];
    let j = kani::any_where(|i: &usize| *i < 2);
    let errno = kani::any_where(|e: &usize| *e <= 4095);
    unsafe { crate::alloc_model::REPLY = 0usize.wrapping_sub(errno); }
    unmap(base, len, Tracked::assume_new());
    let seen = unsafe { crate::alloc_model::SEEN };
    ensures!(unmap);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_zero() {
    let mut bytes: [u8; 4] = kani::any();
    let k = kani::any_where(|k: &usize| *k <= 4);
    let n = kani::any_where(|n: &usize| *n <= 4 - k);
    let i = kani::any_where(|i: &usize| *i < 4);
    zero(unsafe { bytes.as_mut_ptr().add(k) }, n, Tracked::assume_new());
    ensures!(zero);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_copy() {
    let from_before: [u8; 4] = kani::any();
    let mut from = from_before;
    let mut to: [u8; 4] = kani::any();
    let n = kani::any_where(|n: &usize| *n <= 4);
    let j = kani::any_where(|j: &usize| *j <= 4 - n);
    let k = kani::any_where(|k: &usize| *k <= 4 - n);
    let i = kani::any_where(|i: &usize| *i < 4);
    unsafe {
        copy(from.as_mut_ptr().add(j), to.as_mut_ptr().add(k), n, Tracked::assume_new(), Tracked::assume_new());
    }
    ensures!(copy);
}
