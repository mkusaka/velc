use super::*;

#[kani::proof]
fn check_first_byte() {
    let mask = kani::any();
    let j = kani::any_where(|i: &usize| *i < 16);
    let r = first_byte(mask);
    ensures!(first_byte);
}

#[kani::proof]
fn check_first_or_end() {
    let mask = kani::any();
    let j = kani::any_where(|i: &usize| *i < 16);
    let r = first_or_end(mask);
    ensures!(first_or_end);
}

#[kani::proof]
fn check_first_byte_from() {
    let mask = kani::any();
    let left = kani::any_where(|i: &usize| *i < 16);
    let j = kani::any_where(|i: &usize| *i < 16);
    let r = first_byte_from(mask, left);
    ensures!(first_byte_from);
}

#[kani::proof]
fn check_first_word() {
    let mask = kani::any();
    let j = kani::any_where(|i: &usize| *i < 4);
    let r = first_word(mask);
    ensures!(first_word);
}

#[kani::proof]
fn check_first_word_from() {
    let mask = kani::any();
    let left = kani::any_where(|i: &usize| *i < 4);
    let j = kani::any_where(|i: &usize| *i < 4);
    let r = first_word_from(mask, left);
    ensures!(first_word_from);
}
