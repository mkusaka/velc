use super::*;

fn release_order() -> Ordering {
    match kani::any_where(|order: &u8| *order < 3) {
        0 => Ordering::Release,
        1 => Ordering::AcqRel,
        _ => Ordering::SeqCst,
    }
}

fn exchange_order(from: u32) -> Ordering {
    if from == 0 && kani::any() { Ordering::Acquire } else { release_order() }
}

#[kani::proof]
fn check_exchange() {
    let (before, from, to) = kani::any();
    let a = AtomicU32::new(before);
    let r = exchange(&a, from, to, exchange_order(from), Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(exchange);
}

#[kani::proof]
fn check_exchange_weak() {
    let (before, from, to) = kani::any();
    let a = AtomicU32::new(before);
    let r = exchange_weak(&a, from, to, exchange_order(from), Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(exchange_weak);
}

#[kani::proof]
fn check_swap() {
    let (before, new) = kani::any();
    let a = AtomicU32::new(before);
    let r = swap(&a, new, release_order(), Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(swap);
}

#[kani::proof]
fn check_add_one() {
    let before = kani::any_where(|n: &u32| *n < u32::MAX);
    let a = AtomicU32::new(before);
    add_one(&a, Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(add_one);
}

#[kani::proof]
fn check_subtract_one() {
    let before = kani::any_where(|n: &u32| *n > 0);
    let a = AtomicU32::new(before);
    let r = subtract_one(&a, release_order(), Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(subtract_one);
}

#[kani::proof]
fn check_latest() {
    let before = kani::any();
    let a = AtomicU32::new(before);
    let r = latest(&a, Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(latest);
}

#[kani::proof]
fn check_read() {
    let before = kani::any();
    let a = AtomicU32::new(before);
    let order = match kani::any_where(|order: &u8| *order < 3) {
        0 => Ordering::Relaxed,
        1 => Ordering::Acquire,
        _ => Ordering::SeqCst,
    };
    let (r, _) = read(&a, order, Tracked::assume_new(), Tracked::assume_new());
    ensures!(read);
}

#[kani::proof]
fn check_write() {
    let (before, new) = kani::any();
    let a = AtomicU32::new(before);
    write(&a, new, Ordering::Release, Tracked::assume_new(), Tracked::assume_new());
    let after = a.into_inner();
    ensures!(write);
}
