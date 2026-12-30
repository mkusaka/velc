use super::*;

#[cfg(target_arch = "x86_64")]
#[kani::proof]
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

#[cfg(target_arch = "x86_64")]
#[kani::proof]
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

fn span<const N: usize>(a: &mut [u8; N], b: &[u8; N], same: bool) -> Span {
    let dst = a.as_mut_ptr();
    let src = if same { dst.cast_const() } else { b.as_ptr() };
    unsafe { super::super::lent(dst, src, N) }
}

#[kani::proof]
fn check_observed() {
    let mut a: [u8; 3] = kani::any();
    let b = kani::any();
    let same = kani::any();
    let left = kani::any();
    let c = span(&mut a, &b, same);
    let p = kani::any_where(|i: &usize| *i < 3);
    let r = unsafe { observed(&c, p, left) };
    ensures!(observed);
}

#[kani::proof]
fn check_odd2() {
    let mut a: [u8; 4] = kani::any();
    let b = kani::any();
    let same = kani::any();
    let c = span(&mut a, &b, same);
    let p = kani::any_where(|i: &usize| *i <= 2);
    let j = kani::any_where(|i: &usize| *i < 2);
    let x = unsafe { odd2(&c, p) };
    ensures!(odd2);
}

#[kani::proof]
fn check_odd4() {
    let mut a: [u8; 6] = kani::any();
    let b = kani::any();
    let same = kani::any();
    let c = span(&mut a, &b, same);
    let p = kani::any_where(|i: &usize| *i <= 2);
    let j = kani::any_where(|i: &usize| *i < 4);
    let x = unsafe { odd4(&c, p) };
    ensures!(odd4);
}

#[kani::proof]
fn check_odd8() {
    let mut a: [u8; 10] = kani::any();
    let b = kani::any();
    let same = kani::any();
    let c = span(&mut a, &b, same);
    let p = kani::any_where(|i: &usize| *i <= 2);
    let j = kani::any_where(|i: &usize| *i < 8);
    let x = unsafe { odd8(&c, p) };
    ensures!(odd8);
}
