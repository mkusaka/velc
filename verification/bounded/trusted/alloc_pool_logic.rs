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

#[kani::proof]
fn check_recycle_depth() {
    let i = kani::any_where(|i: &usize| *i < 5);
    let r = recycle_depth(i);
    ensures!(recycle_depth);
}

#[kani::proof]
fn check_recycle_index() {
    let lane = kani::any_where(|i: &usize| *i < 8);
    let depth = kani::any_where(|d: &usize| (4..=64).contains(d));
    let step = kani::any_where(|i: &usize| *i < depth);
    let j = recycle_index(lane, depth, step);
    ensures!(recycle_index);
}

fn expected_slot(len: usize) -> Option<usize> {
    [8192, 20480, 69632, 36864, 135168].iter().position(|&n| n == len)
}

#[kani::proof]
#[kani::unwind(6)]
fn check_recycle_slot() {
    let n = kani::any();
    let expected = expected_slot(n);
    let r = recycle_slot(n);
    ensures!(recycle_slot);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_recycle_publish() {
    let (data, base, len): (usize, usize, usize) = kani::any();
    let expected = if data as u128 == base as u128 + 32 { expected_slot(len) } else { None };
    let r = recycle_publish(data, base, len);
    ensures!(recycle_publish);
}
