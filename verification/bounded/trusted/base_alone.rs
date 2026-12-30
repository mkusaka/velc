use super::*;

#[kani::proof]
fn check_new() {
    let value: u32 = kani::any();
    let r = Settled::new(value).0.into_inner();
    ensures!(new);
}

#[kani::proof]
fn check_get() {
    let before: u32 = kani::any();
    let cell = Settled::new(before);
    let r = cell.get();
    ensures!(get);
}

#[kani::proof]
fn check_set() {
    let (before, value): (u32, u32) = kani::any();
    let mut alone = unsafe { Alone::claim() };
    let cell = Settled::new(before);
    cell.set(&mut alone, value);
    let r = cell.0.into_inner();
    ensures!(set);
}
