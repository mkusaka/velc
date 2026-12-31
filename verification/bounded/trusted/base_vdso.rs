use super::*;

#[kani::proof]
fn check_load() {
    let before: [u8; 4] = kani::any();
    let mut bytes = before;
    let size = kani::any_where(|n: &usize| (1..=4).contains(n));
    let at = kani::any_where(|i: &usize| *i < size);
    let base = bytes.as_mut_ptr().expose_provenance();
    let r = unsafe { load(Image { base, size }, at) };
    ensures!(load);
}
