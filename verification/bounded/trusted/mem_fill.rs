use super::*;

#[kani::proof]
#[kani::unwind(137)]
fn check_pair() {
    let before: [u8; 132] = kani::any();
    let mut data = before;
    let d = kani::any_where(|i: &usize| *i <= 2);
    let w = 1usize << kani::any_where(|i: &u32| *i < 7);
    let k = kani::any_where(|n: &usize| (w..=2 * w).contains(n));
    let n = kani::any_where(|n: &usize| (k..=k + 2).contains(n));
    let off = kani::any_where(|i: &usize| *i <= n - k);
    let i = kani::any_where(|i: &usize| *i < data.len());
    let dst = unsafe { data.as_mut_ptr().add(d) };
    let b = kani::any();
    let mut c = unsafe { super::super::lent(dst, core::ptr::null(), n) };
    unsafe { pair(&mut c, off, k, w, b) };
    ensures!(pair);
}

#[kani::proof]
#[kani::unwind(137)]
fn check_fill_rep() {
    let before: [u8; 136] = kani::any();
    let mut data = before;
    let d = kani::any_where(|i: &usize| *i <= 2);
    let n = kani::any_where(|n: &usize| (129..=132).contains(n));
    let i = kani::any_where(|i: &usize| *i < data.len());
    let dst = unsafe { data.as_mut_ptr().add(d) };
    let b = kani::any();
    let mut c = unsafe { super::super::lent(dst, core::ptr::null(), n) };
    unsafe { fill_rep(&mut c, b) };
    ensures!(fill_rep);
}
