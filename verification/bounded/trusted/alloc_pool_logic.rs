use super::*;

#[kani::proof]
fn check_route() {
    let size: usize = kani::any();
    let r = route(size);
    let expected = if size > 4096 {
        None
    } else {
        Some((size.max(16).next_power_of_two().trailing_zeros() - 4) as usize)
    };
    ensures!(route);
}

#[kani::proof]
fn check_bank_index() {
    let count = if kani::any() { 32 } else { 128 };
    let hot = kani::any_where(|n: &usize| *n < count);
    let step = kani::any_where(|n: &usize| *n < count);
    let r = bank_index(hot, step, count);
    ensures!(bank_index);
}

#[kani::proof]
fn check_hint_word() {
    let previous = kani::any();
    let bank = kani::any_where(|n: &usize| *n < 128);
    let r = hint_word(previous, bank);
    ensures!(hint_word);
}
