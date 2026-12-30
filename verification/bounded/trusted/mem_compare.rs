use super::*;
#[path = "x86_masks.rs"]
mod model;

#[kani::proof]
#[kani::stub(raw::odd16, model::odd16)]
#[kani::unwind(17)]
fn check_odd16() {
    let mut a: [u8; 18] = kani::any();
    let b: [u8; 18] = kani::any();
    let dst = a.as_mut_ptr();
    let src = if kani::any() { dst.cast_const() } else { b.as_ptr() };
    let c = unsafe { super::super::lent(dst, src, a.len()) };
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 16);
    let x = unsafe { odd16(&c, p) };
    ensures!(odd16);
}

#[kani::proof]
#[kani::stub(raw::ymm_same64, model::ymm_same64)]
#[kani::unwind(33)]
fn check_ymm_masks() {
    let mut a: [u8; 66] = kani::any();
    let b: [u8; 66] = kani::any();
    let dst = a.as_mut_ptr();
    let src = if kani::any() { dst.cast_const() } else { b.as_ptr() };
    let c = unsafe { super::super::lent(dst, src, a.len()) };
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 32);
    let r = unsafe { ymm_masks(&c, p) };
    ensures!(ymm_masks);
}
