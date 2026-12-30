use super::*;

const CAP: usize = 4;

fn region() -> (usize, usize) {
    let k = kani::any_where(|i: &usize| *i <= CAP);
    let n = kani::any_where(|n: &usize| *n <= CAP - k);
    (k, n)
}

fn index() -> usize {
    kani::any_where(|i: &usize| *i < CAP)
}

#[kani::proof]
#[kani::unwind(6)]
fn check_copy() {
    let from_before: [u8; CAP] = kani::any();
    let mut from = from_before;
    let old: [u8; CAP] = kani::any();
    let mut to = old;
    let (k, n) = region();
    let j = kani::any_where(|i: &usize| *i <= CAP - n);
    let i = index();
    unsafe { copy(from.as_mut_ptr().add(j), to.as_mut_ptr().add(k), n, Tracked::assume_new(), Tracked::assume_new()) };
    ensures!(copy);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_copy_within() {
    let old: [u8; CAP] = kani::any();
    let mut to = old;
    let (k, n) = region();
    let j = kani::any_where(|i: &usize| *i <= CAP - n);
    let i = index();
    let base = to.as_mut_ptr();
    unsafe { copy_within(base.add(j), base.add(k), n, Tracked::assume_new(), Tracked::assume_new()) };
    ensures!(copy_within);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_zero() {
    let old: [u8; CAP] = kani::any();
    let mut to = old;
    let (k, n) = region();
    let i = index();
    unsafe { zero(to.as_mut_ptr().add(k), n, Tracked::assume_new()) };
    ensures!(zero);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_lent() {
    let before: [u8; CAP] = kani::any();
    let mut bytes = before;
    let (k, n) = region();
    let r = lent(unsafe { bytes.as_mut_ptr().add(k) }, n, Tracked::assume_new());
    ensures!(lent);
}
