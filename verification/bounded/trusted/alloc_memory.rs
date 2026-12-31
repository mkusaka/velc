use super::*;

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
