use super::*;

fn span<const N: usize>(a: &mut [u8; N], b: &mut [u8; N], same: bool) -> Span {
    let dst = a.as_mut_ptr();
    let src = if same { dst } else { b.as_mut_ptr() };
    unsafe { super::super::lent(dst, src, N) }
}

#[cfg(target_arch = "x86_64")]
#[kani::proof]
#[kani::unwind(17)]
fn check_odd16() {
    let (a_before, b_before): ([u8; 18], [u8; 18]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 16);
    // Quantify over every frame byte without introducing Kani's memcmp loop.
    let frame = kani::any_where(|i: &usize| *i < a.len());
    let x = unsafe { odd16(&c, p) };
    ensures!(odd16);
}

#[cfg(target_arch = "x86_64")]
#[kani::proof]
#[kani::unwind(33)]
fn check_ymm_masks() {
    let (a_before, b_before): ([u8; 66], [u8; 66]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 32);
    let frame = kani::any_where(|i: &usize| *i < a.len());
    let r = unsafe { ymm_masks(&c, p) };
    ensures!(ymm_masks);
}

#[kani::proof]
fn check_observed() {
    let (a_before, b_before): ([u8; 3], [u8; 3]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let left = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|i: &usize| *i < 3);
    let r = unsafe { observed(&c, p, left) };
    ensures!(observed);
}

#[kani::proof]
fn check_odd2() {
    let (a_before, b_before): ([u8; 4], [u8; 4]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|i: &usize| *i <= 2);
    let j = kani::any_where(|i: &usize| *i < 2);
    let x = unsafe { odd2(&c, p) };
    ensures!(odd2);
}

#[kani::proof]
fn check_odd4() {
    let (a_before, b_before): ([u8; 6], [u8; 6]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|i: &usize| *i <= 2);
    let j = kani::any_where(|i: &usize| *i < 4);
    let x = unsafe { odd4(&c, p) };
    ensures!(odd4);
}

#[kani::proof]
fn check_odd8() {
    let (a_before, b_before): ([u8; 10], [u8; 10]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|i: &usize| *i <= 2);
    let j = kani::any_where(|i: &usize| *i < 8);
    let x = unsafe { odd8(&c, p) };
    ensures!(odd8);
}

#[cfg(target_arch = "aarch64")]
#[kani::proof]
#[kani::unwind(17)]
fn check_odd16_arm() {
    let (a_before, b_before): ([u8; 18], [u8; 18]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 16);
    let frame = kani::any_where(|i: &usize| *i < a.len());
    let mask = unsafe { odd16(&c, p) };
    ensures!(odd16_arm);
}

#[cfg(target_arch = "aarch64")]
#[kani::proof]
#[kani::unwind(65)]
fn check_read_mask64() {
    let (a_before, b_before): ([u8; 66], [u8; 66]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 64);
    let frame = kani::any_where(|i: &usize| *i < a.len());
    let mask = unsafe { read_mask64(&c, p, kani::any()) };
    ensures!(read_mask64);
}

#[cfg(target_arch = "x86_64")]
#[kani::proof]
#[kani::unwind(65)]
fn check_zmm_mask() {
    let (a_before, b_before): ([u8; 66], [u8; 66]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 64);
    let frame = kani::any_where(|i: &usize| *i < a.len());
    let mask = unsafe { zmm_mask(&c, p) };
    ensures!(zmm_mask);
}

#[kani::proof]
#[kani::unwind(9)]
fn check_equal_group() {
    let (a_before, b_before): ([u8; 130], [u8; 130]) = kani::any();
    let (mut a, mut b) = (a_before, b_before);
    let same = kani::any();
    let c = span(&mut a, &mut b, same);
    let p = kani::any_where(|p: &usize| *p <= 2);
    let j = kani::any_where(|j: &usize| *j < 128);
    let frame = kani::any_where(|i: &usize| *i < a.len());
    let maximum = if cfg!(target_arch = "x86_64") { 2 } else { 0 };
    let isa = kani::any_where(|isa: &u8| *isa <= maximum);
    let r = unsafe { equal_group(&c, p, isa) };
    ensures!(equal_group);
}

#[repr(align(16))]
struct Aligned([u8; 16]);

#[kani::proof]
#[kani::unwind(17)]
fn check_key_marks() {
    let before: [u8; 16] = kani::any();
    let mut data = Aligned(before);
    let head = kani::any_where(|i: &usize| *i < 16);
    let p = kani::any_where(|i: &usize| *i < 16 - head);
    let left = head + p;
    let j = kani::any_where(|i: &usize| *i < 16);
    let frame = kani::any_where(|i: &usize| *i < 16);
    let byte = kani::any();
    let bits = if cfg!(target_arch = "aarch64") { 4 } else { 1 };
    let src = unsafe { data.0.as_mut_ptr().add(head) };
    let c = unsafe { super::super::lent(core::ptr::null_mut(), src, 16 - head) };
    let mask = unsafe { key_marks(&c, p, left, byte) };
    ensures!(key_marks);
}

#[cfg(target_arch = "aarch64")]
#[kani::proof]
#[kani::unwind(17)]
fn check_group_absent() {
    let before: [u8; 18] = kani::any();
    let mut data = before;
    let p = kani::any_where(|i: &usize| *i <= 2);
    let frame = kani::any_where(|i: &usize| *i < data.len());
    let byte = kani::any();
    let c = unsafe { super::super::lent(core::ptr::null_mut(), data.as_mut_ptr(), data.len()) };
    let r = unsafe { group_absent(&c, p, byte) };
    ensures!(group_absent);
}
