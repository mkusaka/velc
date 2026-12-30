use super::*;

#[kani::proof]
fn check_first_byte() {
    let mask = kani::any();
    let j = kani::any_where(|i: &usize| *i < 16);
    let r = first_byte(mask);
    ensures!(first_byte);
}

#[kani::proof]
fn check_first_byte_from() {
    let mask = kani::any();
    let left = kani::any_where(|i: &usize| *i < 16);
    let j = kani::any_where(|i: &usize| *i < 16);
    let r = first_byte_from(mask, left);
    ensures!(first_byte_from);
}
