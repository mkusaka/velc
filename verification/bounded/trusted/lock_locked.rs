use super::*;

// One executable instance of Rule::good. Only even bytes are valid states in
// this fixture. This does not simulate acquiring from another thread.
struct Even(u8);
impl Rule for Even {}

#[kani::proof]
fn check_new() {
    let value = kani::any::<u8>() & !1;
    let lock = Locked::new(Even(value));
    let present = unsafe { (*lock.inside.0.get()).0 };
    ensures!(new);
}

#[kani::proof]
fn check_open() {
    let value: u8 = kani::any();
    let lock = Locked::new(Even(value & !1));
    let key = lock.lock.try_acquire().unwrap();
    let mut loan = lock.open(key);
    ensures!(open);
}

#[kani::proof]
fn check_open_alone() {
    let value: u8 = kani::any();
    let lock = Locked::new(Even(value & !1));
    let mut loan = unsafe { lock.open_alone(Tracked::assume_new()) };
    ensures!(open_alone);
}
