use super::*;

#[kani::proof]
#[kani::unwind(137)]
fn check_pair() {
    let (old_a, old_b): ([u8; 132], [u8; 132]) = kani::any();
    let (mut a, mut b) = (old_a, old_b);
    let (d, s) = shifts();
    let separate = kani::any();
    let w = 1usize << kani::any_where(|i: &u32| *i < 7);
    let k = kani::any_where(|n: &usize| (w..=2 * w).contains(n));
    let n = kani::any_where(|n: &usize| (k..=k + 2).contains(n));
    let off = kani::any_where(|i: &usize| *i <= n - k);
    let i = kani::any_where(|i: &usize| *i < a.len());
    let base = a.as_mut_ptr();
    let dst = unsafe { base.add(d) };
    let src = unsafe { (if separate { b.as_mut_ptr() } else { base }).add(s).cast_const() };
    let mut c = unsafe { super::super::lent(dst, src, n) };
    unsafe { pair(&mut c, off, k, w) };
    ensures!(pair);
}

#[kani::proof]
#[kani::unwind(137)]
fn check_fixed() {
    let (old_a, old_b): ([u8; 132], [u8; 132]) = kani::any();
    let (mut a, mut b) = (old_a, old_b);
    let (d, s) = shifts();
    let separate = kani::any();
    let k = 128;
    let n = 130;
    let off = kani::any_where(|i: &usize| *i <= n - k);
    let i = kani::any_where(|i: &usize| *i < a.len());
    let max_isa = if cfg!(target_arch = "x86_64") { 2 } else { 0 };
    let isa = kani::any_where(|i: &u8| *i <= max_isa);
    let base = a.as_mut_ptr();
    let dst = unsafe { base.add(d) };
    let src = unsafe { (if separate { b.as_mut_ptr() } else { base }).add(s).cast_const() };
    let mut c = unsafe { super::super::lent(dst, src, n) };
    unsafe { fixed(&mut c, off, isa) };
    ensures!(fixed);
}

#[kani::proof]
#[kani::unwind(137)]
fn check_disjoint_rep() {
    let (old_a, old_b): ([u8; 136], [u8; 136]) = kani::any();
    let (mut a, mut b) = (old_a, old_b);
    let (d, s) = shifts();
    let n = kani::any_where(|n: &usize| (129..=132).contains(n));
    let i = kani::any_where(|i: &usize| *i < a.len());
    let dst = unsafe { a.as_mut_ptr().add(d) };
    let src = unsafe { b.as_mut_ptr().add(s).cast_const() };
    let mut c = unsafe { super::super::lent(dst, src, n) };
    unsafe { disjoint_rep(&mut c) };
    ensures!(disjoint_rep);
}

fn shifts() -> (usize, usize) {
    let offset = || kani::any_where(|i: &usize| *i <= 2);
    (offset(), offset())
}
