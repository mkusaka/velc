use super::*;

#[kani::proof]
fn check_task() {
    let expected: u32 = kani::any();
    let spare: u32 = kani::any();
    unsafe {
        crate::alloc_model::RECORD[12] = expected;
        crate::alloc_model::RECORD[13] = spare;
    }
    let r = task();
    ensures!(task);
}

#[kani::proof]
fn check_new() {
    let tier = Tier::new(Ghost::assume_new());
    let h = kani::any_where(|i: &usize| *i < 4);
    let b = kani::any_where(|i: &usize| *i < BANKS - 1);
    let hint = tier.hot[h].load(Ordering::Relaxed);
    let bank = tier.extra[b].0.load(Ordering::Relaxed);
    ensures!(new);
}
