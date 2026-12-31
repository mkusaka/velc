use super::*;

#[kani::proof]
fn check_remap() {
    let (base, other) = crate::alloc_model::pages();
    let expected = if kani::any() { base } else { other };
    let error = kani::any_where(|e: &i32| *e >= 0 && *e <= 4095);
    unsafe { crate::alloc_model::REPLY = if error == 0 { expected.expose_provenance() } else { (-(error as isize)) as usize }; }
    let args = [base.addr(), 4096, 8192, 1, 0];
    let j = kani::any_where(|i: &usize| *i < 5);
    let r = remap(base, 4096, 8192, Tracked::assume_new());
    let seen = unsafe { crate::alloc_model::SEEN };
    ensures!(remap);
}
