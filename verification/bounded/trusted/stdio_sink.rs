use super::*;

#[kani::proof]
#[kani::unwind(6)]
fn check_set_bytes() {
    let old: [u8; 4] = kani::any();
    let mut to = old;
    let k = kani::any_where(|k: &usize| *k <= 4);
    let n = kani::any_where(|n: &usize| *n <= 4 - k);
    let i = kani::any_where(|i: &usize| *i < 4);
    let value = kani::any();
    set_bytes(to.as_mut_ptr(), k, value, n, Tracked::assume_new());
    ensures!(set_bytes);
}
